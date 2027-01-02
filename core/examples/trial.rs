//! The window without Tauri, to try and photograph it in a browser with no screen: serves ui/ on this computer only, and
//! answers what the page asks with the real core and a store that is gone afterwards.
//!
//!     cargo run --example trial -- PORT FOLDER [--open PACKET]... [--script FILE]
//!
//! The boards it can call are those in made_up/: https://canal.example/mailer#ABCD2345, and by FTP any address, which leads to the same one.
//!
//! FOLDER is where replies are saved. The packets are what "Open packet" gives, one each time. The script runs in the page.

mod made_up;

use made_up::{ftp as other, packet, Fault, MadeUp, Post};
use nocarrier_core::ftp::{door, Net, Unsafe, Visit};
use nocarrier_core::line::{self, Given, Keys, Shared, Who};
use nocarrier_core::{calls, qwk, store::Store};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};

/// What Tauri would give the page.
const STAND_IN: &str = r#"
window.heard = {};
window.__TAURI__ = {
  core: { invoke: async (command, args) => {
    const r = await fetch('/do', { method: 'POST', body: JSON.stringify({ command, args }) }), v = await r.json();
    if (r.ok) return v;
    throw v;
  } },
  event: { listen: async (name, act) => { window.heard[name] = act; return () => {}; } },
};
const wrong = what => window.__TAURI__.core.invoke('said', { text: 'WRONG: ' + what });
addEventListener('error', e => wrong(e.error?.stack || `${e.message || 'could not load'} ${e.target?.src || e.filename || ''}`), true);
addEventListener('unhandledrejection', e => typeof e.reason === 'string' || wrong(e.reason?.stack || e.reason));      // words are for the member
document.addEventListener('securitypolicyviolation', e => wrong(`the content rules stopped ${e.violatedDirective} ${e.blockedURI} ${e.sourceFile}:${e.lineNumber}`));
"#;

/// The store and the keys, as main.rs has them.
struct Mail(RefCell<Store>);

impl Shared for Mail {
    fn with<T>(&self, work: impl FnOnce(&mut Store) -> nocarrier_core::Result<T>) -> nocarrier_core::Result<T> {
        work(&mut self.0.borrow_mut())
    }
}

#[derive(Default)]
struct Safe(RefCell<HashMap<String, String>>);

impl Keys for Safe {
    fn keep(&self, account: &str, key: &str) -> bool {
        self.0.borrow_mut().insert(account.into(), key.into());
        true
    }
    fn get(&self, account: &str) -> Option<String> {
        self.0.borrow().get(account).cloned()
    }
    fn forget(&self, account: &str) {
        self.0.borrow_mut().remove(account);
    }
}

/// What is on the made-up board, in two packets: three new ones, and one of the member's own.
fn canal() -> MadeUp {
    let post = |number, area, from, to, subject, body| Post { number, area, from, to, subject, body, read: false };
    let board = MadeUp::new([
        vec![
            post(41, 1, "Rosa Quay", "All", "Low water by lock 9", "It is low again.\n\nMind the sill."),
            Post { read: true, ..post(40, 1, "ANN EXAMPLE", "All", "Is the lock open?", "I am at the bend.") },
            post(42, 2, "ひらがな", "ANN EXAMPLE", "日本の水門", "日本 has locks as well 🙂\nひらがな"),
        ],
        vec![post(43, 0, "Maud Lock", "ANN EXAMPLE", "Your key", "It is under the mat.")],
    ]);
    board.0.lock().unwrap().whole = true;
    board
}

/// Every address leads to the made-up board by FTP, so the window can show one that looks like a board's.
struct Anywhere(other::Wires, u16);

impl Net for Anywhere {
    type Wire = std::net::TcpStream;
    fn dial(&self, _: &str, port: u16) -> nocarrier_core::Result<Self::Wire> {
        self.0.dial("127.0.0.1", if port == 21 || port == 990 { self.1 } else { port })
    }
    fn listen(&self, beside: &Self::Wire) -> nocarrier_core::Result<(TcpListener, std::net::IpAddr)> {
        self.0.listen(beside)
    }
    fn called_back(&self, ear: TcpListener, board: std::net::IpAddr, seconds: u64) -> nocarrier_core::Result<Self::Wire> {
        self.0.called_back(ear, board, seconds)
    }
    fn protect(&self, wire: Self::Wire, host: &str, cert: &[u8]) -> Result<Self::Wire, Unsafe> {
        self.0.protect(wire, host, cert)
    }
    fn patience(&self, wire: &Self::Wire, seconds: u64) {
        self.0.patience(wire, seconds);
    }
    fn end(&self, wire: &mut Self::Wire) -> std::io::Result<()> {
        self.0.end(wire)
    }
}

struct Trial {
    mail: Mail,
    board: MadeUp,
    ftp: other::Board,
    wires: Anywhere,
    visit: Visit,
    keys: Safe,
    asked: Option<(Given, Who)>,
    folder: PathBuf,
    packets: VecDeque<PathBuf>,
}

impl Trial {
    fn answer(&mut self, command: &str, args: &Value) -> Result<Value, String> {
        match command {
            "call" => calls::call(&mut self.mail.0.borrow_mut(), args["name"].as_str().unwrap_or_default(), args["args"].clone()).map_err(|e| e.0),
            "first_packets" => Ok(json!([])),
            "open_packets" => {
                let Some(file) = self.packets.pop_front() else { return Ok(json!([])) };
                let name = file.file_name().unwrap().to_string_lossy().into_owned();
                self.mail.0.borrow_mut().opening().map_err(|e| e.0)?;
                Ok(json!([match qwk::open(&std::fs::read(&file).unwrap()) {
                    Ok(packet) => calls::came(&mut self.mail.0.borrow_mut(), &name, packet),
                    Err(why) => json!({ "file": name, "wrong": why.0 }),
                }]))
            }
            "save_replies" => {
                let (board, now) = (args["board"].as_i64().unwrap(), args["now"].as_str().unwrap());
                let mut store = self.mail.0.borrow_mut();
                let packed = store.pack(board).map_err(|e| e.0)?;
                let file = self.folder.join(&packed.name);
                std::fs::write(&file, &packed.data).unwrap();
                store.saved(board, &packed.letters, &file.to_string_lossy(), now).map_err(|e| e.0)?;
                Ok(json!({ "file": packed.name, "folder": self.folder, "letters": packed.letters }))
            }
            "save_text" => {
                let (name, text) = self.mail.0.borrow().as_text(args["id"].as_i64().unwrap()).map_err(|e| e.0)?;
                std::fs::write(self.folder.join(&name), text).unwrap();
                Ok(json!(name))
            }
            "show_replies" => {
                let file = self.mail.0.borrow().replies_file(args["board"].as_i64().unwrap()).map_err(|e| e.0)?;
                println!("shown: {}", Path::new(&file).file_name().unwrap().to_string_lossy());
                Ok(Value::Null)
            }
            "open_address" | "size" | "hang_up" => Ok(Value::Null),
            "ask_who" => {
                let (given, who, alike) = line::ask_who(&self.board, &self.mail, args["text"].as_str().unwrap()).map_err(|e| e.0)?;
                let said = json!({ "host": given.host, "plain": given.plain, "who": who, "board": who.board(), "alike": alike, "computer": "TRIAL" });
                self.asked = Some((given, who));
                Ok(said)
            }
            "connect" => {
                let (given, who) = self.asked.take().ok_or("Paste the line from the board again")?;
                let whose = serde_json::from_value(args["whose"].clone()).unwrap();
                let (board, kept) = line::join(&self.board, &self.mail, &self.keys, (&given, &who), "TRIAL", whose).map_err(|e| e.0)?;
                Ok(json!({ "board": board, "kept": kept }))
            }
            "ask_ftp" => {
                let typed = serde_json::from_value(args["typed"].clone()).unwrap();
                door(&typed).and_then(|door| self.visit.knock(&self.wires, &self.mail, door, args["yes"].as_str().unwrap())).map_err(|e| e.0)
            }
            "name_ftp" => self.visit.called(&self.mail, args["code"].as_str().unwrap()).map_err(|e| e.0),
            "connect_ftp" => {
                let whose = serde_json::from_value(args["whose"].clone()).unwrap();
                self.visit.join(&self.board, &self.mail, &self.keys, whose).map(|(board, kept)| json!({ "board": board, "kept": kept })).map_err(|e| e.0)
            }
            "call_board" => {
                let (board, now) = (args["board"].as_i64().unwrap(), args["now"].as_str().unwrap());
                line::ring(&self.board, &self.wires, &self.mail, &self.keys, board, now, &|_| ()).map(|called| json!(called)).map_err(|e| e.0)
            }
            "disconnect" => line::part(&self.board, &self.mail, &self.keys, args["board"].as_i64().unwrap()).map(|told| json!(told)).map_err(|e| e.0),
            // what a script does to the made-up board: the next question of a kind goes wrong, or the member takes the key away
            "board_breaks" => {
                let what = ["", "/send", "/get", "/have"].into_iter().find(|what| *what == args["what"]).unwrap();
                self.board.next(what, Fault::Mute);
                Ok(Value::Null)
            }
            // as it is for who had NoCarrier before there were limits
            "never_asked" => self.mail.0.borrow_mut().set("keeping", "").map(|()| Value::Null).map_err(|e| e.0),
            "board_forgets" => {
                self.board.0.lock().unwrap().gone = true;
                Ok(Value::Null)
            }
            // the board by FTP: what it is like, and what goes wrong next
            "ftp_is" => {
                let mut state = self.ftp.state.lock().unwrap();
                state.hidden = args["hidden"] == true;
                state.implicit = args["implicit"] == true;
                state.guard = (args["plain"] != true).then(other::pretend);
                self.wires.0.vouched = args["own"] != true;
                if args["mute"] == true {
                    state.faults.push(("STOR", other::Fault::Mute));
                }
                Ok(Value::Null)
            }
            "ftp_got" => Ok(json!(self.ftp.got())),
            "ftp_heard" => Ok(json!(["AUTH", "EPSV", "PORT"].map(|what| self.ftp.heard(what)))),
            "board_has" => Ok(json!(self.board.0.lock().unwrap().got.iter().map(|got| &got.subject).collect::<Vec<_>>())),
            "said" => {
                println!("{}", args["text"].as_str().unwrap_or_default());
                Ok(Value::Null)
            }
            _ => Err(format!("no such command: {command}")),
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let port: u16 = args.next().and_then(|p| p.parse().ok()).expect("a port");
    let folder = PathBuf::from(args.next().expect("a folder"));
    let (mut packets, mut script) = (VecDeque::new(), String::new());
    while let Some(what) = args.next() {
        let file = PathBuf::from(args.next().expect("a file"));
        if what == "--open" { packets.push_back(file) } else { script = std::fs::read_to_string(file).unwrap() }
    }
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui");
    let news = [Post { number: 51, area: 1, from: "Rosa Quay", to: "All", subject: "By the other gate", body: "This one came by FTP.", read: false }];
    let ftp = other::Board::new([packet("CANAL", &news)], Some(other::pretend()));
    let wires = Anywhere(other::Wires { shown: b"a certificate".to_vec(), vouched: true }, ftp.port);
    let mut trial = Trial { mail: Mail(RefCell::new(Store::in_memory().unwrap())), board: canal(), ftp, wires, visit: Visit::default(), keys: Safe::default(), asked: None, folder, packets };
    for stream in TcpListener::bind(("127.0.0.1", port)).unwrap().incoming() {
        let Ok(mut stream) = stream else { continue };
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let (mut first, mut length) = (String::new(), 0);
        if reader.read_line(&mut first).unwrap_or(0) == 0 {
            continue;
        }
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 2 {
            if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                length = n.trim().parse().unwrap_or(0);
            }
            line.clear();
        }
        let path = first.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap().to_string();
        let (status, kind, body) = match path.as_str() {
            "/do" => {
                let mut asked = vec![0; length];
                reader.read_exact(&mut asked).unwrap();
                let asked: Value = serde_json::from_slice(&asked).unwrap();
                match trial.answer(asked["command"].as_str().unwrap_or_default(), &asked["args"]) {
                    Ok(value) => ("200 OK", "application/json", value.to_string().into_bytes()),
                    Err(why) => ("500 Wrong", "application/json", json!(why).to_string().into_bytes()),
                }
            }
            "/stand-in.js" => ("200 OK", "text/javascript", STAND_IN.into()),
            "/script.js" => ("200 OK", "text/javascript", script.clone().into_bytes()),
            "/" => {
                let page = std::fs::read_to_string(ui.join("index.html")).unwrap();
                let page = page.replace("<script src=\"theme.js\">", "<script src=\"stand-in.js\"></script>\n  <script src=\"theme.js\">");
                ("200 OK", "text/html; charset=utf-8", page.replace("</body>", "<script type=\"module\" src=\"script.js\"></script></body>").into_bytes())
            }
            file if !file.contains("..") => match std::fs::read(ui.join(&file[1..])) {
                Ok(data) => {
                    let kind = match file.rsplit('.').next() {
                        Some("js") => "text/javascript",
                        Some("css") => "text/css",
                        _ => "application/octet-stream",
                    };
                    ("200 OK", kind, data)
                }
                Err(_) => ("404 Not here", "text/plain", vec![]),
            },
            _ => ("404 Not here", "text/plain", vec![]),
        };
        // the same strict rules as in tauri.conf.json, but for asking this server
        let rules = "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'";
        let head = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nContent-Security-Policy: {rules}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len());
        let _ = stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(&body));
    }
}
