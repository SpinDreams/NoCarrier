//! What the window may ask for, by name. The window shows text strangers wrote, so this list is all it can do: nothing
//! here takes the name of a file or an address.

use crate::store::{Held, Keeping, LetterRow, Search, Store, Whose};
use crate::{wrong, Delivery, Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// What the window may keep as a setting. How the window looks it keeps itself.
const SETTINGS: &[&str] = &["signature", "taglines", "call"];

#[derive(Deserialize)]
struct One {
    id: i64,
}

#[derive(Deserialize)]
struct Answer {
    id: i64,
    private: bool,
}

#[derive(Deserialize)]
struct Mark {
    ids: Vec<i64>,
    read: bool,
}

#[derive(Deserialize)]
struct Star {
    ids: Vec<i64>,
    on: bool,
}

#[derive(Deserialize)]
struct Keep {
    letter: LetterRow,
    now: String,
}

#[derive(Deserialize)]
struct Many {
    ids: Vec<i64>,
}

#[derive(Deserialize)]
struct Text {
    area: i64,
    text: String,
}

#[derive(Deserialize)]
struct Settle {
    held: i64,
    whose: Option<Whose>,
}

#[derive(Deserialize)]
struct Set {
    key: String,
    value: String,
}

fn given<T: for<'a> Deserialize<'a>>(args: Value) -> Result<T> {
    serde_json::from_value(args).map_err(|e| Error(format!("The window asked for something odd: {e}")))
}

fn back(value: impl Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| Error(e.to_string()))
}

/// Takes a QWK packet from a file of this name, and says for the window what became of it: `taken`, `wrong` for why not, or
/// `unsure`. Then it is held here until the window has asked the member whose it is, and answers with "settle" or "refuse".
pub fn came(store: &mut Store, file: &str, packet: Delivery) -> Value {
    settle(store, Held { id: 0, way: "qwk", file: file.into(), packet }, None)
}

fn settle(store: &mut Store, held: Held, whose: Option<Whose>) -> Value {
    let alike = if whose.is_some() { Ok(vec![]) } else { store.alike(held.way, &held.packet.board) };
    match alike.and_then(|alike| if alike.is_empty() { store.take(held.way, &held.packet, whose).map(Ok) } else { Ok(Err(alike)) }) {
        Ok(Ok(taken)) => json!({ "file": held.file, "taken": taken }),
        Ok(Err(alike)) => {
            let id = store.1.iter().map(|h| h.id).max().unwrap_or(0).max(held.id) + 1;
            let said = json!({ "file": held.file, "unsure": { "held": id, "board": held.packet.board, "alike": alike } });
            store.1.push(Held { id, ..held });
            said
        }
        Err(why) => json!({ "file": held.file, "wrong": why.0 }),
    }
}

/// A packet that waited, which waits no longer.
fn let_go(store: &mut Store, id: i64) -> Option<Held> {
    let at = store.1.iter().position(|h| h.id == id)?;
    Some(store.1.remove(at))
}

pub fn call(store: &mut Store, name: &str, args: Value) -> Result<Value> {
    match name {
        "start" => {
            let mut settings = serde_json::Map::new();
            for key in SETTINGS {
                if let Some(value) = store.setting(key)? {
                    settings.insert((*key).into(), value.into());
                }
            }
            Ok(json!({ "version": env!("CARGO_PKG_VERSION"), "settings": settings, "keeping": store.keeping()? }))
        }
        "boards" => back(store.boards()?),
        "messages" => back(store.messages(given::<One>(args)?.id)?),
        "message" => back(store.message(given::<One>(args)?.id)?),
        "page" => back(store.page(given::<One>(args)?.id)?),
        "settle" => {
            let Settle { held, whose } = given(args)?;
            match let_go(store, held) {
                Some(held) => Ok(settle(store, held, whose)),
                None => wrong("That packet is not waiting now. Open it again"),
            }
        }
        "refuse" => {
            let_go(store, given::<One>(args)?.id);
            Ok(Value::Null)
        }
        "counts" => back(store.counts()?),
        "knows" => {
            #[derive(Deserialize)]
            struct Who {
                board: i64,
                name: String,
            }
            let who: Who = given(args)?;
            back(store.knows(who.board, &who.name)?)
        }
        "names" => back(store.names(given::<One>(args)?.id)?),
        "star" => {
            let Star { ids, on } = given(args)?;
            back(store.star(&ids, on)?)
        }
        "mark" => {
            let Mark { ids, read } = given(args)?;
            back(store.mark(&ids, read)?)
        }
        "delete" => back(store.delete(&given::<Many>(args)?.ids)?),
        "delete_pages" => back(store.delete_pages(&given::<Many>(args)?.ids)?),
        "mark_area" => back(store.mark_area(given::<One>(args)?.id)?),
        "search" => back(store.search(&given::<Search>(args)?)?),
        "forget" => back(store.forget(given::<One>(args)?.id)?),
        "answer" => {
            let Answer { id, private } = given(args)?;
            back(store.answer(id, private)?)
        }
        "forward" => back(store.forward(given::<One>(args)?.id)?),
        "keep" => {
            let Keep { letter, now } = given(args)?;
            back(store.keep(&letter, &now)?)
        }
        "letters" => back(store.letters()?),
        "drop_letters" => back(store.drop_letters(&given::<Many>(args)?.ids)?),
        "sent" => back(store.sent(&given::<Many>(args)?.ids)?),
        "unsent" => back(store.unsent(&given::<Many>(args)?.ids)?),
        "changes" => {
            let Text { area, text } = given(args)?;
            back(store.changes(area, &text)?)
        }
        "over" => back(store.over(&given::<Keeping>(args)?)?),
        "keep_to" => back(store.keep_to(&given::<Keeping>(args)?)?),
        "set" => {
            let Set { key, value } = given(args)?;
            if !SETTINGS.contains(&key.as_str()) {
                return Err(Error(format!("There is no setting called {key}")));
            }
            back(store.set(&key, &value)?)
        }
        _ => Err(Error(format!("NoCarrier cannot do \"{name}\""))),
    }
}
