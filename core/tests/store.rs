//! What is kept, and how it is found again.

mod common;

use common::*;
use nocarrier_core::store::{Keep, Keeping, LetterRow, Search, Store, Whose, MOST_FOUND};
use nocarrier_core::{calls, qwk, Error, Page};
use serde_json::json;

const NOW: &str = "2026-12-29 10:30";

fn filled() -> Store {
    let mut store = Store::in_memory().unwrap();
    store.take("qwk", &reframe(), None).unwrap();
    store
}

/// With more messages in an area than are kept at first.
const ALL: Keeping = Keeping { keep: Keep::All, most: 0, days: 0 };

fn area(store: &Store, name: &str) -> i64 {
    store.boards().unwrap().iter().flat_map(|b| &b.areas).find(|a| a.name == name).unwrap().id
}

fn letter(area: i64, subject: &str) -> LetterRow {
    LetterRow { id: 0, kind: "new".into(), area, answers: None, to: "Bob".into(), subject: subject.into(), body: "Words".into(), private: false, state: "outbox".into(), changed: "".into(), saved: "".into(), tried: "".into(), why: "".into() }
}

fn found(store: &Store, words: &str) -> Vec<String> {
    store.search(&Search { words: words.into(), ..Default::default() }).unwrap().rows.into_iter().map(|m| m.subject).collect()
}

#[test]
fn a_second_packet_adds_only_what_is_new() {
    let mut store = Store::in_memory().unwrap();
    let mut packet = reframe();
    let late = packet.messages.pop().unwrap();
    let first = store.take("qwk", &packet, None).unwrap();
    assert_eq!((first.new, first.had, &first.name[..]), (6, 0, "The Old Mill"));
    packet.messages.push(late);
    packet.areas[1].name = "The village green".into();
    let second = store.take("qwk", &packet, None).unwrap();
    assert_eq!((second.board, second.new, second.had), (first.board, 1, 6));
    let mut again = packet.messages[1].clone();
    again.body = "Its board numbers from 1 again, and this is another".into();
    packet.messages = vec![again];
    assert_eq!(store.take("qwk", &packet, None).unwrap().new, 1);
    let boards = store.boards().unwrap();
    assert_eq!(boards.len(), 1);
    let areas: Vec<_> = boards[0].areas.iter().map(|a| (&a.name[..], &a.posts[..], a.writes, a.total, a.unread)).collect();
    assert_eq!(areas, [("Private mail", "private", true, 1, 1), ("The village green", "public", true, 4, 4), ("News", "public", false, 1, 1), ("Far away", "public", true, 2, 2)]);
}

#[test]
fn boards_are_kept_apart() {
    let mut store = filled();
    let other = store.take("qwk", &qwk::open(&bare(&[Raw { number: "102", ..PLAIN }])).unwrap(), None).unwrap();
    let boards = store.boards().unwrap();
    assert_eq!(boards.iter().map(|b| (&b.code[..], &b.name[..])).collect::<Vec<_>>(), [("ELSEWHER", "Elsewhere"), ("OLDMILL", "The Old Mill")]);
    assert_eq!(found(&store, "hi there"), ["Hello"]);
    store.keep(&letter(boards[0].areas[1].id, "To go"), NOW).unwrap();
    store.forget(other.board).unwrap();
    assert_eq!(store.boards().unwrap().len(), 1);
    assert!(found(&store, "hi there").is_empty() && store.letters().unwrap().is_empty());
    assert_eq!(found(&store, "two"), ["Short"]);
}

#[test]
fn reading_marks_and_threads() {
    let mut store = filled();
    let general = area(&store, "General");
    let rows = store.messages(general).unwrap();
    assert_eq!(rows.iter().map(|m| m.parent).collect::<Vec<_>>(), [None, Some(rows[0].id), None]);
    let opened = store.message(rows[1].id).unwrap();
    assert!(!opened.row.read && opened.row.to_member && !opened.answered && opened.drawn.rows[0][0].t.starts_with("It is EUR5"));
    store.mark(&[rows[1].id], true).unwrap();
    assert!(store.message(rows[1].id).unwrap().row.read);
    store.mark_area(general).unwrap();
    store.mark(&[rows[0].id], false).unwrap();
    assert_eq!(store.boards().unwrap()[0].areas[1].unread, 1);
    assert_eq!(store.message(9999).unwrap_err(), Error("That message is not here now".into()));
}

#[test]
fn searching() {
    let mut store = filled();
    let art = Raw { subject: b"Art", text: b"\x1b[1;31mRe\x1b[32md\x1b[0m words\xe3", ..PLAIN };
    let other = store.take("qwk", &qwk::open(&bare(&[art])).unwrap(), None).unwrap().board;
    assert_eq!(found(&store, "CAFE"), ["A subject a good deal longer than a header holds"]);
    assert_eq!(found(&store, "only read"), ["A private letter"]);
    assert_eq!(found(&store, "\"only read\""), [""; 0]);
    assert_eq!(found(&store, "\"can read this\""), ["A private letter"]);
    assert_eq!(found(&store, "red wor"), ["Art"]);                              // as it is seen, not as its codes cut it
    assert_eq!(found(&store, "31m"), [""; 0]);
    let wide = format!("\x1b[1m{}remarkable\x1b[0m \u{1f642}hello", "x".repeat(75));
    store.take("qwk", &qwk::open(&bare(&[Raw { subject: b"Wide", text: wide.as_bytes(), ..PLAIN }])).unwrap(), None).unwrap();
    assert_eq!((found(&store, "hello wide"), found(&store, "cafe\u{301}").len()), (vec!["Wide".to_string()], 1));
    for odd in ["", "  ", "\"", "\"\"", "*", "NEAR(", "a AND", "subject:", "-", "';--", "(((", "\"unclosed words", "x\0y"] {
        found(&store, odd);
    }
    let within = |s: Search| store.search(&s).unwrap().rows.len();
    let words = || "bob".to_string();
    assert_eq!(within(Search { words: words(), ..Default::default() }), 6);
    assert_eq!(within(Search { words: words(), board: Some(other), ..Default::default() }), 2);
    assert_eq!(within(Search { words: words(), area: Some(area(&store, "Far away")), ..Default::default() }), 1);
}

#[test]
fn mail_to_you_and_what_you_marked() {
    let mut store = filled();
    let list = |store: &Store, search: Search| store.search(&search).unwrap().rows.into_iter().map(|m| m.subject).collect::<Vec<_>>();
    let mine = || Search { mine: true, ..Default::default() };
    assert_eq!(list(&store, mine()), ["A subject a good deal longer than a header holds", "A private letter"]);
    assert_eq!(list(&store, Search { words: "only you".into(), ..mine() }), ["A private letter"]);
    assert_eq!(store.counts().unwrap().mine, 2);
    let id = store.messages(area(&store, "News")).unwrap()[0].id;
    store.star(&[id], true).unwrap();
    assert!(store.message(id).unwrap().row.starred);
    assert_eq!(list(&store, Search { starred: true, ..Default::default() }), ["The wheel turns"]);
    store.mark(&[store.messages(area(&store, "Private mail")).unwrap()[0].id], true).unwrap();
    assert_eq!(store.counts().unwrap().mine, 1);
    assert_eq!(store.names(1).unwrap(), ["Bob", "Zoë", "Miller", "somebody_with_a_long_name@lemmy.example"]);
    assert_eq!(["bob ", "ZOË", "sysop", "Bo", "Ann Example"].map(|name| store.knows(1, name).unwrap()), [true, true, true, false, false]);
    assert!(!store.knows(2, "Bob").unwrap());
}

#[test]
fn a_boards_own_pages() {
    let mut store = Store::in_memory().unwrap();
    let page = |name: &str, body: &str| Page { name: name.into(), title: name.into(), body: body.into() };
    let mut packet = nocarrier_core::Delivery { pages: vec![page("HELLO", "Hi"), page("NEWS", "Old")], ..reframe() };
    store.take("qwk", &packet, None).unwrap();
    let pages = |store: &Store| store.boards().unwrap()[0].pages.iter().map(|p| (p.id, p.title.clone(), p.read)).collect::<Vec<_>>();
    for (id, ..) in pages(&store) {
        store.page(id).unwrap();
    }
    packet.pages = vec![page("NEWS", "New"), page("HELLO", "Hi")];
    store.take("qwk", &packet, None).unwrap();
    assert_eq!(pages(&store), [(3, "NEWS".to_string(), false), (1, "HELLO".to_string(), true)]);       // only what changed is new
    assert_eq!(store.page(3).unwrap().rows[0][0].t, "New");
    assert!(store.page(9).is_err());
    // a deleted one stays away until the board has something else to say there
    assert_eq!((store.delete_pages(&[2]).unwrap(), store.delete_pages(&[1, 3, 9]).unwrap(), store.delete_pages(&[1]).unwrap()), (0, 2, 0));
    assert!(pages(&store).is_empty() && store.page(1).is_err());
    store.take("qwk", &packet, None).unwrap();
    assert!(pages(&store).is_empty());
    packet.pages = vec![page("NEWS", "Newer"), page("HELLO", "Hi")];
    store.take("qwk", &packet, None).unwrap();
    assert_eq!(pages(&store), [(4, "NEWS".to_string(), false)]);
}

#[test]
fn passing_on_and_saving() {
    let store = filled();
    let (general, mail, news) = (area(&store, "General"), area(&store, "Private mail"), area(&store, "News"));
    let first = |area: i64| store.messages(area).unwrap()[0].id;
    let on = store.forward(first(general)).unwrap();
    assert_eq!((on.area, on.private, &on.to[..], &on.subject[..], on.answers), (general, false, "", "Fwd: Short", None));
    assert_eq!(on.body, "\n* Passed on from General\n* Written by Bob to All, 2026-12-28 20:02\n\nOne\nTwo\n");
    assert_eq!([first(mail), first(news)].map(|id| store.forward(id).map(|l| (l.area, l.private)).unwrap()), [(mail, true); 2]);
    let (name, text) = store.as_text(first(mail)).unwrap();
    assert_eq!(name, "The Old Mill - A private letter.txt");
    assert!(text.starts_with("From:    Bob\nTo:      Ann Example\n") && text.ends_with("\n\nDear Ann,\n\nOnly you can read this.\n\nBob\n"));
}

#[test]
fn a_search_says_when_there_is_more() {
    let mut store = Store::in_memory().unwrap();
    let numbers: Vec<String> = (0..=MOST_FOUND).map(|n| n.to_string()).collect();
    let all: Vec<Raw> = numbers.iter().map(|number| Raw { number, ..PLAIN }).collect();
    store.keep_to(&ALL).unwrap();
    store.take("qwk", &qwk::open(&bare(&all)).unwrap(), None).unwrap();
    let got = store.search(&Search { words: "hi".into(), ..Default::default() }).unwrap();
    assert!(got.more && got.rows.len() == MOST_FOUND);
}

#[test]
fn an_answer_is_ready_to_type_in() {
    let mut store = filled();
    let (general, mail) = (area(&store, "General"), area(&store, "Private mail"));
    let asked = store.messages(general).unwrap()[1].id;
    let public = store.answer(asked, false).unwrap();
    assert_eq!((public.area, &public.to[..], public.private, public.answers), (general, "somebody_with_a_long_name@lemmy.example", false, Some(asked)));
    assert!(public.subject.starts_with("Re: A subject") && public.body.contains(" sn> It is EUR5"));
    let private = store.answer(asked, true).unwrap();
    assert_eq!((private.area, private.private), (mail, true));
    let post = store.messages(mail).unwrap()[0].id;
    let back = store.answer(post, false).unwrap();
    assert_eq!((back.area, back.private, &back.subject[..]), (mail, true, "Re: A private letter"));
    let mut again = back.clone();
    again.id = store.keep(&LetterRow { state: "outbox".into(), ..back }, NOW).unwrap();
    assert!(store.message(post).unwrap().answered);
    let sent = store.pack(1).unwrap();
    assert_eq!((&sent.name[..], &sent.letters[..]), ("OLDMILL.REP", &[again.id][..]));
    assert_eq!(charset_field(&unzip(&sent.data).1[128 + 108..128 + 116]), "101");
}

fn charset_field(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw).trim().to_string()
}

#[test]
fn a_private_answer_on_a_board_that_does_not_say_what_its_areas_take() {
    let mut store = Store::in_memory().unwrap();
    store.take("qwk", &qwk::open(&bare(&[PLAIN])).unwrap(), None).unwrap();
    let asked = store.messages(area(&store, "General")).unwrap()[0].id;
    assert_eq!(store.answer(asked, true).unwrap().area, area(&store, "E-mail"));
    // on some boards a letter marked private in an ordinary area is there for all to read
    let mut other = Store::in_memory().unwrap();
    let mut mail_less = |raw: Raw| {
        let data = zip(&[("CONTROL.DAT", &control("NOMAIL", &[(0, "Chat"), (1, "General")])), ("MESSAGES.DAT", &messages(&[raw]))]);
        other.take("qwk", &qwk::open(&data).unwrap(), None).unwrap();
        let general = area(&other, "General");
        let asked = other.messages(general).unwrap()[0].id;
        let kept = other.keep(&LetterRow { private: true, ..letter(general, "Psst") }, NOW);
        (general, other.answer(asked, true), kept)
    };
    let (_, answer, kept) = mail_less(PLAIN);
    assert!(answer.unwrap_err_text().contains("no private mail") && kept.unwrap_err_text().contains("public"));
    let (general, answer, kept) = mail_less(Raw { number: "2", status: b'*', ..PLAIN });     // it keeps private ones there
    assert!(answer.unwrap().area == general && kept.is_ok());
}

/// A packet as Synchronet's: area 0 is mail, and it says nothing of it.
fn synchronet(areas: &[(u32, &str)], extra: &str, all: &[Raw]) -> nocarrier_core::Delivery {
    let list: Vec<(u32, &str)> = std::iter::once((0, "E-mail")).chain(areas.iter().copied()).collect();
    qwk::open(&zip(&[("CONTROL.DAT", &control("SYNC", &list)), ("TOREADER.EXT", extra.as_bytes()), ("MESSAGES.DAT", &messages(all))])).unwrap()
}

#[test]
fn what_was_read_on_the_board_is_read_here() {
    let mut store = Store::in_memory().unwrap();
    let raw = messages(&[Raw { from: b"ANN EXAMPLE", ..PLAIN }, Raw { number: "2", ..PLAIN }, Raw { number: "3", ..PLAIN }]);
    let packet = |headers: &str| qwk::open(&zip(&[("CONTROL.DAT", &control("SEEN", &[(0, "E-mail"), (1, "General")])), ("HEADERS.DAT", headers.as_bytes()), ("MESSAGES.DAT", &raw)])).unwrap();
    let first = store.take("qwk", &packet("[80]\r\nRead: true\r\n\r\n[180]\r\nRead: false\r\n"), None).unwrap();
    let general = area(&store, "General");
    let seen = |store: &Store| { let mut all: Vec<_> = store.messages(general).unwrap().iter().map(|m| (m.id, m.read)).collect(); all.sort(); all.iter().map(|m| m.1).collect::<Vec<_>>() };
    assert_eq!(((first.new, first.seen, first.had), seen(&store)), ((2, 1, 0), vec![true, false, false]));
    // one that is here stays as the member left it here
    store.mark(&[1], false).unwrap();
    let again = store.take("qwk", &packet("[80]\r\nRead: true\r\n\r\n[180]\r\nRead: true\r\n"), None).unwrap();
    assert_eq!(((again.new, again.seen, again.had), seen(&store)), ((0, 0, 3), vec![false, false, false]));
}

#[test]
fn a_private_answer_on_a_mystic_board() {
    let mut store = Store::in_memory().unwrap();
    let data = zip(&[("CONTROL.DAT", &control("MYSTIC", &[(1, "Local BBS E-m"), (2, "General")])), ("DOOR.ID", b"DOOR = Mystic BBS"),
                     ("MESSAGES.DAT", &messages(&[Raw { number: "5", area: 2, text: b"|14Hello\xe3", ..PLAIN }]))]);
    store.take("qwk", &qwk::open(&data).unwrap(), None).unwrap();
    let mail = area(&store, "Local BBS E-m");
    assert_eq!(store.boards().unwrap()[0].areas.iter().map(|a| &a.posts[..]).collect::<Vec<_>>(), ["private", "public"]);
    let asked = store.messages(area(&store, "General")).unwrap()[0].id;
    let answer = store.answer(asked, true).unwrap();
    assert!((answer.area, answer.private) == (mail, true) && answer.body.contains(" BO> Hello"), "{answer:?}");
    store.keep(&LetterRow { state: "outbox".into(), ..answer }, NOW).unwrap();
    let sent = unzip(&store.pack(1).unwrap().data).1;
    // its mail has numbers of its own, so the one of the message in General stays here
    assert_eq!((sent[128], charset_field(&sent[129..136]), charset_field(&sent[128 + 108..128 + 116])), (b'*', "1".into(), String::new()));
}

#[test]
fn a_private_answer_goes_to_the_boards_mail_first() {
    let mut store = Store::in_memory().unwrap();
    store.take("qwk", &synchronet(&[(1, "General"), (2, "Notes to the SysOp"), (3, "Orders"), (4, "Closed")], "AREA 1 aO\r\nAREA 2 aP\r\nAREA 3 aOZ\r\nAREA 4 aPZ\r\n",
                                  &[Raw { number: "77", ..PLAIN }, Raw { area: 3, ..PLAIN }, Raw { area: 4, ..PLAIN }]), None).unwrap();
    let asked = store.messages(area(&store, "General")).unwrap()[0].id;
    let answer = store.answer(asked, true).unwrap();
    assert_eq!(answer.area, area(&store, "E-mail"));
    store.keep(&LetterRow { state: "outbox".into(), ..answer }, NOW).unwrap();
    assert_eq!(charset_field(&unzip(&store.pack(1).unwrap().data).1[128 + 108..128 + 116]), "");      // 77 is another letter's number there
    let order = store.messages(area(&store, "Orders")).unwrap()[0].id;
    assert!(store.answer(order, false).unwrap_err_text().contains("no answers in Orders"));
    assert!(store.answer(order, true).is_ok());
    // where all is private an answer is so too, and goes to the mail if that area takes none
    let closed = store.messages(area(&store, "Closed")).unwrap()[0].id;
    assert_eq!(store.answer(closed, false).map(|l| (l.area, l.private)).unwrap(), (area(&store, "E-mail"), true));
}

#[test]
fn letters_follow_their_area_to_its_new_number() {
    let mut store = Store::in_memory().unwrap();
    let old = [(1, "General"), (2, "SysOps"), (3, "Gone soon")];
    store.take("qwk", &synchronet(&old, "", &[Raw { area: 2, subject: b"Him", ..PLAIN }]), None).unwrap();
    let (sysops, gone) = (area(&store, "SysOps"), area(&store, "Gone soon"));
    store.keep(&letter(sysops, "Ban him"), NOW).unwrap();
    let lost = store.keep(&letter(gone, "To nowhere"), NOW).unwrap();
    let taken = store.take("qwk", &synchronet(&[(1, "General"), (2, "Chatter"), (3, "SysOps")], "", &[]), None).unwrap();
    assert_eq!((taken.back, area(&store, "SysOps")), (1, sysops));
    assert_eq!(store.messages(sysops).unwrap()[0].subject, "Him");
    assert!(store.messages(area(&store, "Chatter")).unwrap().is_empty());
    assert_eq!(store.letters().unwrap().iter().find(|l| l.id == lost).unwrap().state, "draft");
    let raw = unzip(&store.pack(1).unwrap().data).1;
    assert_eq!((raw[128 + 123], charset_field(&raw[128 + 71..128 + 96])), (3, "Ban him".into()));
    let taken = store.take("qwk", &synchronet(&[(1, "General"), (2, "Chatter"), (3, "SysOps")], "AREA 3 aR\r\n", &[]), None).unwrap();
    assert_eq!(taken.back, 1);                                                  // it is read only now
}

#[test]
fn nobody_sends_anothers_letters() {
    let mut store = Store::in_memory().unwrap();
    let mut packet = synchronet(&[(1, "General")], "", &[PLAIN]);
    store.take("qwk", &packet, None).unwrap();
    let mine = store.keep(&letter(area(&store, "General"), "Mine"), NOW).unwrap();
    packet.board.member = "Ann Example".into();                                 // the same name in other letters
    assert!(store.take("qwk", &packet, None).is_ok());
    packet.board.member = "Ben Example".into();
    let same = Some(Whose::Same(1));
    let why = store.take("qwk", &packet, same).unwrap_err().0;
    assert!(why.contains("for Ben Example") && why.contains("Ann Example has replies"), "{why}");
    store.drop_letters(&[mine]).unwrap();
    assert!(store.take("qwk", &packet, same).is_ok());
}

#[test]
fn what_cannot_be_sent_stays_a_draft() {
    let mut store = filled();
    let (general, news, mail) = (area(&store, "General"), area(&store, "News"), area(&store, "Private mail"));
    let mut refused = |letter: LetterRow| store.keep(&letter, NOW).unwrap_err().0;
    assert!(refused(letter(news, "Mine")).contains("cannot write"));
    assert!(refused(LetterRow { private: true, ..letter(general, "Psst") }).contains("public"));
    assert!(refused(letter(general, " ")).contains("subject"));
    assert!(refused(LetterRow { body: "\n".into(), ..letter(general, "Empty") }).contains("nothing in it"));
    assert!(refused(letter(9999, "Nowhere")).contains("where it goes"));
    assert!(refused(LetterRow { to: " ".into(), ..letter(mail, "To nobody") }).contains("who it is to"));
    assert!(refused(LetterRow { state: "sent".into(), ..letter(general, "x") }).contains("draft"));
    let id = store.keep(&LetterRow { state: "draft".into(), subject: "".into(), ..letter(general, "") }, NOW).unwrap();
    assert_eq!(store.letters().unwrap()[0].id, id);
    assert!(store.pack(1).unwrap_err_text().contains("nothing in the outbox for The Old Mill"));
    let id = store.keep(&letter(mail, "Always private here"), NOW).unwrap();
    assert!(store.letters().unwrap().iter().find(|l| l.id == id).unwrap().private);
    // a board that takes 25 letters of a name would not find whose it is
    store.take("qwk", &qwk::open(&bare(&[PLAIN])).unwrap(), None).unwrap();
    let to = |name: &str| LetterRow { to: name.into(), ..letter(area(&store, "E-mail"), "Hello") };
    let (long, address) = (to("Alexandra Montgomery-Smythe"), to("alexandra.montgomery@mail.example"));
    assert!(store.keep(&long, NOW).unwrap_err().0.contains("up to 25"));
    assert!(store.keep(&address, NOW).is_ok());
    assert!(store.keep(&LetterRow { kind: "reply".into(), ..long }, NOW).is_ok());
}

trait Text {
    fn unwrap_err_text(self) -> String;
}

impl<T> Text for nocarrier_core::Result<T> {
    fn unwrap_err_text(self) -> String {
        self.err().expect("it worked").0
    }
}

#[test]
fn letters_stay_until_they_were_sent() {
    let mut store = filled();
    let general = area(&store, "General");
    let one = store.keep(&letter(general, "One"), NOW).unwrap();
    let first = store.pack(1).unwrap();
    assert_eq!((&first.letters[..], &first.name[..]), (&[one][..], "OLDMILL.REP"));
    assert!(store.replies_file(1).is_err());
    store.saved(1, &first.letters, "somewhere/OLDMILL.REP", NOW).unwrap();
    assert_eq!(store.replies_file(1).unwrap(), "somewhere/OLDMILL.REP");
    assert!(store.replies_file(2).is_err());                                    // each board has its own
    let kept = |store: &Store, id: i64| store.letters().unwrap().into_iter().find(|l| l.id == id).unwrap();
    assert_eq!((&kept(&store, one).saved[..], &kept(&store, one).state[..]), (NOW, "outbox"));
    let two = store.keep(&letter(general, "Two"), NOW).unwrap();
    assert_eq!(store.pack(1).unwrap().letters, [one, two]);                 // nobody said the first was sent
    const LATER: &str = "2026-12-30 08:00";
    store.keep(&LetterRow { id: one, ..letter(general, "One") }, LATER).unwrap();                         // opened, and nothing changed
    assert_eq!((&kept(&store, one).saved[..], &kept(&store, one).changed[..]), (NOW, NOW));
    store.keep(&LetterRow { id: one, ..letter(general, "One, changed") }, LATER).unwrap();
    assert_eq!((&kept(&store, one).saved[..], &kept(&store, one).changed[..]), ("", LATER));              // the file that was saved has the old one
    assert_eq!(store.sent(&[one]).unwrap(), 0);
    assert_eq!(store.pack(1).unwrap().letters, [one, two]);
    store.saved(1, &[one], "OLDMILL.REP", LATER).unwrap();
    assert_eq!(store.sent(&[one]).unwrap(), 1);
    assert_eq!(store.pack(1).unwrap().letters, [two]);
    assert!(store.keep(&LetterRow { id: one, ..letter(general, "Too late") }, NOW).unwrap_err().0.contains("has been sent"));
    store.unsent(&[one]).unwrap();
    assert_eq!(store.pack(1).unwrap().letters, [one, two]);
    assert_eq!(kept(&store, one).changed, LATER);                               // Reframe knows a letter it has by this
    store.drop_letters(&[one]).unwrap();
    assert_eq!(store.pack(1).unwrap().letters, [two]);
}

#[test]
fn a_second_packet_from_a_board_with_many_areas() {
    let names: Vec<String> = (0..20_000).map(|n| format!("Area number {n}")).collect();
    let areas: Vec<(u32, &str)> = names.iter().enumerate().map(|(n, name)| (n as u32, &name[..])).collect();
    let packet = qwk::open(&zip(&[("CONTROL.DAT", &control("BIG", &areas)), ("MESSAGES.DAT", &messages(&[PLAIN]))])).unwrap();
    let mut store = Store::in_memory().unwrap();
    store.take("qwk", &packet, None).unwrap();
    let started = std::time::Instant::now();
    assert_eq!(store.take("qwk", &packet, None).unwrap().had, 1);
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}

#[test]
fn a_begun_answer_is_not_an_answer() {
    let mut store = filled();
    let id = store.messages(area(&store, "General")).unwrap()[0].id;
    let mut answer = store.answer(id, false).unwrap();
    answer.body.push_str("Yes.");
    answer.id = store.keep(&answer, NOW).unwrap();
    assert!(!store.message(id).unwrap().answered);
    store.keep(&LetterRow { state: "outbox".into(), ..answer }, NOW).unwrap();
    assert!(store.message(id).unwrap().answered);
}

#[test]
fn what_is_deleted_stays_away() {
    let mut store = filled();
    let (general, mail) = (area(&store, "General"), area(&store, "Private mail"));
    let rows = store.messages(general).unwrap();
    let mut answer = store.answer(rows[0].id, false).unwrap();
    answer.id = store.keep(&answer, NOW).unwrap();
    assert_eq!(store.delete(&[rows[0].id, store.messages(mail).unwrap()[0].id, 9999]).unwrap(), 2);
    assert_eq!(store.messages(general).unwrap().iter().map(|m| (m.id, m.parent)).collect::<Vec<_>>(), [(rows[1].id, None), (rows[2].id, None)]);
    assert_eq!(found(&store, "two"), [""; 0]);
    assert_eq!(store.delete(&[rows[0].id]).unwrap(), 0);
    let again = store.take("qwk", &reframe(), None).unwrap();
    assert_eq!((again.new, again.had), (0, 5));
    assert_eq!(store.messages(general).unwrap().len(), 2);
    // an answer that was begun still says what it answers, unless it goes somewhere else
    let kept = store.letters().unwrap().remove(0);
    assert_eq!((kept.answers, &kept.kind[..]), (None, "reply"));
    let board = store.boards().unwrap()[0].id;
    store.keep(&LetterRow { body: "Yes.".into(), state: "outbox".into(), ..answer }, NOW).unwrap();
    let block = |store: &Store| unzip(&store.pack(board).unwrap().data).1[128..].to_vec();
    assert_eq!(&block(&store)[108..116], b"102     ");
    store.keep(&LetterRow { body: "Yes.".into(), state: "outbox".into(), area: area(&store, "Far away"), ..kept }, NOW).unwrap();
    assert_eq!(&block(&store)[108..116], b"        ");
    // back where the message was, and as private mail, the number is right again
    let kept = store.letters().unwrap().remove(0);
    let (to, body, state) = ("Wren".to_string(), "Yes.".to_string(), "outbox".to_string());
    store.keep(&LetterRow { to: to.clone(), body: body.clone(), state: state.clone(), private: true, area: mail, ..store.letters().unwrap().remove(0) }, NOW).unwrap();
    assert_eq!(&block(&store)[108..116], b"102     ");
    store.keep(&LetterRow { to, body, state, private: false, area: general, ..kept }, NOW).unwrap();
    assert_eq!(&block(&store)[108..116], b"102     ");
}

#[test]
fn an_answer_can_be_kept_when_its_message_was_deleted_meanwhile() {
    let mut store = filled();
    let id = store.messages(area(&store, "General")).unwrap()[0].id;
    let answer = store.answer(id, false).unwrap();
    store.delete(&[id]).unwrap();
    store.keep(&LetterRow { body: "Yes.".into(), state: "outbox".into(), ..answer }, NOW).unwrap();
    let board = store.boards().unwrap()[0].id;
    assert_eq!(&unzip(&store.pack(board).unwrap().data).1[128 + 108..128 + 116], b"102     ");
}

#[test]
fn the_number_of_a_deleted_message_is_not_used_again() {
    let mut store = Store::in_memory().unwrap();
    store.take("qwk", &qwk::open(&bare(&[PLAIN])).unwrap(), None).unwrap();
    let hi = |store: &Store| store.search(&Search { words: "hi".into(), ..Default::default() }).unwrap().rows.iter().map(|m| m.id).collect::<Vec<_>>();
    let was = hi(&store);
    store.delete(&was).unwrap();
    store.take("qwk", &qwk::open(&bare(&[PLAIN, Raw { number: "77", ..PLAIN }])).unwrap(), None).unwrap();
    let next = hi(&store);
    assert!(next.len() == 1 && next[0] > was[0]);
    // nor that of one whose board was removed
    store.forget(store.boards().unwrap()[0].id).unwrap();
    store.take("qwk", &qwk::open(&bare(&[PLAIN])).unwrap(), None).unwrap();
    assert!(hi(&store)[0] > next[0]);
}

#[test]
fn many_are_deleted_at_once_and_wiped() {
    let folder = std::env::temp_dir().join(format!("nocarrier-wiped-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("messages.sqlite3");
    let numbers: Vec<String> = (1..=5_000).map(|n| n.to_string()).collect();
    let all: Vec<Raw> = numbers.iter().map(|number| Raw { number, text: b"hi, the word is zanzibar crossing", ..PLAIN }).collect();
    let mut store = Store::open(&file).unwrap();
    store.keep_to(&ALL).unwrap();
    store.take("qwk", &qwk::open(&bare(&all)).unwrap(), None).unwrap();
    let area = store.boards().unwrap()[0].areas.iter().find(|a| a.total > 0).unwrap().id;
    let ids: Vec<i64> = store.messages(area).unwrap().iter().map(|m| m.id).collect();
    let started = std::time::Instant::now();
    store.star(&ids, true).unwrap();
    store.mark(&ids, true).unwrap();
    assert_eq!(store.delete(&ids).unwrap(), 5_000);
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    drop(store);
    let left = std::fs::read(&file).unwrap();
    assert!(!left.windows(17).any(|w| w == b"zanzibar crossing"));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn an_area_still_takes_private_mail_when_the_last_is_deleted() {
    let mut store = Store::in_memory().unwrap();
    store.take("qwk", &qwk::open(&bare(&[Raw { status: b'*', ..PLAIN }])).unwrap(), None).unwrap();
    let (id, area) = { let row = &store.search(&Search { words: "hi".into(), ..Default::default() }).unwrap().rows[0]; (row.id, row.area) };
    let posts = |store: &Store| store.boards().unwrap()[0].areas.iter().find(|a| a.id == area).unwrap().posts.clone();
    let was = posts(&store);
    store.delete(&[id]).unwrap();
    assert_eq!((was, posts(&store)), ("either".into(), "either".into()));
}

/// Makes of a store what version 2 had.
const TO_SECOND: &str = "
PRAGMA foreign_keys = OFF;
ALTER TABLE boards DROP COLUMN post; ALTER TABLE boards DROP COLUMN address; ALTER TABLE boards DROP COLUMN account; ALTER TABLE boards DROP COLUMN called;
ALTER TABLE boards DROP COLUMN login; ALTER TABLE boards DROP COLUMN cert; ALTER TABLE boards DROP COLUMN implicit; ALTER TABLE boards DROP COLUMN active; ALTER TABLE boards DROP COLUMN whole; DROP TABLE landed;
CREATE TABLE old (
    id INTEGER PRIMARY KEY, way TEXT NOT NULL, code TEXT NOT NULL, name TEXT NOT NULL, location TEXT NOT NULL, sysop TEXT NOT NULL,
    member TEXT NOT NULL, long_names INTEGER NOT NULL, replies TEXT NOT NULL DEFAULT '', UNIQUE (way, code));
INSERT INTO old SELECT * FROM boards; DROP TABLE boards; ALTER TABLE old RENAME TO boards; DROP TABLE signs;
ALTER TABLE areas DROP COLUMN path; ALTER TABLE areas DROP COLUMN place; ALTER TABLE areas DROP COLUMN web; ALTER TABLE letters DROP COLUMN kind; ALTER TABLE letters DROP COLUMN tried; ALTER TABLE letters DROP COLUMN why; ALTER TABLE pages DROP COLUMN gone; ALTER TABLE pages DROP COLUMN place; PRAGMA user_version = 2;";

#[test]
fn nothing_is_lost_when_two_boards_may_have_one_name() {
    let folder = std::env::temp_dir().join(format!("nocarrier-second-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("messages.sqlite3");
    let page = Page { name: "NEWS".into(), title: "News".into(), body: "Hi".into() };
    let packet = nocarrier_core::Delivery { pages: vec![page], ..reframe() };
    let mut old = Store::open(&file).unwrap();
    old.take("qwk", &packet, None).unwrap();
    let rows = old.messages(area(&old, "General")).unwrap();
    old.take("qwk", &qwk::open(&bare(&[PLAIN])).unwrap(), None).unwrap();
    old.star(&[rows[1].id], true).unwrap();
    old.mark(&[rows[2].id], true).unwrap();
    old.delete(&[rows[0].id]).unwrap();
    let answer = old.answer(rows[1].id, false).unwrap();
    let one = old.keep(&LetterRow { state: "outbox".into(), ..answer }, NOW).unwrap();
    old.keep(&LetterRow { state: "draft".into(), ..letter(rows[1].area, "Begun") }, NOW).unwrap();
    old.saved(1, &[one], "somewhere/OLDMILL.REP", NOW).unwrap();
    old.page(1).unwrap();
    old.set("signature", "Ann").unwrap();
    let all = |store: &Store| {
        let lists: Vec<_> = store.boards().unwrap().iter().flat_map(|b| &b.areas).map(|a| store.messages(a.id).unwrap()).collect();
        format!("{:?} {lists:?} {:?} {:?} {:?} {:?}", store.boards().unwrap(), store.letters().unwrap(), store.replies_file(1), store.setting("signature"), found(store, "bob"))
    };
    let was = all(&old);
    assert!(was.contains("starred: true") && was.contains("Begun"));
    drop(old);
    rusqlite::Connection::open(&file).unwrap().execute_batch(TO_SECOND).unwrap();
    let mut store = Store::open(&file).unwrap();
    assert_eq!(all(&store), was);
    let again = store.take("qwk", &packet, None).unwrap();                      // it knows the board, and what was deleted
    assert_eq!((again.board, again.new, again.had), (1, 0, 6));
    // what belongs to a board still goes with it, and only that
    store.forget(1).unwrap();
    assert!(store.letters().unwrap().is_empty() && store.boards().unwrap().len() == 1 && found(&store, "hi there") == ["Hello"]);
    drop(store);
    let db = rusqlite::Connection::open(&file).unwrap();
    assert!(!db.prepare("PRAGMA foreign_key_check").unwrap().exists([]).unwrap());
    let left: i64 = db.query_row("SELECT (SELECT COUNT(*) FROM areas WHERE board = 1) + (SELECT COUNT(*) FROM signs WHERE board = 1) + (SELECT COUNT(*) FROM gone)", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0);
    drop(db);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn two_boards_with_one_short_name() {
    let mut store = filled();
    let mut other = reframe();
    (other.board.name, other.board.sysop) = ("Mill Road".into(), "Hatter".into());
    assert_eq!((store.alike("qwk", &reframe().board).unwrap(), store.alike("qwk", &other.board).unwrap()), (vec![], vec![1]));
    let why = store.take("qwk", &other, None).unwrap_err().0;
    assert!(why.contains("same board") && store.boards().unwrap().len() == 1);
    let second = store.take("qwk", &other, Some(Whose::Another)).unwrap();
    assert_eq!((second.board, second.new, second.had), (2, 7, 0));
    // both are known from then on, in any case of letters, and stay apart
    other.board.name = " MILL ROAD".into();
    assert_eq!((store.take("qwk", &other, None).unwrap().board, store.take("qwk", &reframe(), None).unwrap().board), (2, 1));
    assert_eq!(store.boards().unwrap().iter().map(|b| b.id).collect::<Vec<_>>(), [2, 1]);
    // each has its own outbox, whoever the member is there
    let general = store.boards().unwrap()[0].areas[1].id;
    store.keep(&letter(general, "To the second"), NOW).unwrap();
    assert!(store.pack(1).is_err() && store.pack(2).is_ok());
    // a third packet is like both. It is the first one, which has a new SysOp
    let mut third = reframe();
    third.board.sysop = "Heron".into();
    assert_eq!(store.alike("qwk", &third.board).unwrap(), [1, 2]);
    assert!(store.take("qwk", &third, Some(Whose::Same(9))).unwrap_err().0.contains("not here"));
    assert_eq!(store.take("qwk", &third, Some(Whose::Same(1))).unwrap().had, 7);
    assert_eq!(store.boards().unwrap()[1].sysop, "Heron");
    assert!(store.alike("qwk", &third.board).unwrap().is_empty() && store.alike("qwk", &reframe().board).unwrap().is_empty());
    // what was said goes with the board
    store.forget(2).unwrap();
    assert_eq!(store.alike("qwk", &other.board).unwrap(), [1]);
}

#[test]
fn the_window_is_asked_whose_a_packet_is() {
    let mut store = filled();
    let mut other = reframe();
    other.board.name = "Mill Road".into();
    let (first, second) = (calls::came(&mut store, "A.QWK", other.clone()), calls::came(&mut store, "B.QWK", other.clone()));
    assert_eq!((&first["file"], &first["unsure"]["alike"], &first["unsure"]["board"]["name"]), (&json!("A.QWK"), &json!([1]), &json!("Mill Road")));
    let held = |came: &serde_json::Value| came["unsure"]["held"].as_i64().unwrap();
    assert_ne!(held(&first), held(&second));
    let mut settle = |held: i64, whose| calls::call(&mut store, "settle", json!({ "held": held, "whose": whose }));
    let again = settle(held(&first), json!(null)).unwrap();                     // nothing was said yet: it asks still
    assert_eq!(settle(held(&again), json!("another")).unwrap()["taken"]["new"], 7);
    assert_eq!(settle(held(&second), json!(null)).unwrap()["taken"]["had"], 7);        // that told whose this one is
    assert!(settle(held(&second), json!(null)).unwrap_err().0.contains("not waiting"));
    other.board.sysop = "Heron".into();
    let third = calls::came(&mut store, "C.QWK", other);
    calls::call(&mut store, "refuse", json!({ "id": held(&third) })).unwrap();
    assert!(calls::call(&mut store, "settle", json!({ "held": held(&third), "whose": { "same": 1 } })).is_err());
    assert_eq!(store.boards().unwrap().len(), 2);
}

#[test]
fn a_store_from_before_gets_what_is_new() {
    let folder = std::env::temp_dir().join(format!("nocarrier-old-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("messages.sqlite3");
    let mut old = Store::open(&file).unwrap();
    old.take("qwk", &reframe(), None).unwrap();
    let id = old.messages(area(&old, "General")).unwrap()[0].id;
    let answer = old.answer(id, false).unwrap();
    old.keep(&answer, NOW).unwrap();
    let on = old.forward(id).unwrap();
    old.keep(&on, NOW).unwrap();
    old.keep(&letter(on.area, "Begun"), NOW).unwrap();
    drop(old);
    rusqlite::Connection::open(&file).unwrap().execute_batch(&format!("{TO_SECOND} DROP TABLE gone; ALTER TABLE letters DROP COLUMN answered; PRAGMA user_version = 1;")).unwrap();
    let mut store = Store::open(&file).unwrap();
    assert_eq!(store.letters().unwrap().iter().map(|l| &l.kind[..]).collect::<Vec<_>>(), ["new", "forward", "reply"]);
    store.drop_letters(&[2, 3]).unwrap();
    assert_eq!((store.delete(&[id]).unwrap(), store.take("qwk", &reframe(), None).unwrap().new), (1, 0));
    // what was begun before the change still knows what it answers
    store.keep(&LetterRow { body: "Yes.".into(), state: "outbox".into(), ..store.letters().unwrap().remove(0) }, NOW).unwrap();
    let board = store.boards().unwrap()[0].id;
    assert_eq!(&unzip(&store.pack(board).unwrap().data).1[128 + 108..128 + 116], b"102     ");
    drop(store);
    assert_eq!(Store::open(&file).unwrap().boards().unwrap()[0].areas[1].total, 2);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn it_is_all_there_the_next_time() {
    let folder = std::env::temp_dir().join(format!("nocarrier-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("messages.sqlite3");
    {
        let mut store = Store::open(&file).unwrap();
        store.take("qwk", &reframe(), None).unwrap();
        store.set("look", "dark").unwrap();
        store.set("look", "light").unwrap();
    }
    let store = Store::open(&file).unwrap();
    assert_eq!((store.boards().unwrap()[0].areas[1].total, store.setting("look").unwrap().as_deref(), store.setting("none").unwrap()), (3, Some("light"), None));
    assert_eq!(found(&store, "cafe").len(), 1);
    drop(store);
    rusqlite::Connection::open(&file).unwrap().pragma_update(None, "user_version", 99).unwrap();
    assert!(Store::open(&file).err().unwrap().0.contains("newer NoCarrier"));
    std::fs::write(&file, b"this is no database at all, though it has some length to it").unwrap();
    assert!(Store::open(&file).err().unwrap().0.contains("could not be used"));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A packet with these areas and, unless it is empty, this tree of them.
fn treed(areas: &[(u32, &str)], tree: &[u8]) -> nocarrier_core::Delivery {
    let (control, messages) = (control("ELSEWHER", areas), messages(&[PLAIN]));
    let mut files = vec![("CONTROL.DAT", &control[..]), ("MESSAGES.DAT", &messages[..])];
    if !tree.is_empty() {
        files.push(("AREATREE.DAT", tree));
    }
    qwk::open(&zip(&files)).unwrap()
}

fn paths(store: &Store) -> Vec<String> {
    store.boards().unwrap()[0].areas.iter().map(|a| format!("{}={}", a.name, a.path.join("/"))).collect()
}

const TWO: [(u32, &str); 5] = [(0, "E-mail"), (1, "General"), (2, "Fido / AMIGA"), (3, "Old / AMIGA"), (4, "Late")];

#[test]
fn areas_stand_as_in_the_boards_tree() {
    let mut store = Store::in_memory().unwrap();
    let tree = "3\tOld\tFido\tAMIGA\r\n2\tFido\tAMIGA\r\n1\tCaf\u{e9}\r\n";
    store.take("qwk", &treed(&TWO, tree.as_bytes()), None).unwrap();
    let whole = ["E-mail=", "Old / AMIGA=Old/Fido/AMIGA", "Fido / AMIGA=Fido/AMIGA", "General=Caf\u{e9}", "Late="];
    assert_eq!(paths(&store), whole);
    // an area the next packet leaves out stays where it was
    store.take("qwk", &treed(&TWO[..3], b"2\tFido\tAMIGA\r\n1\tCaf\xc3\xa9\r\n"), None).unwrap();
    assert_eq!(store.boards().unwrap()[0].areas.iter().find(|a| a.name == "Old / AMIGA").unwrap().path, ["Old", "Fido", "AMIGA"]);
    // and with no tree none has one, in the packet or not
    store.take("qwk", &treed(&TWO[..3], b""), None).unwrap();
    assert_eq!(paths(&store), ["E-mail=", "General=", "Fido / AMIGA=", "Old / AMIGA=", "Late="]);
}

#[test]
fn a_tree_that_makes_no_sense_is_left_alone() {
    let deep = format!("1{}", "\tx".repeat(3000));
    for tree in [&b"\xff\xfe1\tGeneral"[..], b"VERSION\t2\r\n;1\tGeneral\r\n", b"1\r\n2\t\r\n3\tOld\t\tAMIGA\r\n99\tNowhere\r\n70000\tFar\r\n-1\tLess", deep.as_bytes()] {
        assert!(treed(&TWO, tree).areas.iter().all(|a| a.path.is_empty()));
    }
    let twice = treed(&TWO, b"NEW\tline\r\n1\tHere\r\n1\tThere\r\n2\tA\x1b[31m\x07B");
    assert_eq!((&twice.areas[1].path[..], &twice.areas[2].path[..]), (&["Here".to_string()][..], &["A[31mB".to_string()][..]));
}

#[test]
fn areas_and_messages_have_their_page_on_the_web() {
    let mut store = Store::in_memory().unwrap();
    let tree = b"1\tGeneral\r\nWEB\t1\thttps://b.example/messages/general\r\nWEB\t2\tjavascript:alert(1)\r\nWEB\t3\thttps://b.example/a b\r\nPOST\thttps://b.example/message/{id}\r\nPOST\tfile:///{id}\r\n";
    store.take("qwk", &treed(&TWO, tree), None).unwrap();
    let webs = |store: &Store| store.boards().unwrap()[0].areas.iter().map(|a| a.web.clone()).filter(|w| !w.is_empty()).collect::<Vec<_>>();
    assert_eq!(webs(&store), ["https://b.example/messages/general"]);
    let id = store.messages(area(&store, "General")).unwrap()[0].id;
    assert_eq!(store.message(id).unwrap().web, "https://b.example/message/1");
    // private mail has none, nor has a message without a proper number
    let mut packet = treed(&TWO, tree);
    let one = packet.messages.remove(0);
    let like = |code: &str, area: &str, private| nocarrier_core::Message { code: code.into(), area: area.into(), private, ..one.clone() };
    packet.messages = vec![like("71", "0", false), like("72", "1", true), like("7x", "1", false), like("", "1", false), like("73", "1", false)];
    store.take("qwk", &packet, None).unwrap();
    let ids: Vec<i64> = store.boards().unwrap()[0].areas.iter().flat_map(|a| store.messages(a.id).unwrap()).map(|m| m.id).filter(|m| *m != id).collect();
    let mut found: Vec<String> = ids.iter().map(|id| store.message(*id).unwrap().web).filter(|w| !w.is_empty()).collect();
    assert_eq!((ids.len(), found.pop().unwrap(), found.len()), (5, "https://b.example/message/73".to_string(), 0));
    store.take("qwk", &treed(&TWO, b""), None).unwrap();                       // the board says no more where it is
    assert_eq!((webs(&store).len(), &store.message(id).unwrap().web[..]), (0, ""));
}
