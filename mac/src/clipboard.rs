//! The phone's clipboard, borrowed for a moment to type any text in any language. What the owner had on it is kept in
//! memory for that moment, never written down, and put back.

use std::time::Duration;

use idevice::xpc::XPCObject;
use idevice::{IdeviceError, ReadWrite, RemoteXpcClient};
use plist::{Dictionary, Value};

pub const SERVICE: &str = "com.apple.coredevice.pasteboardservice";

const GENERAL: &str = "com.apple.UIKit.pboard.general";
const TEXT_TYPES: [&str; 2] = ["public.utf8-plain-text", "public.text"];
/// An app that lists data it cannot produce would block the clipboard for a minute.
const PATIENCE: Duration = Duration::from_millis(1500);

pub struct Clipboard {
    service: RemoteXpcClient<Box<dyn ReadWrite>>,
    writes: i64,
}

/// What was on the clipboard. Its content is never printed.
pub struct Contents(Vec<Value>);

impl Clipboard {
    pub async fn open(stream: Box<dyn ReadWrite>) -> Result<Self, IdeviceError> {
        let mut service = RemoteXpcClient::new(stream).await?;
        service.do_handshake().await?;
        Ok(Self { service, writes: 0 })
    }

    /// `None` when the phone does not let anyone read it, for example a password or something from another device.
    pub async fn read(&mut self) -> Option<Contents> {
        let request = dictionary(vec![
            ("command", "PULL".into()),
            ("pasteboardName", GENERAL.into()),
            ("dataPolicy", dictionary(vec![("allResolved", dictionary(vec![]))])),
        ]);
        let answer = tokio::time::timeout(PATIENCE, self.exchange(request)).await.ok()?.ok()?;
        let answer = answer.as_dictionary()?;
        let board = answer.get("pasteboard").and_then(Value::as_dictionary).unwrap_or(answer);
        let items = board.get("items")?.as_array()?;
        items.iter().map(readable).collect::<Option<Vec<_>>>().map(Contents)
    }

    pub async fn write_text(&mut self, text: &str) -> Result<(), IdeviceError> {
        let data = TEXT_TYPES.iter().map(|kind| (*kind, dictionary(vec![("data", Value::Data(text.as_bytes().to_vec()))]))).collect();
        let types = Value::Array(TEXT_TYPES.iter().map(|kind| (*kind).into()).collect());
        self.write(vec![dictionary(vec![("types", types), ("data", dictionary(data))])]).await
    }

    pub async fn restore(&mut self, contents: Contents) -> Result<(), IdeviceError> {
        self.write(contents.0).await
    }

    async fn write(&mut self, items: Vec<Value>) -> Result<(), IdeviceError> {
        self.writes += 1;
        // naming a source keeps the text on the phone; without it iCloud would copy it to the owner's other devices
        let source = vec![("nonce", "freefall".into()), ("pasteboardName", GENERAL.into()), ("changeCount", self.writes.into())];
        let request = dictionary(vec![
            ("command", "SET".into()),
            ("pasteboardName", GENERAL.into()),
            ("items", Value::Array(items)),
            ("sourceMetadata", dictionary(source)),
        ]);
        self.exchange(request).await.map(drop)
    }

    async fn exchange(&mut self, request: Value) -> Result<Value, IdeviceError> {
        self.service.send_object(XPCObject::from(request), true).await?;
        self.service.recv().await
    }
}

/// An item with only the data the phone really handed over; `None` if it handed over nothing of it.
fn readable(item: &Value) -> Option<Value> {
    let data = item.as_dictionary()?.get("data")?.as_dictionary()?;
    let held: Dictionary = data
        .iter()
        .filter(|(_, entry)| entry.as_dictionary().is_some_and(|entry| entry.contains_key("data")))
        .map(|(kind, entry)| (kind.clone(), entry.clone()))
        .collect();
    let types: Vec<Value> = held.keys().map(|kind| kind.as_str().into()).collect();
    (!held.is_empty()).then(|| dictionary(vec![("types", Value::Array(types)), ("data", Value::Dictionary(held))]))
}

fn dictionary(entries: Vec<(&str, Value)>) -> Value {
    Value::Dictionary(entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}
