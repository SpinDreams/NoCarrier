// The line to a board over the web, and where its key is kept. What is said over it is in core/src/line.rs. The key goes only to the
// address it came from, is never written to a file or a log, and the window never sees it.

use nocarrier_core::line::{Ask, Body, Keys, Line, Reply};
use nocarrier_core::{unzip::MOST_FILE, Error, Result};
use reqwest::{header, redirect, Client};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::async_runtime;

/// How long a board has for the next piece of an answer. It makes a packet before it sends the first of it, from a slow disk perhaps.
const PATIENCE: Duration = Duration::from_secs(120);
pub const HUNG_UP: &str = "You hung up";

/// The line. One question at a time goes over it, and `hang_up` ends that one and those after it, until `ready`.
#[derive(Default)]
pub struct Web(Mutex<Going>);

#[derive(Default)]
struct Going {
    stop: Option<Box<dyn Fn() + Send>>,
    hung_up: bool,
}

impl Web {
    pub fn ready(&self) {
        *self.going() = Going::default();
    }

    pub fn hang_up(&self) {
        let mut going = self.going();
        going.hung_up = true;
        if let Some(stop) = going.stop.take() {
            stop();
        }
    }

    fn going(&self) -> std::sync::MutexGuard<'_, Going> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Line for Web {
    /// Not to be called from an async command itself: it waits.
    fn ask(&self, ask: Ask) -> Result<Reply> {
        let client = client()?;
        let address = format!("{}{}", ask.address, ask.what);
        let mut asked = match ask.body {
            None => client.get(address),
            Some(Body::Words(words)) => client.post(address).header(header::CONTENT_TYPE, "application/json").body(words.to_string()),
            Some(Body::File(data)) => client.post(address).header(header::CONTENT_TYPE, "application/octet-stream").body(data),
        };
        if let Some(key) = ask.key {
            asked = asked.bearer_auth(key);
        }
        let work = {
            let mut going = self.going();
            if going.hung_up {
                return Err(Error(HUNG_UP.into()));
            }
            let work = async_runtime::spawn(whole(asked));
            let stop = work.inner().abort_handle();
            going.stop = Some(Box::new(move || stop.abort()));
            work
        };
        let reply = async_runtime::block_on(work);
        let mut going = self.going();
        going.stop = None;
        if going.hung_up { Err(Error(HUNG_UP.into())) } else { reply.unwrap_or_else(|_| Err(Error("The line to the board broke".into()))) }
    }
}

async fn whole(asked: reqwest::RequestBuilder) -> Result<Reply> {
    let mut answer = asked.send().await.map_err(words)?;
    let mut reply = Reply { status: answer.status().as_u16(), ..Default::default() };
    for (name, value) in answer.headers().iter().filter(|(name, _)| name.as_str().starts_with("x-")) {
        reply.headers.insert(name.as_str().into(), value.to_str().unwrap_or_default().into());
    }
    while let Some(part) = answer.chunk().await.map_err(words)? {
        reply.body.extend_from_slice(&part);
        if reply.body.len() as u64 > MOST_FILE {
            return Err(Error("The board sent more than a packet can be".into()));
        }
    }
    Ok(reply)
}

/// One for all questions, so they share a connection. It follows no redirect: the key would go along.
fn client() -> Result<&'static Client> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    // ring has no post-quantum key exchange, hence "deprecated". The other, aws-lc-rs, needs a C compiler and NASM to build.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();        // it fails only when there is one already
    let agent = concat!("NoCarrier/", env!("CARGO_PKG_VERSION"));
    let made = Client::builder().user_agent(agent).redirect(redirect::Policy::none()).connect_timeout(Duration::from_secs(15)).read_timeout(PATIENCE).build().map_err(words)?;
    Ok(CLIENT.get_or_init(|| made))
}

/// What went wrong on the way, without the address in it.
fn words(e: reqwest::Error) -> Error {
    let (connect, late) = (e.is_connect(), e.is_timeout());
    let e = e.without_url();
    let mut why: &dyn std::error::Error = &e;
    while let Some(deeper) = why.source() {
        why = deeper;
    }
    Error(match (late, connect) {
        (true, _) => "The board did not answer in time".into(),
        (_, true) => format!("The board could not be reached: {why}"),
        _ => format!("The line to the board broke: {why}"),
    })
}

/// What the board's list of connected programs calls this computer.
pub fn computer() -> String {
    let named = std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok());
    named.map(|n| n.trim().chars().take(40).collect::<String>()).filter(|n| !n.is_empty()).unwrap_or_else(|| "a computer".into())
}

/// The computer's own store of passwords: Windows Credential Manager, or a Linux desktop's keyring. Without one, keys are remembered until
/// NoCarrier closes.
#[derive(Default)]
pub struct Safe(Mutex<HashMap<String, String>>);

/// Where a key is in it. For this computer only: Windows would otherwise take it along to the member's others in a company network.
fn entry(account: &str) -> keyring::Result<keyring_core::Entry> {
    if keyring::Entry::store_status().is_err() {                 // the first time, this looks for the store
        return Err(keyring::Error::NoDefaultStore);
    }
    let how = if cfg!(windows) { HashMap::from([("persistence", "Local")]) } else { HashMap::new() };
    keyring_core::Entry::new_with_modifiers("NoCarrier", account, &how)
}

impl Safe {
    fn here(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Keys for Safe {
    fn keep(&self, account: &str, key: &str) -> bool {
        self.here().insert(account.into(), key.into());
        entry(account).and_then(|entry| entry.set_password(key)).is_ok()
    }

    fn get(&self, account: &str) -> Option<String> {
        let here = self.here().get(account).cloned();
        here.or_else(|| entry(account).ok()?.get_password().ok())
    }

    fn forget(&self, account: &str) {
        self.here().remove(account);
        let _ = entry(account).and_then(|entry| entry.delete_credential());
    }
}

#[cfg(test)]
#[path = "../../core/examples/made_up/mod.rs"]
pub mod made_up;

#[cfg(test)]
mod tests {
    use super::made_up::{MadeUp, Post, CODE};
    use super::*;
    use crate::ftp::Wires;
    use nocarrier_core::{line, store::{LetterRow, Store}};
    use std::cell::RefCell;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{mpsc, Arc};
    use std::time::Instant;

    struct Mail(RefCell<Store>);

    impl line::Shared for Mail {
        fn with<T>(&self, work: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
            work(&mut self.0.borrow_mut())
        }
    }

    /// Keys that are gone with the test: none goes in the computer's own store.
    #[derive(Default)]
    struct Pocket(RefCell<HashMap<String, String>>);

    impl Keys for Pocket {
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

    /// What was asked: its first line, its key and its body.
    type Heard = (String, Option<String>, Vec<u8>);

    fn hear(line: &std::net::TcpStream) -> Heard {
        let mut reader = BufReader::new(line);
        let (mut first, mut key, mut length) = (String::new(), None, 0);
        reader.read_line(&mut first).unwrap();
        loop {
            let mut row = String::new();
            reader.read_line(&mut row).unwrap();
            match row.trim().split_once(": ") {
                Some((name, value)) if name.eq_ignore_ascii_case("content-length") => length = value.parse().unwrap(),
                Some((name, value)) if name.eq_ignore_ascii_case("authorization") => key = value.strip_prefix("Bearer ").map(Into::into),
                Some(_) => {}
                None => break,
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        (first, key, body)
    }

    /// The made-up board behind a web server on this computer. Gives the address of its /mailer.
    fn on_the_web(board: MadeUp) -> (String, Arc<MadeUp>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/mailer", listener.local_addr().unwrap());
        let (board, ours) = { let board = Arc::new(board); (board.clone(), board) };
        std::thread::spawn(move || {
            for line in listener.incoming() {
                let mut line = line.unwrap();
                let (first, key, body) = hear(&line);
                let path = first.split(' ').nth(1).unwrap();
                let what = ["/connect", "/get", "/have", "/send", "/leave"].into_iter().find(|what| path == format!("/mailer{what}")).unwrap_or("");
                let body = if first.starts_with("GET") { None } else { Some(if what == "/send" { Body::File(body) } else { Body::Words(serde_json::from_slice(&body).unwrap()) }) };
                let reply = board.ask(Ask { address: "", what, key: key.as_deref(), body }).unwrap();
                let mut head = format!("HTTP/1.1 {} Made up\r\nContent-Length: {}\r\nConnection: close\r\n", reply.status, reply.body.len());
                for (name, value) in &reply.headers {
                    head += &format!("{name}: {value}\r\n");
                }
                line.write_all(head.as_bytes()).unwrap();
                line.write_all(b"\r\n").unwrap();
                line.write_all(&reply.body).unwrap();
            }
        });
        (address, ours)
    }

    #[test]
    fn a_whole_call_over_the_web() {
        let post = |number, subject| Post { number, area: 1, from: "Rosa Quay", to: "All", subject, body: "日本 🙂", read: false };
        let (address, board) = on_the_web(MadeUp::new([vec![post(41, "One"), post(42, "日本の水門")], vec![post(43, "Three")]]));
        let (web, mail, keys) = (Web::default(), Mail(RefCell::new(Store::in_memory().unwrap())), Pocket::default());
        let (given, who, _) = line::ask_who(&web, &mail, &format!("{address}#{CODE}")).unwrap();
        assert!(given.plain);
        let (id, kept) = line::join(&web, &mail, &keys, (&given, &who), "a computer", None).unwrap();
        assert!(kept);
        let ring = || line::ring(&web, &Wires::default(), &mail, &keys, id, "2026-12-30 17:00", &|_| ()).unwrap();
        let first = ring();
        assert_eq!((first.new, first.left, first.wrong), (3, 0, String::new()));
        let area = mail.0.borrow().boards().unwrap()[0].areas.iter().find(|a| a.name == "日本 garden").unwrap().id;
        let letter = LetterRow { id: 0, kind: "new".into(), area, answers: None, to: "All".into(), subject: "Ours, 門".into(), body: "ひらがな".into(), private: false, state: "outbox".into(),
            changed: "".into(), saved: "".into(), tried: "".into(), why: "".into() };
        mail.0.borrow_mut().keep(&letter, "2026-12-30 17:05").unwrap();
        assert_eq!((ring().sent, board.0.lock().unwrap().got[0].subject.clone()), (1, "Ours, 門".to_string()));
        assert_eq!(line::part(&web, &mail, &keys, id), Ok(true));
        assert!(board.0.lock().unwrap().gone);
    }

    /// Puts a made-up key in this computer's own store of passwords, and takes it out: cargo test -p nocarrier -- --ignored
    #[test]
    #[ignore = "it needs a store of passwords"]
    fn the_computers_own_store() {
        let account = "a test at https://canal.example/mailer";
        let kept = Safe::default().keep(account, "a-made-up-key");
        let found = Safe::default().get(account);                         // as after NoCarrier was closed
        let stays_here = !cfg!(windows) || entry(account).and_then(|e| e.get_attributes()).is_ok_and(|all| all["persistence"] == "Local");
        Safe::default().forget(account);
        assert_eq!((kept, found.as_deref(), stays_here), (true, Some("a-made-up-key"), true));
        assert_eq!(Safe::default().get(account), None);
    }

    /// The web, but the board's answer to one question of this kind is lost on the way.
    struct Breaks<'a>(&'a Web, RefCell<&'static str>);

    impl Line for Breaks<'_> {
        fn ask(&self, ask: Ask) -> Result<Reply> {
            let what = ask.what;
            let reply = self.0.ask(ask);
            if self.1.replace_with(|now| if *now == what { "" } else { *now }) == what && !what.is_empty() { Err(Error("The line to the board broke".into())) } else { reply }
        }
    }

    /// On a throwaway Reframe board with two made-up members, never a real one: LINE_A and LINE_B are the lines from their pages. The first one
    /// has read "Read there" on the web, and wrote "Mine" in an area and "My letter" to the other, all new there.
    #[test]
    #[ignore = "it needs a Reframe board"]
    fn a_reframe_board() {
        let (Ok(a), Ok(b)) = (std::env::var("LINE_A"), std::env::var("LINE_B")) else { return println!("no LINE_A and LINE_B: not tried") };
        let (web, now) = (Web::default(), "2026-12-30 17:00");
        let join = |text: &str| {
            let (mail, keys) = (Mail(RefCell::new(Store::in_memory().unwrap())), Pocket::default());
            let (given, who, _) = line::ask_who(&web, &mail, text).unwrap();
            let (id, _) = line::join(&web, &mail, &keys, (&given, &who), "a test", None).unwrap();
            println!("{} on {}, {}, SysOp {}, marks read: {}", who.member, who.name, who.location, who.sysop, who.mark);
            (mail, keys, id)
        };
        let (mail, keys, id) = join(&a);
        // a packet as a NoCarrier before 0.3.4 got it: only what is new
        let way = mail.0.borrow().way(id).unwrap().unwrap();
        let key = keys.0.borrow().values().next().unwrap().clone();
        let plainly = |what, words| web.ask(Ask { address: &way.address, what, key: Some(&key), body: Some(Body::Words(words)) }).unwrap();
        let got = plainly("/get", serde_json::json!({}));
        assert!(!got.headers.contains_key("x-everything"));
        let older = nocarrier_core::qwk::open(&got.body).unwrap();
        assert!(!older.messages.is_empty() && older.messages.iter().all(|m| !m.read));
        let before = mail.0.borrow_mut().take("qwk", &older, Some(nocarrier_core::store::Whose::Line(id))).unwrap().new;
        assert_eq!(plainly("/have", serde_json::json!({ "packet": got.headers["x-packet"] })).status, 200);
        let ring = |what| line::ring(&Breaks(&web, RefCell::new(what)), &Wires::default(), &mail, &keys, id, now, &|text| println!("  {text}")).unwrap();
        // the line breaks at each step of getting: what came is kept, and nothing is there twice
        let mut new = before;
        let mut seen = 0;
        for what in ["/get", "/have", ""] {
            let called = ring(what);
            println!("{what:6} {called:?}");
            assert_eq!(called.wrong.is_empty(), what.is_empty());
            new += called.new;
            seen += called.seen;
        }
        let total = |mail: &Mail| mail.0.borrow().boards().unwrap()[0].areas.iter().map(|a| a.total as usize).sum::<usize>();
        assert_eq!((new > before, seen, total(&mail)), (true, 3, new + seen));
        let rows: Vec<_> = { let store = mail.0.borrow(); store.boards().unwrap()[0].areas.iter().flat_map(|a| store.messages(a.id).unwrap()).collect() };
        let mut read: Vec<_> = rows.iter().filter(|m| m.read).map(|m| &m.subject[..]).collect();
        read.sort();
        assert_eq!(read, ["Mine", "My letter", "Read there"]);           // and what came before stays unread, though it is read there now
        assert_eq!((ring("").new, ring("").seen), (0, 0));
        assert!(mail.0.borrow().whole(id).unwrap());
        let write = |private: bool, to: &str, subject: &str, body: &str| {
            let area = mail.0.borrow().boards().unwrap()[0].areas.iter().filter(|a| a.writes && (a.posts == "private") == private).max_by_key(|a| a.total).unwrap().id;
            let letter = LetterRow { id: 0, kind: "new".into(), area, answers: None, to: to.into(), subject: subject.into(), body: body.into(), private, state: "outbox".into(),
                changed: "".into(), saved: "".into(), tried: "".into(), why: "".into() };
            mail.0.borrow_mut().keep(&letter, now).unwrap()
        };
        let tag = std::process::id();
        let (subject, body) = (format!("水門 and a subject that is longer than a header {tag}"), "ひらがな ããã πππ 🙂\n\n> café €5\nEnd");
        write(false, "All", &subject, body);
        write(true, "Bob", &format!("For Bob {tag}"), body);
        write(true, "Nobody Here", &format!("Lost {tag}"), body);
        assert!(!ring("/send").wrong.is_empty());                      // the board has them, and we do not know it
        let called = ring("");
        println!("again  {called:?}");
        assert_eq!((called.sent, called.refused, called.wrong), (2, 1, String::new()));
        let back = mail.0.borrow().letters().unwrap().into_iter().find(|l| l.state == "draft").unwrap();
        println!("refused: {}", back.why);
        // the other member has the letter once, whole. The public one is only in his packet if he follows that area
        let (his, his_keys, his_id) = join(&b);
        let got = line::ring(&web, &Wires::default(), &his, &his_keys, his_id, now, &|_| ()).unwrap();
        println!("Bob    {got:?}");
        let store = his.0.borrow();
        let all: Vec<_> = store.boards().unwrap()[0].areas.iter().flat_map(|a| store.messages(a.id).unwrap()).filter(|m| m.subject == format!("For Bob {tag}")).collect();
        assert_eq!(all.len(), 1);
        let text = serde_json::to_string(&store.message(all[0].id).unwrap()).unwrap();
        assert!(["ひらがな ããã πππ 🙂", "café €5"].iter().all(|part| text.contains(part)), "{text}");
        drop(store);
        assert_eq!(line::part(&web, &his, &his_keys, his_id), Ok(true));
        let key = keys.0.borrow().clone();
        assert_eq!(line::part(&web, &mail, &keys, id), Ok(true));
        let way = key.values().next().unwrap();                          // a key that was given back opens nothing
        assert_eq!(web.ask(Ask { address: a.split('#').next().unwrap(), what: "/get", key: Some(way), body: Some(Body::Words(serde_json::json!({}))) }).unwrap().status, 401);
    }

    /// Our own site answers but has no /mailer, and one that is there to be tried has a certificate that ran out.
    #[test]
    #[ignore = "it goes on the internet"]
    fn https() {
        let hello = |address| Web::default().ask(Ask { address, what: "", key: None, body: None });
        assert_eq!(hello("https://reframe.foo/mailer").unwrap().status, 404);
        let why = hello("https://expired.badssl.com/mailer").unwrap_err().0;
        assert!(why.contains("could not be reached") && why.to_lowercase().contains("certificate"), "{why}");
    }

    /// A web server for one question: gives what it heard, and does `answer` with the line.
    fn server(answer: impl FnOnce(&mut std::net::TcpStream) + Send + 'static) -> (String, mpsc::Receiver<Heard>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/mailer", listener.local_addr().unwrap());
        let (say, heard) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut line, _) = listener.accept().unwrap();
            say.send(hear(&line)).unwrap();
            answer(&mut line);
        });
        (address, heard)
    }

    fn get(web: &Web, address: &str) -> Result<Reply> {
        web.ask(Ask { address, what: "/get", key: Some("the-key"), body: Some(Body::Words(serde_json::json!({ "a": 1 }))) })
    }

    #[test]
    fn a_question_and_its_answer() {
        let (address, heard) = server(|line| line.write_all(b"HTTP/1.1 200 OK\r\nX-Packet: p1\r\nX-Left: 3\r\nContent-Length: 4\r\n\r\nPK\x03\x04").unwrap());
        let reply = get(&Web::default(), &address).unwrap();
        assert_eq!((reply.status, &reply.body[..], &reply.headers["x-packet"][..], &reply.headers["x-left"][..]), (200, &b"PK\x03\x04"[..], "p1", "3"));
        let (first, key, body) = heard.recv().unwrap();
        assert_eq!((first.trim(), key.as_deref(), &body[..]), ("POST /mailer/get HTTP/1.1", Some("the-key"), &b"{\"a\":1}"[..]));
    }

    #[test]
    fn a_key_does_not_follow_to_another_address() {
        let (other, visited) = server(|_| ());
        let (address, _heard) = server(move |line| line.write_all(format!("HTTP/1.1 307 Moved\r\nLocation: {other}\r\nContent-Length: 0\r\n\r\n").as_bytes()).unwrap());
        assert_eq!(get(&Web::default(), &address).unwrap().status, 307);
        assert!(visited.recv_timeout(Duration::from_millis(300)).is_err());
    }

    #[test]
    fn half_an_answer_is_none() {
        let (address, _heard) = server(|line| line.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4000\r\n\r\nPK").unwrap());
        assert!(get(&Web::default(), &address).unwrap_err().0.contains("line to the board broke"));
        let nobody = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let why = get(&Web::default(), &format!("http://{nobody}/mailer")).unwrap_err().0;
        assert!(why.contains("could not be reached") && !why.contains("mailer"), "{why}");
    }

    #[test]
    fn hanging_up_is_at_once() {
        let (address, heard) = server(|_| std::thread::sleep(Duration::from_secs(20)));
        let web = Arc::new(Web::default());
        let (other, start) = (web.clone(), Instant::now());
        std::thread::spawn(move || {
            heard.recv().unwrap();
            other.hang_up();
        });
        assert_eq!(get(&web, &address).unwrap_err().0, HUNG_UP);
        assert_eq!(get(&web, &address).unwrap_err().0, HUNG_UP);          // nor does the next one go
        assert!(start.elapsed() < Duration::from_secs(10));
        web.ready();
        let (address, _heard) = server(|line| line.write_all(b"HTTP/1.1 204 None\r\n\r\n").unwrap());
        assert_eq!(get(&web, &address).unwrap().status, 204);
    }
}
