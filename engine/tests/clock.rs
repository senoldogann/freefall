//! The engine takes the time shown by the app on the phone, not its own UTC (Task 58, fault 2).

use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use freefall_engine::{freefall_here_begin, freefall_here_hear, freefall_here_open};
use serde_json::{Value, json};

const SEAL: [u8; 32] = [7; 32];

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

fn folder() -> Folder {
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    let path = std::env::temp_dir().join(format!("freefall-clock-{}-{time}", std::process::id()));
    std::fs::create_dir_all(&path).expect("a folder");
    Folder(path)
}

extern "C" fn tell(line: *const c_char, context: *mut c_void) {
    // SAFETY: the sender lives until the test ends, and the line until this returns.
    let (told, line) = unsafe { (&*context.cast::<Sender<String>>(), CStr::from_ptr(line)) };
    let _ = told.send(line.to_string_lossy().into_owned());
}

/// Says something to the request with this id.
fn hear(id: &str, line: &Value) -> bool {
    let (id, line) = (CString::new(id).expect("no zero"), CString::new(line.to_string()).expect("no zero"));
    // SAFETY: both live until this returns.
    unsafe { freefall_here_hear(id.as_ptr(), line.as_ptr()) }
}

#[test]
fn the_clock_of_the_phone_is_taken_as_the_time_now() {
    let folder = folder();
    let path = CString::new(folder.0.to_str().expect("a UTF-8 folder")).expect("no zero");
    // SAFETY: both live until this returns.
    assert!(unsafe { freefall_here_open(path.as_ptr(), SEAL.as_ptr(), SEAL.len()) }, "the book opens");
    let shown = freefall::clock::now() + jiff::Span::new().hours(3);
    let request = json!({ "language": "tr", "id": "a1", "words": "Telefonu kilitle", "is_called": true, "by_phrase": false, "mode": "smart", "local_time": shown, "rehearsed_model": null,
        "apps": [{ "bundle_id": "com.apple.Preferences", "name": "Settings", "schemes": [] }] }).to_string();
    let (told, lines) = channel::<String>();
    let request = CString::new(request).expect("no zero");
    // SAFETY: the sender is leaked and lives until the test ends.
    let told = Box::leak(Box::new(told));
    let began = unsafe { freefall_here_begin(request.as_ptr(), tell, std::ptr::from_ref(told).cast_mut().cast()) };
    assert!(began, "the clock of the app, three hours ahead of UTC, begins the request");
    let last = loop {
        let text = lines.recv_timeout(Duration::from_secs(10)).expect("a line");
        let line: Value = serde_json::from_str(&text).expect("json");
        if matches!(line["type"].as_str(), Some("done" | "answer" | "failed")) {
            break line;
        }
        if line["type"] == "bridge" {
            let reply = json!({ "type": "bridge_result", "id": line["id"], "reply": { "kind": "error", "text": "closed" } });
            let _ = hear("a1", &reply);
        }
    };
    assert_eq!(last["type"].as_str(), Some("failed"), "{last}");
}
