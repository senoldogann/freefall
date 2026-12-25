//! The home screen of the simulated phone. It tells a list and takes something else back, as iOS does.

use freefall::core::layout::Installed;
use plist::{Dictionary, Value};

const NAMES: [&str; 12] = ["Telefon", "Safari", "WhatsApp", "Mesajlar", "Spotify", "YouTube", "Netflix", "Notlar", "Takvim", "Banka", "Harita", "Kitap"];

fn id(name: &str) -> String {
    format!("com.{}", name.to_lowercase())
}

pub fn installed() -> Vec<Installed> {
    NAMES.map(|name| Installed { id: id(name), name: name.into(), is_hidden: false }).to_vec()
}

fn fields(entries: Vec<(&str, Value)>) -> Value {
    Value::Dictionary(entries.into_iter().map(|(name, value)| (name.to_owned(), value)).collect::<Dictionary>())
}

fn app(id: &str) -> Value {
    let name = installed().into_iter().find(|app| app.id == id).map_or(id.to_owned(), |app| app.name);
    fields(vec![("bundleIdentifier", id.into()), ("displayIdentifier", id.into()), ("displayName", name.into())])
}

/// Telephone and Safari in the dock, two pages, and the books only in the App Library.
pub fn first() -> Value {
    let page = |names: &[&str]| Value::Array(names.iter().map(|name| app(&id(name))).collect());
    let widget = fields(vec![("gridSize", "medium".into()), ("containerBundleIdentifier", "com.apple.weather".into())]);
    let mut second = page(&["WhatsApp", "Mesajlar", "Spotify", "YouTube", "Netflix"]).into_array().unwrap_or_default();
    second.insert(0, widget);
    Value::Array(vec![page(&["Telefon", "Safari"]), Value::Array(second), page(&["Notlar", "Takvim", "Banka", "Harita"])])
}

/// What iOS tells after it was given this. What nobody mentions lands on the last page.
pub fn laid(given: &Value) -> Value {
    fn told(thing: &Value) -> Value {
        match thing {
            Value::String(id) => app(id),
            Value::Dictionary(folder) if folder.contains_key("iconLists") => {
                let pages = folder.get("iconLists").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_array);
                let mut folder = folder.clone();
                folder.insert("iconLists".into(), Value::Array(pages.map(|page| Value::Array(page.iter().map(told).collect())).collect()));
                Value::Dictionary(folder)
            }
            other => other.clone(),
        }
    }
    let list = |name: &str| given.as_dictionary().and_then(|given| given.get(name)).and_then(Value::as_array).cloned().unwrap_or_default();
    let page = |things: &Vec<Value>| Value::Array(things.iter().map(told).collect());
    let mentioned = format!("{given:?}");
    let forgotten: Vec<Value> = installed().iter().filter(|app| !mentioned.contains(&format!("\"{}\"", app.id))).map(|forgotten| app(&forgotten.id)).collect();
    let pages = list("iconLists").iter().filter_map(Value::as_array).map(page).collect::<Vec<_>>();
    let lost = (!forgotten.is_empty()).then_some(Value::Array(forgotten));
    Value::Array(std::iter::once(page(&list("buttonBar"))).chain(pages).chain(lost).collect())
}
