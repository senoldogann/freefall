//! `freefall mcp` as a program meets it: the built program, a line of JSON each way, and a service behind it that the test plays.

use std::io::{BufRead, BufReader, Lines, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// A home of its own, with a short path: a socket takes no long one.
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        let home = Self(PathBuf::from(format!("/tmp/ff-{:08x}", rand::random::<u32>())));
        std::fs::create_dir_all(home.0.join("Library/Application Support/Freefall")).expect("a folder");
        home
    }

    fn socket(&self) -> PathBuf {
        self.0.join("Library/Application Support/Freefall/service.sock")
    }

    fn freefall(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_freefall"));
        command.args(arguments).env("HOME", &self.0);
        command
    }

    fn switch(&self, to: &str) {
        assert!(self.freefall(&["agents", to]).status().expect("it runs").success());
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Program {
    server: Child,
    write: Option<ChildStdin>,
    read: Lines<BufReader<ChildStdout>>,
}

impl Program {
    fn start(home: &Home) -> Self {
        let mut server = home.freefall(&["mcp"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("it starts");
        let write = server.stdin.take();
        let read = BufReader::new(server.stdout.take().expect("piped")).lines();
        Self { server, write, read }
    }

    fn say(&mut self, line: &str) {
        writeln!(self.write.as_mut().expect("open"), "{line}").expect("written");
    }

    fn hear(&mut self) -> Value {
        serde_json::from_str(&self.read.next().expect("an answer").expect("read")).expect("JSON")
    }

    fn ask(&mut self, id: u32, method: &str, params: Value) -> Value {
        self.say(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string());
        let answer = self.hear();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    fn call(&mut self, id: u32, request: &str) -> (String, bool) {
        let answer = self.ask(id, "tools/call", json!({"name": "ask_iphone", "arguments": {"request": request}}));
        let result = &answer["result"];
        (result["content"][0]["text"].as_str().expect("a text").to_owned(), result["isError"].as_bool().expect("told"))
    }

    /// Closes its end, and the server ends by itself.
    fn end(mut self) {
        self.write = None;
        assert!(self.server.wait().expect("it ends").success());
    }
}

/// What Claude Code 2.1.358 sends, a wrong version, a wrong method, half a line and the rest of what can go wrong.
#[test]
fn the_protocol() {
    let home = Home::new();
    let mut program = Program::start(&home);
    // of the newer version, before anything else
    assert_eq!(program.ask(1, "server/discover", json!({}))["error"]["code"], -32601);
    let hello = |version: &str| json!({"protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "claude-code", "title": "Claude Code", "version": "2.1.358"}});
    for (asked, offered) in [("2025-11-25", "2025-11-25"), ("2025-03-26", "2025-03-26"), ("1999-01-01", "2025-11-25")] {
        let result = program.ask(2, "initialize", hello(asked))["result"].clone();
        assert_eq!((result["protocolVersion"].as_str(), result["serverInfo"]["name"].as_str()), (Some(offered), Some("freefall")), "{result}");
        assert!(result["capabilities"]["tools"].is_object());
    }
    // a notification gets no answer, so the next one is for the ping
    program.say(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert_eq!(program.ask(3, "ping", json!({}))["result"], json!({}));
    let tools = program.ask(4, "tools/list", json!({}))["result"]["tools"].clone();
    assert_eq!((tools.as_array().map(Vec::len), tools[0]["name"].as_str()), (Some(1), Some("ask_iphone")));
    assert!(tools[0]["description"].as_str().is_some_and(|text| text.contains("several minutes")));
    assert_eq!(tools[0]["inputSchema"]["required"], json!(["request"]));
    assert_eq!(program.ask(5, "resources/list", json!({}))["error"]["code"], -32601);
    assert_eq!(program.ask(6, "tools/call", json!({"name": "other"}))["error"]["code"], -32602);
    assert_eq!(program.ask(7, "tools/call", json!({"name": "ask_iphone", "arguments": {"request": " "}}))["error"]["code"], -32602);
    program.say(r#"{"jsonrpc":"2.0","id":8,"me"#);
    let broken = program.hear();
    assert_eq!((&broken["id"], &broken["error"]["code"]), (&Value::Null, &json!(-32700)));
    program.say(r#"{"jsonrpc":"2.0","id":9}"#);
    assert_eq!(program.hear()["error"]["code"], -32600);
    assert_eq!(program.ask(10, "ping", json!({}))["result"], json!({}), "it goes on after all that");
    // half a line and then nothing more
    write!(program.write.as_mut().expect("open"), r#"{{"jsonrpc":"2.0""#).expect("written");
    program.write = None;
    assert_eq!(program.hear()["error"]["code"], -32700);
    program.end();
}

/// Rule 2: off until he switches it on, and then the service is asked.
#[test]
fn off_until_the_owner_switches_it_on() {
    let home = Home::new();
    let service = UnixListener::bind(home.socket()).expect("free");
    service.set_nonblocking(true).expect("set");
    let mut program = Program::start(&home);
    program.ask(1, "initialize", json!({"protocolVersion": "2025-11-25", "clientInfo": {"name": "cursor-vscode"}}));
    let off = ("Kapalı. Sahibi bu Mac'te “freefall agents on” yazarak açar.".to_owned(), true);
    assert_eq!(program.call(2, "deneme"), off);
    assert!(service.accept().is_err(), "nothing was passed on");

    home.switch("on");
    service.set_nonblocking(false).expect("set");
    let played = std::thread::spawn(move || {
        let (stream, _) = service.accept().expect("a call");
        let mut lines = BufReader::new(&stream).lines();
        assert_eq!(lines.next().expect("first").expect("read"), "", "a service from before takes it for no words");
        let asked: Value = serde_json::from_str(&lines.next().expect("second").expect("read")).expect("JSON");
        assert_eq!(asked, json!({"name": "cursor-vscode", "text": "süt yaz"}));
        writeln!(&stream, r#"{{"Answer":{{"text":"Yazdım.","is_done":true}}}}"#).expect("written");
    });
    assert_eq!(program.call(3, "süt yaz"), ("Yazdım.".to_owned(), false));
    played.join().expect("the service heard it");

    home.switch("off");
    assert_eq!(program.call(4, "deneme"), off);
    program.end();
}

#[test]
fn the_switch_can_be_looked_at() {
    let home = Home::new();
    let says = || String::from_utf8(home.freefall(&["agents"]).output().expect("it runs").stdout).expect("text");
    assert_eq!(says(), "off\n");
    home.switch("on");
    assert_eq!(says(), "on\n");
    home.switch("off");
    assert_eq!(says(), "off\n");
}

#[test]
fn without_a_service_it_says_so() {
    let home = Home::new();
    home.switch("on");
    let mut program = Program::start(&home);
    let (text, is_error) = program.call(1, "deneme");
    assert!(is_error && text.contains("freefall install"), "{text}");
    program.end();
}

/// A program that takes a call back, or ends, takes the call to the service with it.
#[test]
fn a_call_that_is_taken_back_hangs_up() {
    let home = Home::new();
    home.switch("on");
    let service = UnixListener::bind(home.socket()).expect("free");
    let mut program = Program::start(&home);
    program.say(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "ask_iphone", "arguments": {"request": "deneme"}, "_meta": {"progressToken": "t"}}}).to_string());
    let (stream, _) = service.accept().expect("a call");
    stream.set_read_timeout(Some(std::time::Duration::from_secs(20))).expect("set");
    let mut lines = BufReader::new(stream).lines();
    lines.nth(1).expect("the request").expect("read");
    let progress = program.hear();
    assert_eq!((progress["method"].as_str(), progress["params"]["progressToken"].as_str(), progress["params"]["progress"].as_u64()), (Some("notifications/progress"), Some("t"), Some(1)));
    program.say(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":1}}"#);
    assert!(lines.next().is_none(), "it hangs up");
    assert_eq!(program.ask(2, "ping", json!({}))["result"], json!({}), "and nothing more is said about the call");
    program.end();
}
