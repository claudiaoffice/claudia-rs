//! The native menus, from the web UI's own definition (`menus.mjs` writes `menus.json`). The page says which entries
//! fit, are ticked or have another name; this only draws them.

use std::collections::HashMap;
use std::sync::LazyLock;

use gtk::gio;
use gtk::prelude::*;
use serde_json::Value;

use crate::identity::App;

static MENUS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("menus.json")).expect("menus.mjs writes JSON"));

/// What the page last said of each action.
pub type States = HashMap<String, Value>;

/// The menus of `app`: id, label and definition.
pub fn of(app: App) -> impl Iterator<Item = (&'static str, &'static str, &'static Value)> {
    list(&MENUS["apps"][app.name()]).map(|menu| (text(&menu["id"]), text(&menu["label"]), menu))
}

/// Every entry of `app`'s menus: its action's id and whether it can be ticked.
pub fn entries(app: App) -> Vec<(&'static str, bool)> {
    of(app)
        .flat_map(|(_, _, menu)| list(&menu["sections"]))
        .flat_map(list)
        .flat_map(|placed| match placed["items"].as_array() {
            Some(items) => items.iter().collect::<Vec<_>>(),
            None => vec![placed],
        })
        .map(|entry| (text(&entry["id"]), entry["checkable"] == true))
        .collect()
}

/// The menu `definition` as GTK draws it, without what `states` leaves out.
pub fn model(definition: &'static Value, states: &States) -> gio::Menu {
    let menu = gio::Menu::new();
    for section in list(&definition["sections"]) {
        let part = gio::Menu::new();
        for placed in list(section) {
            if placed["items"].is_array() {
                let inner = gio::Menu::new();
                list(&placed["items"]).for_each(|entry| add(&inner, entry, states));
                if inner.n_items() > 0 {
                    part.append_submenu(Some(text(&placed["label"])), &inner);
                }
            } else {
                add(&part, placed, states);
            }
        }
        menu.append_section(None, &part);
    }
    menu
}

fn add(menu: &gio::Menu, entry: &'static Value, states: &States) {
    let id = text(&entry["id"]);
    let state = states.get(id).unwrap_or(&Value::Null);
    if state["visible"] == false {
        return;
    }
    let label = state["label"].as_str().unwrap_or_else(|| text(&entry["label"]));
    let item = gio::MenuItem::new(Some(label), Some(&format!("win.{id}")));
    if let Some(keys) = accelerator(&MENUS["keys"][id]["chord"]) {
        // Drawn beside the label, not bound: the page listens for its keys itself.
        item.set_attribute_value("accel", Some(&keys.to_variant()));
    }
    menu.append_item(&item);
}

/// `chord` in GTK's words, or none when GTK has no name for its key.
fn accelerator(chord: &'static Value) -> Option<String> {
    let key = chord["key"].as_str()?;
    let key = match key {
        "ArrowLeft" => "Left".to_owned(),
        "ArrowRight" => "Right".to_owned(),
        "ArrowUp" => "Up".to_owned(),
        "ArrowDown" => "Down".to_owned(),
        "Enter" => "Return".to_owned(),
        "PageUp" => "Page_Up".to_owned(),
        "PageDown" => "Page_Down".to_owned(),
        " " => "space".to_owned(),
        one if one.chars().count() == 1 => keysym(one).to_owned(),
        name => name.to_owned(),
    };
    let modifiers: String = [("ctrl", "<Control>"), ("shift", "<Shift>"), ("alt", "<Alt>")]
        .iter()
        .filter(|(name, _)| chord[*name] == true)
        .map(|(_, gtk)| *gtk)
        .collect();
    Some(modifiers + &key)
}

/// GTK names signs by words: `question` for `?`.
fn keysym(sign: &str) -> &str {
    match sign {
        "?" => "question",
        "_" => "underscore",
        "+" => "plus",
        "-" => "minus",
        "=" => "equal",
        "." => "period",
        "," => "comma",
        ";" => "semicolon",
        ":" => "colon",
        "/" => "slash",
        "*" => "asterisk",
        "#" => "numbersign",
        "'" => "apostrophe",
        "<" => "less",
        ">" => "greater",
        "[" => "bracketleft",
        "]" => "bracketright",
        "\\" => "backslash",
        "!" => "exclam",
        "&" => "ampersand",
        "(" => "parenleft",
        ")" => "parenright",
        "$" => "dollar",
        "%" => "percent",
        "@" => "at",
        "^" => "asciicircum",
        "~" => "asciitilde",
        "|" => "bar",
        letter => letter,
    }
}

fn list(value: &'static Value) -> impl Iterator<Item = &'static Value> {
    value.as_array().map(Vec::as_slice).unwrap_or_default().iter()
}

fn text(value: &'static Value) -> &'static str {
    value.as_str().unwrap_or_default()
}
