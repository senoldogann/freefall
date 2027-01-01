//! A real iOS in a simulator, read and pressed by our own reader: `tools/simulator-eyes.m` hands each request to the simulator as the service of an iPhone takes it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use freefall::ax::archive::{decode_response, encode_request};
use freefall::ax::{self, AxError, Element, ObjectRef, Rect, Request, Response, Translator};
use freefall::core::command;
use freefall::core::conceal;
use freefall::core::layout::Installed;
use freefall::core::screen::{HOME_SCREEN, Screen};
use freefall::phone::{PhoneError, Spot};
use freefall::ports::Device;
use futures_util::future::join_all;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::oneshot;

const SAFARI: &str = "com.apple.mobilesafari";
/// The phone waits so long for an answer, too.
const LONGEST: Duration = Duration::from_secs(6);
/// So long a page may take to come. The first one after a start took more than 30 s now and then.
const COMES: Duration = Duration::from_secs(90);

type Waiting = Arc<Mutex<HashMap<u32, oneshot::Sender<Vec<u8>>>>>;

/// Serves the files of a folder at an address of their own for as long as the test runs. The simulator is on the network of the Mac.
async fn serve(folder: &Path) -> std::io::Result<String> {
    let door = TcpListener::bind("127.0.0.1:0").await?;
    let (address, folder) = (format!("http://{}/", door.local_addr()?), folder.to_owned());
    tokio::spawn(async move {
        while let Ok((visitor, _)) = door.accept().await {
            tokio::spawn(hand_out(visitor, folder.clone()));
        }
    });
    Ok(address)
}

/// One file for each visit, and nothing that lies outside of the folder.
async fn hand_out(mut visitor: TcpStream, folder: PathBuf) -> std::io::Result<()> {
    let mut asked = vec![0; 8192];
    let length = visitor.read(&mut asked).await?;
    let asked = String::from_utf8_lossy(&asked[..length]).into_owned();
    let wanted = asked.split_whitespace().nth(1).and_then(|path| path.split(['?', '#']).next()).unwrap_or_default().trim_start_matches('/');
    let file = folder.join(if wanted.is_empty() || wanted.ends_with('/') { format!("{wanted}index.html") } else { wanted.to_owned() });
    let kind = match file.extension().and_then(|kind| kind.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    };
    let (state, body) = match tokio::fs::read(&file).await {
        Ok(body) if !wanted.contains("..") => ("200 OK", body),
        _ => ("404 Not Found", Vec::new()),
    };
    visitor.write_all(format!("HTTP/1.1 {state}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).await?;
    visitor.write_all(&body).await
}

pub struct Eyes {
    _program: Child,
    input: tokio::sync::Mutex<ChildStdin>,
    waiting: Waiting,
    next: AtomicU32,
}

impl Eyes {
    fn open(program: &Path, simulator: &str) -> std::io::Result<Self> {
        let mut program = Command::new(program).arg(simulator).stdin(Stdio::piped()).stdout(Stdio::piped()).kill_on_drop(true).spawn()?;
        let (Some(input), Some(mut output)) = (program.stdin.take(), program.stdout.take()) else { return Err(std::io::Error::other("no pipes")) };
        let waiting = Waiting::default();
        let answers = Arc::clone(&waiting);
        tokio::spawn(async move {
            while let (Ok(number), Ok(length)) = (output.read_u32_le().await, output.read_u32_le().await) {
                let mut answer = vec![0; length as usize];
                if output.read_exact(&mut answer).await.is_err() {
                    break;
                }
                if let Some(asked) = answers.lock().unwrap_or_else(PoisonError::into_inner).remove(&number) {
                    let _ = asked.send(answer);
                }
            }
        });
        Ok(Self { _program: program, input: input.into(), waiting, next: AtomicU32::new(1) })
    }
}

impl Translator for Eyes {
    async fn ask(&self, request: Request) -> Result<Response, AxError> {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let (sender, answer) = oneshot::channel();
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner).insert(number, sender);
        let archive = encode_request(&request);
        let mut all = number.to_le_bytes().to_vec();
        all.extend((archive.len() as u32).to_le_bytes());
        all.extend(archive);
        self.input.lock().await.write_all(&all).await?;
        let answer = tokio::time::timeout(LONGEST, answer).await.map_err(|_| AxError::Timeout(request.kind))?.map_err(|_| AxError::Closed)?;
        decode_response(&answer)
    }
}

/// Fingers, keys, apps and pictures come from the program that drives the simulator.
pub struct SimulatorPhone {
    eyes: Eyes,
    /// Where the pages of the test are.
    pages: String,
    hands: String,
    secrets: Mutex<conceal::Secrets>,
}

impl SimulatorPhone {
    /// The simulator that somebody has started, with a page of this folder or an address open in its Safari. Says why, if there is none.
    pub async fn start(folder: &Path, page: Option<&str>) -> Result<Self, String> {
        let simulator = std::env::var("SIMULATOR").map_err(|_| "there is no simulator")?;
        let (source, program) = (Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/simulator-eyes.m"), Path::new(env!("CARGO_TARGET_TMPDIR")).join("simulator-eyes"));
        let built = Command::new("clang").args(["-fobjc-arc", "-framework", "Foundation", "-o"]).args([&program, &source]).status().await.map_err(|error| error.to_string())?;
        if !built.success() {
            return Err(format!("{} was not built", source.display()));
        }
        let eyes = Eyes::open(&program, &simulator).map_err(|error| error.to_string())?;
        let pages = serve(folder).await.map_err(|error| error.to_string())?;
        let mut phone = Self { eyes, pages, hands: std::env::var("HANDS").unwrap_or("agent-device".into()), secrets: Mutex::default() };
        phone.show(page.unwrap_or("index.html")).await?;
        Ok(phone)
    }

    /// Opens a page of the folder, or an address, and waits until something of a page is there.
    pub async fn show(&mut self, page: &str) -> Result<(), String> {
        let address = if page.contains("://") { page.to_owned() } else { format!("{}{page}", self.pages) };
        self.go_to(SAFARI, Some(&address)).await.map_err(|error| error.to_string())?;
        let start = Instant::now();
        while self.said().await?.is_empty() {
            if start.elapsed() > COMES {
                return Err(format!("{address} did not come"));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        Ok(())
    }

    /// Puts the pages of the arena into the state with which this part of a task begins, and opens the first.
    pub async fn prepare(&mut self, task: &str, part: usize) -> Result<(), String> {
        self.show(&format!("reset.html?task={task}&stage={part}")).await?;
        // there is nothing to reset where a part goes on with what the one before has left
        if self.awaited(&["Reset everything", "To where it begins"]).await? == "Reset everything" {
            self.press("Reset everything").await?;
            self.awaited(&["Done. Everything is as at the start."]).await?;
        }
        self.press("To where it begins").await?;
        while self.said().await?.contains("To where it begins") {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        Ok(())
    }

    /// Waits for one of these words to stand on the page, and says for which.
    pub async fn awaited<'a>(&self, names: &[&'a str]) -> Result<&'a str, String> {
        let start = Instant::now();
        loop {
            let said = self.said().await?;
            if let Some(name) = names.iter().find(|name| said.lines().any(|line| line == **name)) {
                return Ok(name);
            }
            if start.elapsed() > COMES {
                return Err(format!("none of {names:?} came, but:\n{said}"));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Presses what is called so on the page.
    pub async fn press(&self, name: &str) -> Result<(), String> {
        let all = self.front().await.map_err(|error| error.to_string())?;
        let element = all.iter().find(|element| element.label == name && element.traits & (ax::traits::BUTTON | ax::traits::LINK) != 0).ok_or(format!("nothing in sight is called {name}"))?;
        ax::act(&self.eyes, element.object, ax::Act::Press).await.map(drop).map_err(|error| error.to_string())
    }

    /// Every name that stands on the page, seen or not, a line for each.
    pub async fn said(&self) -> Result<String, String> {
        self.names().await.map(|names| names.join("\n")).map_err(|error| error.to_string())
    }

    async fn names(&self) -> Result<Vec<String>, AxError> {
        let mut names = Vec::new();
        for web in ax::webs(&self.eyes, ax::front_app(&self.eyes).await?).await? {
            let page = ax::snapshot(&self.eyes, web, &[ax::native::LABEL, ax::native::VALUE, ax::native::TRAITS, ax::native::FRAME]).await?;
            names.extend(ax::stops(&ax::nodes(&page)).map(|node| node.label.clone()));
        }
        Ok(names)
    }

    async fn hand(&self, arguments: &[&str]) -> Result<(), PhoneError> {
        let done = Command::new(&self.hands).args(arguments).output().await.map_err(|error| PhoneError::Ax(error.into()))?;
        if done.status.success() {
            return Ok(());
        }
        let why = String::from_utf8_lossy(&done.stderr).lines().next().unwrap_or_default().to_owned();
        println!("{arguments:?}: {why}");
        Err(PhoneError::Keyboard(why))
    }

    async fn size(&self) -> Result<Rect, PhoneError> {
        Ok(ax::look_at(&self.eyes, ax::front_app(&self.eyes).await?).await?.frame)
    }

    /// Where a thing of the page stands once it is in sight and holds still.
    async fn place(&self, object: ObjectRef) -> Result<(f64, f64), PhoneError> {
        let screen = self.size().await?;
        let (mut last, mut was_brought) = (Rect::default(), false);
        for _ in 0..20 {
            let frame = ax::look_at(&self.eyes, object).await?.frame;
            // over the keyboard, which takes the lower half, unless the page ends there and the keyboard is still to come
            let lowest = if was_brought { 0.88 } else { 0.55 };
            if frame == last && (screen.height * 0.08..screen.height * lowest).contains(&frame.center().1) {
                return Ok(frame.center());
            }
            if frame == last {
                ax::act(&self.eyes, object, ax::Act::ScrollToVisible).await?;
                was_brought = true;
            }
            last = frame;
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Err(PhoneError::NotTyped)
    }

    /// Everything that is in front. The order of VoiceOver ends before a page of the web here, and on an iPhone it goes on in it.
    pub async fn front(&self) -> Result<Vec<Element>, AxError> {
        self.read(false).await
    }

    /// The same with what lies outside of the screen.
    pub async fn everything(&self) -> Result<Vec<Element>, AxError> {
        self.read(true).await
    }

    async fn read(&self, is_all: bool) -> Result<Vec<Element>, AxError> {
        let mut native = ax::read_front(&self.eyes, &ax::Skeleton::default()).await?.elements;
        let Some(app) = native.first().cloned() else { return Ok(native) };
        let covers = |element: &Element| element.frame.width >= app.frame.width && element.frame.height >= app.frame.height;
        // what lies over all of it hides it
        if native.iter().skip(1).any(covers) {
            return Ok(native);
        }
        // and what the bar of the browser or the keyboard lies over is not told on an iPhone
        let covered = native.iter().skip(1).map(|element| element.frame.y).filter(|top| *top > app.frame.height / 2.0).fold(f64::INFINITY, f64::min);
        let mut all = vec![native.remove(0)];
        for web in ax::webs(&self.eyes, app.object).await? {
            let Some(told) = ax::told_by(&self.eyes, web).await? else { continue };
            let look = async |stop: ax::Stop| match stop.told {
                Some(element) => Some(element),
                None => ax::look_at(&self.eyes, stop.object).await.ok(),
            };
            all.extend(join_all(told.stops.into_iter().map(look)).await.into_iter().flatten().filter(|element| is_all || element.frame.center().1 < covered));
        }
        Ok([all, native].concat())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Device for SimulatorPhone {
    type Eyes = Eyes;
    type Typing = ();

    fn is_in_reach(&self) -> bool {
        true
    }

    fn eyes(&self) -> &Eyes {
        &self.eyes
    }

    async fn reopen_eyes(&mut self) -> Result<(), PhoneError> {
        Ok(())
    }

    fn conceal(&self, elements: Vec<Element>, may_show_codes: bool) -> conceal::Concealed {
        conceal::conceal(elements, &mut lock(&self.secrets), may_show_codes)
    }

    fn is_secret(&self, field: ObjectRef) -> bool {
        lock(&self.secrets).contains(&field)
    }

    fn hide(&self, field: ObjectRef, text: &str) {
        lock(&self.secrets).hide(field, text);
    }

    async fn read_front(&self, owner: &str, _last: &Screen) -> Result<Screen, AxError> {
        let elements = self.front().await?;
        let app = elements.first().map(|app| app.object).ok_or(AxError::Closed)?;
        let bundle_id = ax::bundle_id(&self.eyes, app).await?;
        Ok(freefall::agent::shown(self, ax::Page { elements, bundle_id }, owner))
    }

    async fn open(&mut self, bundle_id: &str, link: Option<&str>) -> Result<i64, PhoneError> {
        if bundle_id == HOME_SCREEN {
            self.hand(&["home"]).await?;
        } else {
            self.hand(&[&["open", bundle_id], link.as_slice(), &["--no-snapshot"]].concat()).await?;
        }
        Ok(ax::front_app(&self.eyes).await?.pid)
    }

    async fn touch(&mut self, spot: Spot, hold: Duration) -> Result<(), PhoneError> {
        let Rect { width, height, .. } = self.size().await?;
        self.hand(&["press", &(spot.x * width).to_string(), &(spot.y * height).to_string(), "--hold-ms", &hold.as_millis().to_string()]).await
    }

    async fn drag(&mut self, start: Spot, end: Spot, _time: Duration) -> Result<(), PhoneError> {
        let Rect { width, height, .. } = self.size().await?;
        // the very edge is no place for a finger here
        let places = [start.x * width, start.y * height, end.x * width, end.y * height].map(|place| place.round().max(1.0).to_string());
        self.hand(&["swipe", &places[0], &places[1], &places[2], &places[3]]).await
    }

    async fn slide(&mut self, start: Spot, end: Spot) -> Result<(), PhoneError> {
        self.drag(start, end, Duration::ZERO).await
    }

    fn prepare_typing(&mut self, _text: &str) -> impl Future<Output = Result<(), PhoneError>> + use<> {
        async { Ok(()) }
    }

    async fn paste(&mut self, _typing: (), field: ObjectRef, text: &str) -> Result<(), PhoneError> {
        // The helper writes where a finger can reach, and an iPhone wherever the cursor is. Letters get lost now and then where the Mac is busy, so each step is looked at before the next one
        for _ in 0..5 {
            let (x, y) = self.place(field).await?;
            let there = ax::look_at(&self.eyes, field).await?;
            // an empty field tells its hint as what stands in it
            let is_hint = [&there.placeholder, &there.label].contains(&&there.value);
            match if is_hint { 0 } else { there.value.chars().count() } {
                _ if there.value == text => return Ok(()),
                0 if self.hand(&["fill", &x.to_string(), &y.to_string(), text]).await.is_ok() => return Ok(()),
                0 => {}
                // a light simulator has no keyboard with which the helper could empty a field: a finger puts the cursor behind what is there, and that is taken back letter by letter
                letters => {
                    self.hand(&["press", &(there.frame.x + there.frame.width - 6.0).to_string(), &y.to_string()]).await?;
                    drop(self.hand(&["type", &"\u{8}".repeat(letters)]).await);
                }
            }
        }
        Err(PhoneError::NotTyped)
    }

    async fn write_numbers(&mut self, field: ObjectRef, text: &str, ids: &[u64]) -> Result<(), PhoneError> {
        let whole = lock(&self.secrets).whole(text, ids).ok_or(PhoneError::NotTyped)?;
        self.paste((), field, &whole).await
    }

    async fn take_back(&mut self, _typing: ()) -> Result<(), PhoneError> {
        Ok(())
    }

    fn let_go(&mut self) {}

    async fn press_return(&mut self) -> Result<(), PhoneError> {
        self.hand(&["keyboard", "return"]).await
    }

    async fn picture(&mut self) -> Result<Vec<u8>, PhoneError> {
        let path = std::env::temp_dir().join(format!("simulator-{}.png", std::process::id()));
        // as fine as the one of an iPhone: on one of 402 points across, two questions about a chart were answered wrongly (2026-12-31)
        self.hand(&["screenshot", &path.to_string_lossy(), "--pixel-density", "3"]).await?;
        let picture = std::fs::read(&path).map_err(|_| PhoneError::Missing("camera"))?;
        std::fs::remove_file(&path).map_err(|_| PhoneError::Missing("camera"))?;
        freefall::picture::small(&picture).map_err(|_| PhoneError::Missing("camera"))
    }

    async fn perform(&mut self, _command: &command::Command) -> Result<bool, PhoneError> {
        Err(PhoneError::Missing("command"))
    }

    async fn home_screen(&mut self) -> Result<(plist::Value, Vec<Installed>), PhoneError> {
        Err(PhoneError::Missing("home screen"))
    }

    async fn arrange(&mut self, _layout: plist::Value) -> Result<(), PhoneError> {
        Err(PhoneError::Missing("home screen"))
    }
}
