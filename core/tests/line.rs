//! A call to a board: what goes, what comes, and that nothing is lost or sent twice when the line breaks at any place.

#[path = "../examples/made_up/mod.rs"]
mod made_up;

use made_up::{packet, Fault, MadeUp, Post, CODE, KEY};
use nocarrier_core::line::{self, Ask, Body, Called, Keys, Line, Reply, Shared};
use nocarrier_core::store::{LetterRow, Search, Store, Way, Whose};
use nocarrier_core::{qwk, Result};
use std::cell::RefCell;
use std::collections::HashMap;

const NOW: &str = "2026-12-30 17:00";
const LATER: &str = "2026-12-30 18:00";
const ADDRESS: &str = "https://canal.example/mailer";

/// The other kind of line, which none of these goes over.
const WIRES: made_up::ftp::Wires = made_up::ftp::Wires { shown: vec![], vouched: false };

fn way(address: &str) -> Way {
    Way { address: address.into(), account: "ann".into(), ..Default::default() }
}

struct Mail(RefCell<Store>);

impl Shared for Mail {
    fn with<T>(&self, work: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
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

const FIRST: Post = Post { number: 41, area: 1, from: "Rosa Quay", to: "All", subject: "Low water", body: "It is low.", read: false };
const WHOLE: Post = Post { number: 42, area: 2, from: "ひらがな", to: "ANN EXAMPLE", subject: "日本の水門は遠いですが、とても美しいです", body: "ããã πππ 🙂\nひらがな\n\nEnd", read: false };
const MAIL: Post = Post { number: 43, area: 0, from: "Maud Lock", to: "ANN EXAMPLE", subject: "Your key", body: "Under the mat.", read: false };

/// Ann, connected, with nothing got yet.
fn connected(board: &MadeUp) -> Mail {
    let given = line::given(&format!("{ADDRESS}#{CODE}")).unwrap();
    let who = line::look(board, &given).unwrap();
    assert_eq!(line::connect(board, &given, "a computer").unwrap(), KEY);
    let mut store = Store::in_memory().unwrap();
    store.connect(&who.board(), &way(&given.address), None).unwrap();
    Mail(RefCell::new(store))
}

fn call(board: &MadeUp, mail: &Mail) -> Called {
    line::call(board, mail, 1, KEY, NOW, &|_| ()).unwrap()
}

fn area(mail: &Mail, name: &str) -> i64 {
    mail.0.borrow().boards().unwrap()[0].areas.iter().find(|a| a.name == name).unwrap().id
}

fn write(mail: &Mail, area_name: &str, to: &str, subject: &str, body: &str) -> i64 {
    let area = area(mail, area_name);
    let letter = LetterRow {
        id: 0, kind: "new".into(), area, answers: None, to: to.into(), subject: subject.into(), body: body.into(), private: area_name == "Private mail", state: "outbox".into(),
        changed: "".into(), saved: "".into(), tried: "".into(), why: "".into(),
    };
    mail.0.borrow_mut().keep(&letter, NOW).unwrap()
}

/// (subject, state, what the board said, whether it has gone with no answer), in the order they were written.
fn letters(mail: &Mail) -> Vec<(String, String, String, bool)> {
    let mut all = mail.0.borrow().letters().unwrap();
    all.sort_by_key(|l| l.id);
    all.into_iter().map(|l| (l.subject, l.state, l.why, !l.tried.is_empty())).collect()
}

fn state(mail: &Mail) -> Vec<String> {
    letters(mail).into_iter().map(|l| l.1).collect()
}

fn messages(mail: &Mail) -> usize {
    mail.0.borrow().boards().unwrap()[0].areas.iter().map(|a| a.total as usize).sum()
}

fn asked(board: &MadeUp, what: &str) -> usize {
    board.0.lock().unwrap().asked.iter().filter(|a| *a == what).count()
}

#[test]
fn the_line_a_member_pastes() {
    let given = line::given(" https://canal.example/mailer#abcd-2345\n").unwrap();
    assert_eq!((&given.address[..], &given.code[..], &given.host[..], given.plain), (ADDRESS, CODE, "canal.example", false));
    assert_eq!(line::given("https://a.example:8443/bbs/mailer#ABCD2345").unwrap().address, "https://a.example:8443/bbs/mailer");
    assert!(line::given("http://192.168.1.20:8080/mailer#ABCD2345").unwrap().plain && line::given("http://[fd00::1]/mailer#A").unwrap().plain);
    for bad in ["", "ABCD2345", "canal.example/mailer#A", "https://canal.example/mailer", "https://canal.example/mailer#", "https://canal.example/#ABCD2345", "ftp://a/mailer#A",
                "https://me:pw@canal.example/mailer#A", "https://canal.example/mailer?x=1#A"] {
        assert!(line::given(bad).unwrap_err().0.contains("Copy the whole line"), "{bad}");
    }
    for open in ["http://canal.example/mailer#A", "http://8.8.8.8/mailer#A", "http://192.168.1.20.evil.example/mailer#A", "http://bbs.local/mailer#A", "http://[2001:db8::1]/mailer#A"] {
        assert!(line::given(open).unwrap_err().0.contains("no protection"), "{open}");
    }
}

#[test]
fn connecting() {
    let board = MadeUp::new([]);
    let wrong = line::given(&format!("{ADDRESS}#ZZZZ9999")).unwrap();
    assert!(line::look(&board, &wrong).unwrap_err().0.contains("wrong or has run out"));
    let given = line::given(&format!("{ADDRESS}#{CODE}")).unwrap();
    for (status, body, says) in [(200, &b"<html>"[..], "did not answer as"), (404, b"Not here", "no way in"), (301, b"", "sends callers on"), (200, br#"{"mailer": 2, "packet": "CANAL"}"#, "newest NoCarrier"),
                                 (200, br#"{"mailer": 1}"#, "did not answer as"), (502, b"<html>", "error 502")] {
        board.next("", Fault::Says(status, body.into()));
        assert!(line::look(&board, &given).unwrap_err().0.contains(says), "{status}");
    }
    board.next("/connect", Fault::Says(200, br#"{"member": "Ann", "name": "x", "packet": "../../x"}"#.to_vec()));
    assert!(line::look(&board, &given).is_err());
    board.next("/connect", Fault::Says(200, br#"{"key": "two\nlines"}"#.to_vec()));
    assert!(line::connect(&board, &given, "").is_err());

    // a board that was read by hand before stays the same one
    let mut store = Store::in_memory().unwrap();
    store.take("qwk", &qwk::open(&packet("CANAL", &[FIRST])).unwrap(), None).unwrap();
    let who = line::look(&board, &given).unwrap();
    assert_eq!(store.connect(&who.board(), &way(ADDRESS), None).unwrap().0, 1);
    let mut other = who.board();
    other.sysop = "Somebody else".into();
    assert_eq!(store.alike("qwk", &other).unwrap(), [1]);
    assert!(store.connect(&other, &way("https://b.example/mailer"), None).is_err());
    assert_eq!(store.connect(&other, &way("https://b.example/mailer"), Some(Whose::Another)).unwrap().0, 2);
    assert_eq!(store.way(1).unwrap().unwrap().address, ADDRESS);
    store.disconnect(1).unwrap();
    assert_eq!((store.way(1).unwrap(), store.boards().unwrap()[0].areas.len()), (None, 4));
}

#[test]
fn a_key_is_kept_changed_and_dropped() {
    let (board, mail, keys) = (MadeUp::new([vec![FIRST]]), Mail(RefCell::new(Store::in_memory().unwrap())), Safe::default());
    let join = |whose| {
        let (given, who, alike) = line::ask_who(&board, &mail, &format!("{ADDRESS}#{CODE}")).unwrap();
        (line::join(&board, &mail, &keys, (&given, &who), "a computer", whose), alike)
    };
    let ring = |id| line::ring(&board, &WIRES, &mail, &keys, id, NOW, &|_| ()).unwrap();
    assert_eq!(join(None), (Ok((1, true)), vec![]));
    assert_eq!((ring(1).new, keys.get("ANN EXAMPLE at https://canal.example/mailer").as_deref()), (1, Some(KEY)));
    // again: the same board gets the new key, and the old one is given back
    assert_eq!(join(None).0, Ok((1, true)));
    assert_eq!((asked(&board, "/leave"), keys.0.borrow().len(), ring(1).wrong), (1, 1, String::new()));
    assert_ne!(keys.get("ANN EXAMPLE at https://canal.example/mailer").as_deref(), Some(KEY));
    // a key that is not here any more is told as one the board does not know
    let had = keys.0.take();
    assert!(ring(1).unknown);
    keys.0.replace(had);
    // disconnected at both ends, with the mail still here
    assert_eq!((line::part(&board, &mail, &keys, 1), keys.0.borrow().len(), board.0.lock().unwrap().gone, messages(&mail)), (Ok(true), 0, true, 1));
    assert!(line::ring(&board, &WIRES, &mail, &keys, 1, NOW, &|_| ()).is_err());
    // the board cannot be told: it is disconnected here all the same
    join(None).0.unwrap();
    board.next("/leave", Fault::Deaf);
    assert_eq!((line::part(&board, &mail, &keys, 1), keys.0.borrow().len()), (Ok(false), 0));
}

#[test]
fn a_key_nobody_can_use_is_given_back() {
    let (board, keys) = (MadeUp::new([]), Safe::default());
    let mut store = Store::in_memory().unwrap();
    let mut other = qwk::open(&packet("CANAL", &[FIRST])).unwrap();
    other.board.sysop = "Somebody else".into();
    store.take("qwk", &other, None).unwrap();
    let mail = Mail(RefCell::new(store));
    let (given, who, alike) = line::ask_who(&board, &mail, &format!("{ADDRESS}#{CODE}")).unwrap();
    assert_eq!(alike, [1]);
    assert!(line::join(&board, &mail, &keys, (&given, &who), "a computer", None).is_err());      // it was not said whose it is
    assert_eq!((board.0.lock().unwrap().gone, keys.0.borrow().len()), (true, 0));
    assert_eq!(line::join(&board, &mail, &keys, (&given, &who), "a computer", Some(Whose::Same(1))), Ok((1, true)));
}

#[test]
fn every_letter_there_is_comes_and_goes() {
    let board = MadeUp::new([vec![FIRST, WHOLE, MAIL]]);
    let mail = connected(&board);
    assert_eq!(call(&board, &mail), Called { board: 1, name: "The Canal Basin".into(), new: 3, ..Default::default() });
    let garden = area(&mail, "日本 garden");
    let row = mail.0.borrow().messages(garden).unwrap().remove(0);
    assert_eq!((&row.from[..], &row.subject[..], row.to_member), (WHOLE.from, WHOLE.subject, true));
    assert!(mail.0.borrow().as_text(row.id).unwrap().1.replace("\r\n", "\n").contains(WHOLE.body));
    let (subject, body) = ("Ein sehr langer Betreff über 日本 und Schleusen", "To: not a header\nひらがな 日本 ã π 🙂\nFin");
    write(&mail, "日本 garden", "", subject, body);
    assert!(mail.0.borrow().changes(garden, body).unwrap().is_empty());
    assert_eq!(call(&board, &mail).sent, 1);
    let got = board.0.lock().unwrap().got.remove(0);
    assert_eq!((&got.to[..], &got.subject[..], got.area, got.private), ("All", subject, 2, false));
    assert_eq!(got.body.trim_start(), format!("{body}\n{}", qwk::TEAR));
}

#[test]
fn nothing_new_still_brings_the_areas() {
    let board = MadeUp::new([]);
    let mail = connected(&board);
    assert!(mail.0.borrow().boards().unwrap()[0].areas.is_empty());
    assert_eq!((call(&board, &mail).new, mail.0.borrow().boards().unwrap()[0].areas.len()), (0, 4));
    assert_eq!((asked(&board, "/get"), asked(&board, "/have")), (1, 0));
    assert_eq!(mail.0.borrow().boards().unwrap()[0].called, NOW);
}

#[test]
fn all_there_is_and_not_only_what_is_new() {
    let gets = |board: &MadeUp| std::mem::take(&mut board.0.lock().unwrap().gets);
    let mine = Post { from: "ANN EXAMPLE", read: true, ..FIRST };
    // a board that knows nothing of it: it is asked again at each call
    let board = MadeUp::new([vec![WHOLE], vec![MAIL]]);
    let mail = connected(&board);
    assert_eq!((call(&board, &mail).new, gets(&board)), (2, vec![(true, true); 2]));
    assert_eq!((call(&board, &mail).new, gets(&board)), (0, vec![(true, true)]));
    // now it does, but the line breaks before its answer comes
    let more = |packets: Vec<Vec<Post>>| { let mut state = board.0.lock().unwrap(); state.whole = true; state.packets.extend(packets) };
    more(vec![vec![mine.clone(), Post { read: true, ..WHOLE }], vec![Post { number: 44, ..FIRST }]]);
    board.next("/get", Fault::Mute);
    assert!(!call(&board, &mail).wrong.is_empty());
    // from its first answer on it is not to begin again, not even when that one was no good
    board.next("/have", Fault::Deaf);
    let first = call(&board, &mail);
    assert_eq!((first.new, first.seen, first.wrong.is_empty()), (0, 1, false));
    let second = call(&board, &mail);
    assert_eq!((second.new, second.seen, second.wrong), (1, 0, String::new()));
    assert_eq!(gets(&board), [(true, true), (true, true), (true, false), (true, false)]);
    // the member's own is read, and one that was unread here stays so though it is read there now
    let read = |name: &str| mail.0.borrow().messages(area(&mail, name)).unwrap().iter().map(|m| (m.from.clone(), m.read)).collect::<Vec<_>>();
    let mut keepers = read("Lock keepers");
    keepers.sort();
    assert_eq!((keepers, read("日本 garden")), (vec![("ANN EXAMPLE".into(), true), ("Rosa Quay".into(), false)], vec![(WHOLE.from.into(), false)]));
    // nothing new is an answer too, and a new connection begins again
    let empty = MadeUp::new([]);
    empty.0.lock().unwrap().whole = true;
    let mail = connected(&empty);
    call(&empty, &mail);
    call(&empty, &mail);
    let who = line::look(&empty, &line::given(&format!("{ADDRESS}#{CODE}")).unwrap()).unwrap();
    mail.0.borrow_mut().connect(&who.board(), &way(ADDRESS), None).unwrap();
    call(&empty, &mail);
    assert_eq!(gets(&empty), [(true, true), (true, false), (true, true)]);
}

#[test]
fn what_the_board_says_of_each_letter() {
    let board = MadeUp::new([]);
    let mail = connected(&board);
    call(&board, &mail);
    write(&mail, "Lock keepers", "", "One", "Hi");
    let refused = write(&mail, "Private mail", "Nobody", "Two", "Hi");
    write(&mail, "Lock keepers", "", "Please approve", "Hi");
    let called = call(&board, &mail);
    assert_eq!((called.sent, called.waits, called.refused, &called.wrong[..]), (2, 1, 1, ""));
    let now = letters(&mail);
    assert_eq!((&now[0].1[..], &now[0].2[..]), ("sent", ""));
    assert_eq!((&now[1].1[..], &now[1].2[..]), ("draft", "There is no member called Nobody"));
    assert!(now[2].1 == "sent" && now[2].2.contains("approve"));
    // put right, and sent again: the others are not posted twice
    let mut again = mail.0.borrow().letters().unwrap().into_iter().find(|l| l.id == refused).unwrap();
    again.body = "Hi there".into();
    mail.0.borrow_mut().keep(&again, NOW).unwrap();
    assert!(!letters(&mail)[1].2.is_empty());
    (again.to, again.state) = ("Rosa Quay".into(), "outbox".into());
    mail.0.borrow_mut().keep(&again, LATER).unwrap();
    assert_eq!(letters(&mail)[1].2, "");
    assert_eq!(call(&board, &mail).sent, 1);
    assert_eq!(board.0.lock().unwrap().got.len(), 3);
}

#[test]
fn a_line_that_breaks_loses_nothing() {
    for what in ["", "/send", "/get", "/have"] {
        for fault in [Fault::Deaf, Fault::Mute, Fault::Says(500, b"<html>".to_vec()), Fault::Says(503, br#"{"detail": "Back in a minute"}"#.to_vec())] {
            let board = MadeUp::new([]);
            let mail = connected(&board);
            call(&board, &mail);
            board.0.lock().unwrap().packets = [vec![FIRST, WHOLE], vec![MAIL]].into();
            write(&mail, "Lock keepers", "", "One", "Hi");
            write(&mail, "Lock keepers", "", "Two", "Hi");
            board.next(what, fault);
            assert!(!call(&board, &mail).wrong.is_empty(), "{what}");
            let sent = matches!(what, "/get" | "/have");
            assert_eq!(state(&mail), [if sent { "sent" } else { "outbox" }; 2], "{what}");
            assert_eq!(letters(&mail)[0].3, what == "/send", "{what}");
            assert_eq!(messages(&mail), if what == "/have" { 2 } else { 0 }, "{what}");
            // the next call puts it right
            let called = call(&board, &mail);
            assert_eq!((called.wrong, called.left), (String::new(), 0));
            assert_eq!((state(&mail), messages(&mail)), (vec!["sent".to_string(); 2], 3), "{what}");
            assert!(letters(&mail).iter().all(|l| !l.3));
            assert_eq!(board.0.lock().unwrap().got.len(), 2, "{what}: nothing twice");
        }
    }
}

#[test]
fn a_board_that_talks_nonsense() {
    let board = MadeUp::new([]);
    let mail = connected(&board);
    call(&board, &mail);
    board.0.lock().unwrap().packets = [vec![FIRST]].into();
    write(&mail, "Lock keepers", "", "One", "Hi");
    for body in [&b"{}"[..], b"[]", b"<html>", br#"{"replies": []}"#, br#"{"replies": [{"state": "posted"}, {"state": "posted"}]}"#, br#"{"replies": [{"state": "eaten"}]}"#] {
        board.next("/send", Fault::Says(200, body.into()));
        assert!(!call(&board, &mail).wrong.is_empty());
        assert_eq!(state(&mail), ["outbox"]);
    }
    // the file itself is no good to it: mail comes all the same
    board.next("/send", Fault::Says(400, br#"{"detail": "That file is damaged"}"#.to_vec()));
    let called = call(&board, &mail);
    assert_eq!((&called.wrong[..], called.new, called.sent), ("That file is damaged", 1, 0));
    assert!(!letters(&mail)[0].3);
    let whole = packet("CANAL", &[MAIL]);
    let other = packet("OTHER", &[MAIL]);
    for body in [&b"<html>"[..], &whole[..whole.len() / 2], &other] {
        board.next("/get", Fault::Says(200, body.into()));
        assert!(!call(&board, &mail).wrong.is_empty());
        assert_eq!((messages(&mail), mail.0.borrow().boards().unwrap().len()), (1, 1));
    }
    // it does not remember what was got: the same packet does not come for ever
    board.0.lock().unwrap().packets = [vec![MAIL], vec![WHOLE]].into();
    for _ in 0..50 {
        board.next("/have", Fault::Says(409, b"{}".to_vec()));
    }
    let before = asked(&board, "/get");
    assert_eq!((call(&board, &mail).new, asked(&board, "/get") - before), (1, 2));
}

#[test]
fn a_key_that_was_taken_away_and_a_board_with_another_name() {
    let board = MadeUp::new([vec![FIRST]]);
    let mail = connected(&board);
    call(&board, &mail);
    write(&mail, "Lock keepers", "", "One", "Hi");
    board.0.lock().unwrap().gone = true;
    let called = call(&board, &mail);
    assert!(called.unknown && called.wrong.contains("Connect to it again"));
    assert_eq!((state(&mail), letters(&mail)[0].3), (vec!["outbox".to_string()], false));
    board.0.lock().unwrap().gone = false;
    board.0.lock().unwrap().code = "BASIN".into();
    let called = call(&board, &mail);
    assert!(called.wrong.contains("BASIN") && !called.unknown);
    assert!(board.0.lock().unwrap().got.is_empty());
    assert!(line::leave(&board, ADDRESS, KEY).is_ok() && board.0.lock().unwrap().gone);
    assert!(line::leave(&board, ADDRESS, KEY).is_ok());                     // it has gone already
}

#[test]
fn a_letter_changed_while_it_was_on_its_way() {
    struct Meddles<'a>(&'a MadeUp, &'a Mail, i64);
    impl line::Line for Meddles<'_> {
        fn ask(&self, ask: line::Ask) -> Result<line::Reply> {
            let sending = ask.what == "/send" && self.0 .0.lock().unwrap().got.is_empty();
            let reply = self.0.ask(ask);
            if sending {
                let letter = self.1 .0.borrow().letters().unwrap().into_iter().find(|l| l.id == self.2).unwrap();
                self.1 .0.borrow_mut().keep(&LetterRow { state: "draft".into(), body: "Hi, and more".into(), ..letter }, LATER).unwrap();
            }
            reply
        }
    }
    let board = MadeUp::new([]);
    let mail = connected(&board);
    call(&board, &mail);
    let one = write(&mail, "Lock keepers", "", "One", "Hi");
    let called = line::call(&Meddles(&board, &mail, one), &mail, 1, KEY, NOW, &|_| ()).unwrap();
    assert_eq!((called.sent, &called.wrong[..]), (1, ""));
    let letter = mail.0.borrow().letters().unwrap().remove(0);
    assert_eq!((&letter.state[..], &letter.body[..]), ("draft", "Hi, and more"));           // not a word of it is lost
}

#[test]
fn a_file_by_hand_for_a_connected_board_is_the_same() {
    let board = MadeUp::new([]);
    let mail = connected(&board);
    call(&board, &mail);
    write(&mail, "日本 garden", "All", "水門, by hand", "ひらがな 🙂");
    let file = mail.0.borrow().pack(1).unwrap();
    board.ask(Ask { address: ADDRESS, what: "/send", key: Some(KEY), body: Some(Body::File(file.data)) }).unwrap();
    assert_eq!(call(&board, &mail).sent, 1);
    let got = &board.0.lock().unwrap().got;
    assert_eq!((got.len(), &got[0].subject[..], got[0].body.starts_with("ひらがな 🙂")), (1, "水門, by hand", true));
}

/// A board whose guard, or a proxy in front of it, turns a caller away in words of its own.
struct Guarded(u16);

impl Line for Guarded {
    fn ask(&self, ask: Ask) -> nocarrier_core::Result<Reply> {
        let (status, body) = if ask.what.is_empty() { (200, &br#"{"mailer":1,"name":"The Canal Basin","packet":"CANAL"}"#[..]) } else { (self.0, &b"Not now"[..]) };
        Ok(Reply { status, headers: Default::default(), body: body.to_vec() })
    }
}

#[test]
fn only_the_board_itself_can_say_the_key_is_unknown() {
    let mail = connected(&MadeUp::new([]));
    for status in [401, 403, 429, 502] {
        let called = line::call(&Guarded(status), &mail, 1, KEY, NOW, &|_| ()).unwrap();
        assert!(!called.unknown && !called.wrong.is_empty() && !called.wrong.contains("onnect"), "{status}: {}", called.wrong);
        assert!(line::leave(&Guarded(status), ADDRESS, KEY).is_err());
    }
}

#[test]
fn many_letters_go_in_parts() {
    let board = MadeUp::new([]);
    let mail = connected(&board);
    call(&board, &mail);
    for n in 0..101 {
        write(&mail, "Lock keepers", "", &format!("Number {n}"), "Hi");
    }
    assert_eq!((call(&board, &mail).sent, asked(&board, "/send")), (101, 2));
}

#[test]
fn by_hand_and_over_the_line_are_the_same_message() {
    let board = MadeUp::new([]);
    let mail = connected(&board);
    call(&board, &mail);
    let by_hand = || {
        let mut packet = qwk::open(&packet("CANAL", &[WHOLE])).unwrap();
        packet.messages[0].body = "??? pipipi :)".into();                      // as a packet with the PC's letters has it
        packet
    };
    assert_eq!(mail.0.borrow_mut().take("qwk", &by_hand(), None).unwrap().new, 1);
    let garden = area(&mail, "日本 garden");
    let id = mail.0.borrow().messages(garden).unwrap()[0].id;
    mail.0.borrow_mut().star(&[id], true).unwrap();
    mail.0.borrow_mut().mark(&[id], true).unwrap();
    board.0.lock().unwrap().packets = [vec![WHOLE]].into();
    assert_eq!(call(&board, &mail).new, 0);
    let row = mail.0.borrow().messages(garden).unwrap().remove(0);
    assert_eq!((row.id, row.starred, row.read, messages(&mail)), (id, true, true, 1));
    let search = |words: &str| mail.0.borrow().search(&Search { words: words.into(), ..Default::default() }).unwrap().rows.len();
    assert_eq!((search("ひらがな"), search("pipipi")), (1, 0));
    // the packet by hand once more changes nothing
    let again = mail.0.borrow_mut().take("qwk", &by_hand(), None).unwrap();
    assert_eq!((again.new, again.had, messages(&mail)), (0, 1, 1));
    assert!(mail.0.borrow().as_text(id).unwrap().1.contains("ひらがな"));
}
