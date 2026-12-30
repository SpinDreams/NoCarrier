//! A call by FTP, to a made-up board on this computer that is like Synchronet or like Mystic, and what is left when it goes wrong.

#[path = "../examples/made_up/mod.rs"]
mod made_up;

use made_up::ftp::{pretend, Board, Fault, Wires, NAME, PASSWORD};
use made_up::{packet, MadeUp, Post};
use nocarrier_core::ftp::{self, Care, Door, Met, Typed, Visit};
use nocarrier_core::line::{self, Called, Keys, Shared};
use nocarrier_core::store::{LetterRow, Store, Whose};
use nocarrier_core::{qwk, unzip::Zip, Result};
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;

const NOW: &str = "2026-12-30 17:00";
const FIRST: Post = Post { number: 41, area: 1, from: "Rosa Quay", to: "All", subject: "Low water", body: "It is low.", read: false };
const SECOND: Post = Post { number: 42, area: 1, from: "Rosa Quay", to: "All", subject: "High water", body: "It is high.", read: false };
const GOOD: Wires = Wires { shown: vec![], vouched: true };

fn typed(host: &str) -> Typed {
    Typed { host: host.into(), port: "".into(), name: NAME.into(), password: PASSWORD.into(), care: Care::Ftps, active: false }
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

/// Somebody at a computer, and the board they call.
struct Desk {
    board: Board,
    mail: Mail,
    keys: Safe,
    web: MadeUp,
    active: bool,
}

impl Desk {
    fn new(packets: &[&[Post]]) -> Self {
        let board = Board::new(packets.iter().map(|posts| packet("CANAL", posts)), Some(pretend()));
        Desk { board, mail: Mail(RefCell::new(Store::in_memory().unwrap())), keys: Safe::default(), web: MadeUp::new([]), active: false }
    }

    fn door(&self) -> Door {
        ftp::door(&Typed { active: self.active, ..typed(&self.board.host()) }).unwrap()
    }

    /// Connected, and called once so that the areas are here.
    fn connected(packets: &[&[Post]]) -> Self {
        let desk = Desk::new(&[&[]]);
        desk.connect(&GOOD, "", None);
        assert_eq!(desk.ring(&GOOD).wrong, "");
        desk.board.state.lock().unwrap().packets = packets.iter().map(|posts| packet("CANAL", posts)).collect();
        desk
    }

    fn connect(&self, wires: &Wires, yes: &str, whose: Option<Whose>) -> i64 {
        let mut visit = Visit::default();
        if !yes.is_empty() {
            assert_eq!(visit.knock(wires, &self.mail, self.door(), "").unwrap()["ask"], yes);
        }
        assert_eq!(visit.knock(wires, &self.mail, self.door(), yes).unwrap()["board"]["code"], "CANAL");
        let (board, kept) = visit.join(&self.web, &self.mail, &self.keys, whose).unwrap();
        assert!(kept);
        board
    }

    fn ring(&self, wires: &Wires) -> Called {
        line::ring(&self.web, wires, &self.mail, &self.keys, 1, NOW, &|_| ()).unwrap()
    }

    fn write(&self, subject: &str) -> i64 {
        let area = self.mail.0.borrow().boards().unwrap()[0].areas.iter().find(|a| a.name == "Lock keepers").unwrap().id;
        let letter = LetterRow {
            id: 0, kind: "new".into(), area, answers: None, to: "".into(), subject: subject.into(), body: "Hello café 門".into(), private: false, state: "outbox".into(),
            changed: "".into(), saved: "".into(), tried: "".into(), why: "".into(),
        };
        self.mail.0.borrow_mut().keep(&letter, NOW).unwrap()
    }

    /// (state, whether it has gone with no answer) of each letter.
    fn letters(&self) -> Vec<(String, bool)> {
        self.mail.0.borrow().letters().unwrap().into_iter().map(|l| (l.state, !l.tried.is_empty())).collect()
    }

    fn messages(&self) -> u32 {
        self.mail.0.borrow().boards().unwrap()[0].areas.iter().map(|a| a.total as u32).sum()
    }
}

#[test]
fn what_the_member_types() {
    let host = |text: &str| ftp::door(&typed(text)).map(|door| door.host);
    for (typed, is) in [("bbs.example", "bbs.example"), (" ftp://BBS.example/ ", "bbs.example"), ("ftps://bbs.example:2121", "bbs.example:2121"), ("bbs.example:21", "bbs.example"), ("[::1]:2121", "[::1]:2121")] {
        assert_eq!(host(typed).as_deref(), Ok(is));
    }
    for bad in ["", "https://bbs.example/mailer#ABCD2345", "bbs.example/files", "me@bbs.example", "me:pw@bbs.example", "bbs.example:99999", "two words", "bbs.example\r\nDELE x"] {
        assert!(host(bad).is_err(), "{bad}");
    }
    let with = |host: &str, port: &str, care| ftp::door(&Typed { port: port.into(), care, ..typed(host) }).map(|door| (door.address(), door.implicit));
    for (host, port, care, is) in [("bbs.example", "", Care::Implicit, "ftps://bbs.example:990"), ("bbs.example", " 2121 ", Care::Ftps, "ftps://bbs.example:2121"), ("bbs.example:2121", "2121", Care::Ftp, "ftp://bbs.example:2121"),
                                   ("bbs.example", "21", Care::Implicit, "ftps://bbs.example"), ("bbs.example:2121", "", Care::Implicit, "ftps://bbs.example:2121"), ("[::1]", "2121", Care::Ftp, "ftp://[::1]:2121")] {
        assert_eq!(with(host, port, care), Ok((is.to_string(), care == Care::Implicit)));
    }
    for (host, port) in [("bbs.example", "0"), ("bbs.example", "65536"), ("bbs.example", "ftp"), ("bbs.example:2121", "2122")] {
        assert!(with(host, port, Care::Ftps).is_err(), "{host} {port}");
    }
    let who = |name: &str, password: &str| ftp::door(&Typed { name: name.into(), password: password.into(), ..typed("bbs.example") }).is_ok();
    assert!(who("ann", "pw") && !who(" ", "pw") && !who("ann", ""));
    for bad in ["ann\r\nDELE x", "ann\0"] {
        assert!(!who(bad, "pw") && !who("ann", bad));
    }
}

#[test]
fn knocking() {
    let desk = Desk::new(&[&[FIRST]]);
    let knock = |wires: &Wires, door: Door| ftp::knock(wires, &door);
    assert_eq!(knock(&GOOD, desk.door()), Ok(Met::In("CANAL".into())));
    let wrong = Door { password: "guess".into(), ..desk.door() };
    assert!(matches!(knock(&GOOD, wrong), Ok(Met::Out(why)) if why.0 == "The board said: Invalid login"));
    // its password goes to nobody the member did not say yes to
    let logins = desk.board.heard("PASS");
    let own = Wires { shown: b"one".to_vec(), vouched: false };
    assert_eq!(knock(&own, desk.door()), Ok(Met::Cert(b"one".to_vec())));
    assert_eq!(knock(&own, Door { cert: b"another".to_vec(), ..desk.door() }), Ok(Met::Cert(b"one".to_vec())));
    for fault in ["500 What", "431 TLS not available", "202 Not here"] {
        desk.board.next("AUTH", Fault::Says(fault));
        assert_eq!(knock(&GOOD, desk.door()), Ok(Met::Plain(String::new())));
    }
    desk.board.next("PROT", Fault::Says("534 No"));
    assert!(matches!(knock(&GOOD, desk.door()), Ok(Met::Plain(why)) if why.contains("not the mail")));
    assert_eq!((desk.board.heard("PASS"), desk.board.heard("USER")), (logins, logins));
    assert_eq!(knock(&own, Door { cert: b"one".to_vec(), ..desk.door() }), Ok(Met::In("CANAL".into())));
    assert_eq!(knock(&GOOD, Door { plain: true, ..desk.door() }), Ok(Met::In("CANAL".into())));
    // protected from the first word, and a board that will not call back
    desk.board.state.lock().unwrap().implicit = true;
    desk.board.next("PROT", Fault::Says("503 What"));
    assert_eq!(knock(&GOOD, Door { implicit: true, ..desk.door() }), Ok(Met::In("CANAL".into())));
    assert_eq!(knock(&own, Door { implicit: true, ..desk.door() }), Ok(Met::Cert(b"one".to_vec())));
    desk.board.state.lock().unwrap().implicit = false;
    for no in ["500 What", "202 Not here"] {
        desk.board.next("PORT", Fault::Says(no));
        assert!(knock(&GOOD, Door { active: true, ..desk.door() }).unwrap_err().0.starts_with("The board said"));
    }
    let tell = |here: &str, board: &str, plain| ftp::call_me(here.parse().unwrap(), board.parse().unwrap(), plain).ok();
    let home = Some(("PORT", "192,168,1,9,195,80".to_string()));
    assert_eq!((tell("192.168.1.9:50000", "203.0.113.5", true), tell("192.168.1.9:50000", "192.168.1.20", false)), (home.clone(), home));
    assert_eq!(tell("192.168.1.9:50000", "203.0.113.5", false), None);
    assert_eq!(tell("[2001:db8::9]:50000", "2001:db8::5", false), Some(("EPRT", "|2|2001:db8::9|50000|".to_string())));
    // the old way to a second connection, and a list that does not show the packet
    desk.board.next("EPSV", Fault::Says("500 What"));
    assert_eq!(knock(&GOOD, desk.door()), Ok(Met::In("CANAL".into())));
    desk.board.state.lock().unwrap().hidden = true;
    assert_eq!(knock(&GOOD, desk.door()), Ok(Met::In(String::new())));
    for nonsense in ["HTTP/1.1 400 Bad", "", "999 What", "22"] {
        desk.board.next("USER", Fault::Says(nonsense));
        assert_eq!(knock(&GOOD, desk.door()).unwrap_err().0, "What answered there is no FTP server");
    }
}

#[test]
fn a_board_that_does_not_show_its_name() {
    let desk = Desk::new(&[&[FIRST]]);
    desk.board.state.lock().unwrap().hidden = true;
    let mut visit = Visit::default();
    assert!(visit.called(&desk.mail, "CANAL").is_err() && visit.join(&desk.web, &desk.mail, &desk.keys, None).is_err());
    assert_eq!(visit.knock(&GOOD, &desk.mail, desk.door(), "").unwrap()["ask"], "code");
    for bad in ["", "TOOLONGNAME", "../X", "A B"] {
        assert!(visit.called(&desk.mail, bad).unwrap_err().0.contains("cannot be a packet name"), "{bad}");
    }
    assert_eq!(visit.called(&desk.mail, " canal.qwk ").unwrap()["board"]["code"], "CANAL");
    assert_eq!((visit.join(&desk.web, &desk.mail, &desk.keys, None), desk.board.heard("PASS")), (Ok((1, true)), 1));
    assert_eq!(desk.ring(&GOOD).new, 1);
}

#[test]
fn a_whole_call() {
    for (mystic, active) in [(false, false), (true, false), (false, true), (true, true)] {
        let desk = Desk { active, ..Desk::new(&[&[FIRST]]) };
        desk.board.state.lock().unwrap().mystic = mystic;
        if active {
            desk.board.next("RETR", Fault::Slow);                // Synchronet packs before it calls back, for minutes at times
        }
        desk.connect(&GOOD, "", None);
        let name = |desk: &Desk| desk.mail.0.borrow().boards().unwrap()[0].name.clone();
        assert_eq!(name(&desk), desk.board.host());                         // until its first packet says more
        let logins = desk.board.heard("PASS");
        assert_eq!(desk.ring(&GOOD), Called { board: 1, name: "The Canal Basin".into(), new: 1, ..Default::default() });
        assert_eq!((name(&desk), desk.board.heard("PASS")), ("The Canal Basin".into(), logins + 1));          // each is one of the day's calls
        desk.write("One");
        desk.write("Two");
        let called = desk.ring(&GOOD);
        assert_eq!((called.sent, called.new, &called.wrong[..]), (2, 0, ""));
        assert_eq!((desk.letters(), desk.board.got()), (vec![("sent".to_string(), false); 2], 1));
        // an old board gets the PC's letters, and no part it does not know
        let got = desk.board.state.lock().unwrap().got[0].clone();
        let mut zip = Zip::open(&got).unwrap();
        let text = zip.read("CANAL.MSG", 9000).unwrap().unwrap();
        assert!(text.windows(5).any(|part| part == b"caf\x82 ") && zip.read("HEADERS.DAT", 9000).unwrap().is_none());
        assert!(text.windows(qwk::TEAR.len()).any(|part| part == qwk::TEAR.as_bytes()));
        // nothing waits, so nothing goes
        assert_eq!((desk.ring(&GOOD).wrong, desk.board.heard("STOR")), (String::new(), 1));
        assert_eq!(desk.mail.0.borrow().boards().unwrap()[0].called, NOW);
        assert_eq!((desk.board.heard("PORT") > 0, desk.board.heard("EPSV") > 0), (active, !active));
    }
}

#[test]
fn replies_that_do_not_get_there() {
    // the board has nothing: they wait, go with the next call, and mail comes all the same
    for (what, fault) in [("STOR", "553 Invalid path or filename."), ("STOR", "452 Disk full"), ("PASV", "425 No"), ("EPSV", "229 Nonsense")] {
        let desk = Desk::connected(&[&[FIRST]]);
        desk.write("One");
        if what == "PASV" {
            desk.board.next("EPSV", Fault::Says("500 What"));
        }
        desk.board.next(what, Fault::Says(fault));
        let called = desk.ring(&GOOD);
        assert!(called.wrong.starts_with("The replies were not taken. ") && called.new == 1, "{called:?}");
        assert_eq!(desk.letters(), [("outbox".to_string(), false)]);
        assert_eq!((desk.ring(&GOOD).sent, desk.board.got()), (1, 1));
    }
    // the board may have them: that is remembered, for the window to ask about
    let desk = Desk::connected(&[&[FIRST]]);
    let one = desk.write("One");
    desk.board.next("STOR", Fault::Mute);
    let called = desk.ring(&GOOD);
    assert!(called.wrong.contains("did not say whether it has your replies") && called.sent + called.new == 0);
    assert_eq!((desk.letters(), desk.board.got()), (vec![("outbox".to_string(), true)], 1));
    assert_eq!(desk.mail.0.borrow_mut().sent(&[one]).unwrap(), 1);
    assert_eq!((desk.ring(&GOOD).new, desk.board.got()), (1, 1));
    // one that was changed since is another letter, and the board has not got that
    let two = desk.write("Two");
    desk.board.next("STOR", Fault::Mute);
    desk.ring(&GOOD);
    let letter = desk.mail.0.borrow().letters().unwrap().into_iter().find(|l| l.id == two).unwrap();
    desk.mail.0.borrow_mut().keep(&LetterRow { body: "And more".into(), ..letter }, "2026-12-30 18:00").unwrap();
    assert_eq!(desk.mail.0.borrow_mut().sent(&[two]).unwrap(), 0);
}

#[test]
fn mail_that_does_not_come_whole() {
    for (what, fault) in [("RETR", Fault::Deaf), ("RETR", Fault::Half), ("RETR", Fault::Says("451 Time-out waiting for packet creation.")), ("PASS", Fault::Says("530 Maximum logons per day reached.")), ("USER", Fault::Deaf)] {
        let desk = Desk::connected(&[&[FIRST, SECOND]]);
        desk.board.next(what, fault);
        let called = desk.ring(&GOOD);
        assert!(!called.wrong.is_empty() && !called.unknown, "{called:?}");
        assert_eq!((called.new, desk.messages()), (0, 0));
        assert_eq!((desk.ring(&GOOD).new, desk.messages()), (2, 2));             // the board still had it
    }
    // all of it came, and only the board's last word did not
    let desk = Desk::connected(&[&[FIRST]]);
    desk.board.next("RETR", Fault::Mute);
    assert_eq!((desk.ring(&GOOD).new, desk.messages()), (1, 1));
    // a packet the board made of nothing
    desk.board.state.lock().unwrap().packets = [vec![]].into();
    assert_eq!(desk.ring(&GOOD), Called { board: 1, name: "The Canal Basin".into(), ..Default::default() });
}

#[test]
fn a_packet_nobody_can_open_is_kept() {
    let desk = Desk::connected(&[]);
    desk.board.state.lock().unwrap().packets = [b"no packet at all".to_vec(), packet("CANAL", &[FIRST])].into();
    let called = desk.ring(&GOOD);
    assert!(called.wrong.contains("cannot open") && called.wrong.contains("It is kept"), "{}", called.wrong);
    assert_eq!((desk.ring(&GOOD).new, desk.mail.0.borrow().landed(1).unwrap()[0].1.clone()), (1, b"no packet at all".to_vec()));
    // the same again does not fill the computer
    desk.board.state.lock().unwrap().packets = [b"no packet at all".to_vec()].into();
    assert!(desk.ring(&GOOD).wrong.contains("cannot open") && desk.mail.0.borrow().landed(1).unwrap().len() == 1);
    // one that came and was not taken yet, as when the computer stopped just then: the next call has it, also if the board is not there
    desk.mail.0.borrow_mut().land(1, &packet("CANAL", &[SECOND])).unwrap();
    desk.board.next("USER", Fault::Deaf);
    let called = desk.ring(&GOOD);
    assert_eq!((called.new, called.wrong.is_empty(), desk.messages(), desk.mail.0.borrow().landed(1).unwrap().len()), (1, false, 2, 1));
    desk.mail.0.borrow_mut().forget(1).unwrap();
    assert!(desk.mail.0.borrow().landed(1).unwrap().is_empty());
}

#[test]
fn a_board_that_was_protected_stays_so() {
    let own = |cert: &[u8]| Wires { shown: cert.to_vec(), vouched: false };
    let desk = Desk::new(&[&[FIRST]]);
    desk.connect(&own(b"one"), "cert", None);
    let logins = desk.board.heard("USER");
    assert!(desk.ring(&own(b"two")).wrong.contains("another certificate"));
    desk.board.next("AUTH", Fault::Says("500 No"));
    assert!(desk.ring(&own(b"one")).wrong.contains("now it is not"));
    assert_eq!(desk.board.heard("USER"), logins);
    assert_eq!(desk.ring(&own(b"one")).new, 1);
    // the member may say that it has none
    let desk = Desk::new(&[&[FIRST]]);
    desk.board.state.lock().unwrap().guard = None;
    desk.connect(&GOOD, "plain", None);
    let address = desk.mail.0.borrow().boards().unwrap()[0].address.clone();
    assert_eq!((address, desk.ring(&GOOD).new), (format!("ftp://{}", desk.board.host()), 1));
}

#[test]
fn a_board_that_was_here_before() {
    let desk = Desk::new(&[&[SECOND]]);
    let by_hand = qwk::open(&packet("CANAL", &[FIRST])).unwrap();
    desk.mail.0.borrow_mut().take("qwk", &by_hand, None).unwrap();
    let mut visit = Visit::default();
    assert_eq!(visit.knock(&GOOD, &desk.mail, desk.door(), "").unwrap()["alike"], json!([1]));
    assert!(visit.join(&desk.web, &desk.mail, &desk.keys, None).unwrap_err().0.contains("same board"));
    assert_eq!(desk.connect(&GOOD, "", Some(Whose::Same(1))), 1);
    let name = desk.mail.0.borrow().boards().unwrap()[0].name.clone();
    assert_eq!((&name[..], desk.messages(), desk.ring(&GOOD).new), ("The Canal Basin", 1, 1));
    // connected once more, as with a new password: it is known now, and one password is kept
    let mut visit = Visit::default();
    visit.knock(&GOOD, &desk.mail, desk.door(), "").unwrap();
    assert_eq!((visit.join(&desk.web, &desk.mail, &desk.keys, Some(Whose::Same(1))), desk.keys.0.borrow().len()), (Ok((1, true)), 1));
    assert_eq!(line::part(&desk.web, &desk.mail, &desk.keys, 1), Ok(true));
    let store = desk.mail.0.borrow();
    assert_eq!((desk.keys.0.borrow().len(), store.way(1).unwrap(), store.boards().unwrap()[0].areas.len()), (0, None, 4));
}
