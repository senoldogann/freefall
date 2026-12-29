//! `NSKeyedArchiver` blobs, the language of Apple's accessibility translator: requests are written, responses are read.

use std::collections::HashMap;
use std::io::Cursor;

use plist::{Dictionary, Uid, Value};
use serde::{Deserialize, Serialize};

use super::AxError;

/// An element as the phone names it: the process it lives in and an id within that process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjectRef {
    pub pid: i64,
    pub id: u64,
    pub is_app: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Param {
    Int(i64),
    Ints(Vec<i64>),
    Text(String),
    /// A place on the screen, in points.
    Point(f64, f64),
}

/// An `AXPTranslatorRequest`.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub kind: i64,
    pub attribute: i64,
    pub action: i64,
    pub object: Option<ObjectRef>,
    pub params: Vec<(&'static str, Param)>,
    /// Who asks: the translator shows each kind of client a different tree.
    pub client: i64,
}

impl Request {
    /// The process it is about, if it is about one.
    pub fn about(&self) -> Option<i64> {
        let named = || self.params.iter().find_map(|(name, value)| if let ("pid", Param::Int(pid)) = (*name, value) { Some(*pid) } else { None });
        self.object.map(|object| object.pid).or_else(named)
    }
}

/// An `AXPTranslatorResponse`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub kind: i64,
    /// Not 0 when the phone reports something by itself instead of answering.
    pub notification: i64,
    pub error: i64,
    pub result: Data,
}

/// A value out of an archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Data {
    Null,
    Bool(bool),
    /// Written as text: ids go up to the largest u64, and serde reads no i128 inside a message that says its kind itself.
    Int(#[serde(with = "as_text")] i128),
    Real(f64),
    Text(String),
    Bytes(Vec<u8>),
    Rect(f64, f64, f64, f64),
    List(Vec<Data>),
    Map(Vec<(Data, Data)>),
    Object { class: String, fields: HashMap<String, Data> },
}

mod as_text {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &i128, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(value)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<i128, D::Error> {
        String::deserialize(from)?.parse().map_err(D::Error::custom)
    }
}

impl Data {
    pub fn int(&self) -> Option<i128> {
        match self {
            Self::Int(value) => Some(*value),
            Self::Bool(value) => Some(i128::from(*value)),
            Self::Real(value) => Some(*value as i128),
            _ => None,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Self::Text(value) => value.clone(),
            Self::Int(value) => value.to_string(),
            Self::Real(value) => value.to_string(),
            Self::Bool(value) => i32::from(*value).to_string(),
            _ => String::new(),
        }
    }

    pub fn object(&self) -> Option<ObjectRef> {
        let Self::Object { class, fields } = self else { return None };
        (class == "AXPTranslationObject").then(|| ObjectRef {
            pid: fields.get("pid").and_then(Self::int).unwrap_or(0) as i64,
            id: fields.get("objectID").and_then(Self::int).unwrap_or(0) as u64,
            is_app: fields.get("isApplicationElement").and_then(Self::int) == Some(1),
        })
    }
}

/// Collects the objects of one archive; the first is always `$null`.
struct Writer {
    objects: Vec<Value>,
    classes: HashMap<&'static str, Uid>,
}

impl Writer {
    fn new() -> Self {
        Self { objects: vec![Value::String("$null".into())], classes: HashMap::new() }
    }

    fn add(&mut self, value: Value) -> Value {
        self.objects.push(value);
        Value::Uid(Uid::new(self.objects.len() as u64 - 1))
    }

    fn instance(&mut self, class: &'static str, fields: Vec<(&str, Value)>) -> Value {
        let uid = match self.classes.get(class) {
            Some(uid) => *uid,
            None => {
                let mut description = Dictionary::new();
                description.insert("$classname".into(), class.into());
                description.insert("$classes".into(), Value::Array(vec![class.into(), "NSObject".into()]));
                self.objects.push(Value::Dictionary(description));
                let uid = Uid::new(self.objects.len() as u64 - 1);
                self.classes.insert(class, uid);
                uid
            }
        };
        let mut object: Dictionary = fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect();
        object.insert("$class".into(), Value::Uid(uid));
        self.add(Value::Dictionary(object))
    }

    fn list(&mut self, items: Vec<Value>) -> Value {
        self.instance("NSArray", vec![("NS.objects", Value::Array(items))])
    }

    fn map(&mut self, entries: Vec<(&str, Value)>) -> Value {
        let (keys, values) = entries.into_iter().map(|(key, value)| (self.add(key.into()), value)).unzip();
        self.instance("NSDictionary", vec![("NS.keys", Value::Array(keys)), ("NS.objects", Value::Array(values))])
    }

    fn typed(&mut self, name: &str, value: Value) -> Value {
        let name = self.add(name.into());
        self.map(vec![("ObjectType", name), ("Value", value)])
    }

    fn finish(self, root: Value) -> Vec<u8> {
        let mut top = Dictionary::new();
        top.insert("root".into(), root);
        let mut archive = Dictionary::new();
        archive.insert("$archiver".into(), "NSKeyedArchiver".into());
        archive.insert("$version".into(), Value::Integer(100_000.into()));
        archive.insert("$top".into(), Value::Dictionary(top));
        archive.insert("$objects".into(), Value::Array(self.objects));
        let mut bytes = Vec::new();
        plist::to_writer_binary(&mut bytes, &Value::Dictionary(archive)).expect("writing into memory cannot fail");
        bytes
    }
}

/// An archive holding one plain value.
pub fn encode(value: Value) -> Vec<u8> {
    let mut writer = Writer::new();
    let root = writer.add(value);
    writer.finish(root)
}

pub fn encode_numbers(entries: &[(&str, i64)]) -> Vec<u8> {
    let mut writer = Writer::new();
    let entries = entries.iter().map(|(key, value)| (*key, writer.add(Value::Integer((*value).into())))).collect();
    let root = writer.map(entries);
    writer.finish(root)
}

/// An archive that holds nothing.
pub fn encode_nothing() -> Vec<u8> {
    let mut writer = Writer::new();
    let root = writer.instance("NSNull", Vec::new());
    writer.finish(root)
}

/// An `AXAuditElement`, as the inspector of iOS wants to be told of an element: `token` is what the screen reader calls it.
pub fn encode_element(token: &[u8]) -> Vec<u8> {
    let mut writer = Writer::new();
    let token = writer.add(Value::Data(token.to_vec()));
    let token = writer.typed("passthrough", token);
    let fields = writer.map(vec![("PlatformElementValue_v1", token)]);
    let fields = writer.typed("passthrough", fields);
    let root = writer.typed("AXAuditElement_v1", fields);
    writer.finish(root)
}

pub fn encode_request(request: &Request) -> Vec<u8> {
    let mut writer = Writer::new();
    let null = || Value::Uid(Uid::new(0));
    let object = request.object.map_or_else(null, |object| {
        let id = writer.add(Value::Integer(object.id.into()));
        writer.instance(
            "AXPTranslationObject",
            vec![
                ("bridgeDelegateToken", null()),
                // Apple's own spelling
                ("didPopuldateAppInfo", Value::Boolean(false)),
                ("isApplicationElement", Value::Boolean(object.is_app)),
                ("objectID", id),
                ("pid", Value::Integer(object.pid.into())),
                ("rawElementData", null()),
            ],
        )
    });
    let params = if request.params.is_empty() {
        null()
    } else {
        let entries = request.params.iter().map(|(key, param)| (*key, encode_param(&mut writer, param))).collect();
        writer.map(entries)
    };
    let root = writer.instance(
        "AXPTranslatorRequest",
        vec![
            ("requestType", Value::Integer(request.kind.into())),
            ("attributeType", Value::Integer(request.attribute.into())),
            ("actionType", Value::Integer(request.action.into())),
            ("clientType", Value::Integer(request.client.into())),
            ("translation", object),
            ("parameters", params),
        ],
    );
    writer.finish(root)
}

fn encode_param(writer: &mut Writer, param: &Param) -> Value {
    match param {
        Param::Int(value) => writer.add(Value::Integer((*value).into())),
        Param::Text(value) => writer.add(Value::String(value.clone())),
        Param::Point(x, y) => {
            let text = writer.add(Value::String(format!("{{{x}, {y}}}")));
            writer.instance("NSValue", vec![("NS.pointval", text), ("NS.special", Value::Integer(1.into()))])
        }
        Param::Ints(values) => {
            let items = values.iter().map(|value| writer.add(Value::Integer((*value).into()))).collect();
            writer.list(items)
        }
    }
}

/// Archives nest a handful of levels; anything deeper is a cycle.
const DEEPEST: usize = 64;

pub fn decode(bytes: &[u8]) -> Result<Data, AxError> {
    let broken = |what: &str| AxError::Archive(what.to_owned());
    let archive = Value::from_reader(Cursor::new(bytes)).map_err(|error| AxError::Archive(error.to_string()))?;
    let archive = archive.as_dictionary().ok_or_else(|| broken("not a dictionary"))?;
    let objects = archive.get("$objects").and_then(Value::as_array).ok_or_else(|| broken("no objects"))?;
    let top = archive.get("$top").and_then(Value::as_dictionary).ok_or_else(|| broken("no top object"))?;
    let root = top.get("root").or_else(|| top.values().next()).ok_or_else(|| broken("no root"))?;
    Ok(resolve(objects, root, 0))
}

fn resolve(objects: &[Value], value: &Value, depth: usize) -> Data {
    if depth > DEEPEST {
        return Data::Null;
    }
    match value {
        Value::Uid(uid) => match objects.get(uid.get() as usize) {
            Some(Value::String(text)) if text == "$null" => Data::Null,
            Some(object) => resolve(objects, object, depth + 1),
            None => Data::Null,
        },
        Value::Boolean(value) => Data::Bool(*value),
        Value::Integer(value) => {
            Data::Int(value.as_signed().map(i128::from).or_else(|| value.as_unsigned().map(i128::from)).unwrap_or(0))
        }
        Value::Real(value) => Data::Real(*value),
        Value::String(text) => Data::Text(text.clone()),
        Value::Data(bytes) => Data::Bytes(bytes.clone()),
        Value::Array(items) => Data::List(items.iter().map(|item| resolve(objects, item, depth + 1)).collect()),
        Value::Dictionary(fields) => resolve_instance(objects, fields, depth),
        _ => Data::Null,
    }
}

fn resolve_instance(objects: &[Value], fields: &Dictionary, depth: usize) -> Data {
    let class = fields.get("$class").and_then(Value::as_uid).and_then(|uid| objects.get(uid.get() as usize));
    let class = class.and_then(Value::as_dictionary).and_then(|class| class.get("$classname")).and_then(Value::as_string);
    let field = |key: &str| fields.get(key).map_or(Data::Null, |value| resolve(objects, value, depth + 1));
    let list = |key: &str| match field(key) {
        Data::List(items) => items,
        _ => Vec::new(),
    };
    match class.unwrap_or_default() {
        "NSDictionary" | "NSMutableDictionary" => Data::Map(list("NS.keys").into_iter().zip(list("NS.objects")).collect()),
        "NSArray" | "NSMutableArray" | "NSSet" | "NSMutableSet" => Data::List(list("NS.objects")),
        "NSString" | "NSMutableString" => field("NS.string"),
        "NSAttributedString" | "NSMutableAttributedString" => field("NSString"),
        "NSData" | "NSMutableData" => field("NS.data"),
        "NSValue" if fields.contains_key("NS.rectval") => match numbers(&field("NS.rectval").text())[..] {
            [x, y, width, height] => Data::Rect(x, y, width, height),
            _ => Data::Null,
        },
        class => Data::Object {
            class: class.to_owned(),
            fields: fields
                .iter()
                .filter(|(key, _)| *key != "$class")
                .map(|(key, value)| (key.clone(), resolve(objects, value, depth + 1)))
                .collect(),
        },
    }
}

/// The numbers in "{{16, 377}, {400, 50}}".
fn numbers(text: &str) -> Vec<f64> {
    text.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e')))
        .filter_map(|part| part.parse().ok())
        .filter(|number: &f64| number.is_finite())
        .collect()
}

pub fn decode_response(bytes: &[u8]) -> Result<Response, AxError> {
    let Data::Object { class, mut fields } = decode(bytes)? else {
        return Err(AxError::Archive("the answer is not an object".into()));
    };
    if class != "AXPTranslatorResponse" {
        return Err(AxError::Archive(format!("unexpected answer {class}")));
    }
    let number = |name: &str| fields.get(name).and_then(Data::int).unwrap_or(0) as i64;
    let (kind, notification, error) = (number("associatedRequestType"), number("notification"), number("error"));
    Ok(Response {
        kind,
        notification,
        error,
        result: fields.remove("resultData").unwrap_or(Data::Null),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_survives_its_own_archive() {
        let object = ObjectRef { pid: 42, id: u64::MAX - 7, is_app: true };
        let request = Request {
            kind: 3,
            attribute: 53,
            action: 0,
            object: Some(object),
            params: vec![("value", Param::Text("ağrı".into())), ("attributes", Param::Ints(vec![8, 9]))],
            client: 2,
        };
        let Ok(Data::Object { class, fields }) = decode(&encode_request(&request)) else { panic!("not an object") };
        assert_eq!(class, "AXPTranslatorRequest");
        assert_eq!(fields["attributeType"], Data::Int(53));
        assert_eq!(fields["translation"].object(), Some(object));
        let Data::Map(params) = &fields["parameters"] else { panic!("no parameters") };
        assert_eq!(params[0], (Data::Text("value".into()), Data::Text("ağrı".into())));
        assert_eq!(params[1].1, Data::List(vec![Data::Int(8), Data::Int(9)]));
    }

    /// As iOS's own `AXAuditObjectTransportManager` writes it (simulator, 27.2).
    #[test]
    fn an_element_is_told_as_the_inspector_wants_it() {
        let map = |entries: Vec<(&str, Data)>| Data::Map(entries.into_iter().map(|(name, value)| (Data::Text(name.into()), value)).collect());
        let typed = |name: &str, value: Data| map(vec![("ObjectType", Data::Text(name.into())), ("Value", value)]);
        let fields = map(vec![("PlatformElementValue_v1", typed("passthrough", Data::Bytes(vec![7; 20])))]);
        assert_eq!(decode(&encode_element(&[7; 20])).ok(), Some(typed("AXAuditElement_v1", typed("passthrough", fields))));
    }

    #[test]
    fn frames_are_read_from_their_text() {
        assert_eq!(numbers("{{20, 377.5}, {400, 50}}"), vec![20.0, 377.5, 400.0, 50.0]);
    }
}
