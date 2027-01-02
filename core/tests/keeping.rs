//! How much mail is kept: the newest of each area, what came last, or all.

#[path = "../examples/made_up/mod.rs"]
mod made_up;

use made_up::{Fault, MadeUp, Post, CODE, KEY};
use nocarrier_core::line::{self, Shared};
use nocarrier_core::store::{Keep, Keeping, LetterRow, Search, Store, Way};
use nocarrier_core::{calls, Area, Board, Delivery, Message, Posts, Result};
use serde_json::json;
use std::cell::RefCell;

const NOW: &str = "2027-01-02 12:00";

fn limits(most: u32, days: u32) -> Keeping {
    Keeping { keep: Keep::Limits, most, days }
}

const LAST: Keeping = Keeping { keep: Keep::Last, most: 0, days: 0 };
const ALL: Keeping = Keeping { keep: Keep::All, most: 0, days: 0 };

/// A message with this number, written that many minutes into 2099: never too old.
fn message(number: usize, area: &str) -> Message {
    let written = format!("2099-01-{:02} {:02}:{:02}", 1 + number / 1440, number / 60 % 24, number % 60);
    Message { area: area.into(), code: number.to_string(), from: "Bob".into(), to: "All".into(), subject: format!("Number {number}"), written, body: format!("This is {number}"), ..Default::default() }
}

fn packet(messages: Vec<Message>) -> Delivery {
    let area = |code: &str, name: &str, posts| Area { code: code.into(), name: name.into(), posts, writes: true, answers: true, ..Default::default() };
    Delivery {
        board: Board { code: "MILL".into(), name: "The Mill".into(), member: "Ann".into(), sysop: "Sue".into(), ..Default::default() },
        areas: vec![area("0", "Mail", Posts::Private), area("1", "General", Posts::Public), area("2", "Quiet", Posts::Public)],
        messages,
        ..Default::default()
    }
}

fn many(numbers: std::ops::Range<usize>, area: &str) -> Delivery {
    packet(numbers.map(|n| message(n, area)).collect())
}

fn store(keeping: Keeping) -> Store {
    let mut store = Store::in_memory().unwrap();
    store.keep_to(&keeping).unwrap();
    store
}

/// Opens one packet by hand.
fn open(store: &mut Store, packet: &Delivery) -> (usize, usize, usize) {
    store.opening().unwrap();
    let taken = store.take("qwk", packet, None).unwrap();
    (taken.new, taken.had, taken.cleared)
}

/// The numbers of the messages in each area, in order.
fn here(store: &Store) -> Vec<Vec<usize>> {
    let areas = store.boards().unwrap().remove(0).areas;
    areas.iter().map(|a| store.messages(a.id).unwrap().iter().map(|m| m.subject[7..].parse().unwrap()).collect()).collect()
}

fn id(store: &Store, number: usize) -> i64 {
    let words = format!("\"Number {number}\"");
    store.search(&Search { words, ..Default::default() }).unwrap().rows.iter().find(|m| m.subject == format!("Number {number}")).unwrap().id
}

#[test]
fn a_new_store_keeps_the_newest_500_of_each_area() {
    let mut store = Store::in_memory().unwrap();
    assert_eq!(store.keeping().unwrap(), Some(limits(500, 0)));
    open(&mut store, &many(5000..5003, "2"));
    assert_eq!(open(&mut store, &many(0..620, "1")), (500, 0, 120));
    assert_eq!(here(&store), [vec![], (120..620).collect(), vec![5000, 5001, 5002]]);
    // the newest push out the oldest, whatever order they come in, and read or not
    assert_eq!(open(&mut store, &many(620..630, "1")), (10, 0, 10));
    assert_eq!(here(&store)[1], (130..630).collect::<Vec<_>>());
    // the search has none of those that went
    assert!(store.search(&Search { words: "\"Number 125\"".into(), ..Default::default() }).unwrap().rows.is_empty());
}

#[test]
fn what_was_cleared_stays_out_until_there_is_room() {
    let mut store = store(limits(5, 0));
    open(&mut store, &many(0..10, "1"));
    assert_eq!((open(&mut store, &many(0..10, "1")), here(&store)[1].clone()), ((0, 5, 5), vec![5, 6, 7, 8, 9]));
    let gone = id(&store, 9);
    store.delete(&[gone]).unwrap();
    store.keep_to(&ALL).unwrap();
    assert_eq!(open(&mut store, &many(0..10, "1")), (5, 4, 0));                   // an old packet can be read again, but for what the member deleted
    assert_eq!(here(&store)[1], (0..9).collect::<Vec<_>>());
    assert!(store.messages(2).unwrap().iter().all(|m| m.id != gone));
}

#[test]
fn starred_private_and_answered_ones_stay() {
    let mut store = store(ALL);
    let private = Message { private: true, ..message(1, "2") };
    open(&mut store, &packet([vec![private], (2..5).map(|n| message(n, "0")).collect(), (10..20).map(|n| message(n, "1")).collect()].concat()));
    let (starred, answered) = (id(&store, 10), id(&store, 11));
    store.star(&[starred], true).unwrap();
    let letter = LetterRow { body: "Yes.".into(), state: "outbox".into(), ..store.answer(answered, false).unwrap() };
    let letter = store.keep(&letter, NOW).unwrap();
    for (limits, left) in [(limits(3, 0), vec![10, 11, 17, 18, 19]), (limits(1, 0), vec![10, 11, 19])] {
        let (told, before) = (store.over(&limits).unwrap(), here(&store).concat().len());
        assert_eq!((store.keep_to(&limits).unwrap(), before - here(&store).concat().len()), (told, told));
        assert_eq!(here(&store), [vec![2, 3, 4], left, vec![1]]);
    }
    // the letter still says which one it answers, and once it is sent that one is as any other
    assert_eq!(store.letters().unwrap()[0].answers, Some(answered));
    let board = store.boards().unwrap()[0].id;
    let packed = store.pack(board).unwrap();
    store.saved(board, &packed.letters, "MILL.REP", NOW).unwrap();
    store.sent(&[letter]).unwrap();
    assert_eq!((store.keep_to(&limits(1, 0)).unwrap(), here(&store)[1].clone()), (1, vec![10, 19]));
}

#[test]
fn days_count_by_when_it_was_written() {
    let mut store = store(limits(0, 30));
    let dated = |number, written: &str| Message { written: written.into(), ..message(number, "1") };
    assert_eq!(open(&mut store, &packet(vec![dated(1, "2026-01-01 10:00"), dated(2, ""), message(3, "1")])), (2, 0, 1));
    assert_eq!(here(&store)[1], [2, 3]);
    // with no limit at all nothing goes
    store.keep_to(&limits(0, 0)).unwrap();
    assert_eq!(open(&mut store, &packet(vec![dated(1, "2026-01-01 10:00")])), (1, 0, 0));
    assert_eq!((store.over(&limits(0, 30)).unwrap(), store.over(&limits(2, 0)).unwrap(), store.over(&limits(0, 36500)).unwrap()), (1, 1, 0));
}

#[test]
fn who_had_it_before_is_asked_first() {
    let mut store = store(ALL);
    store.set("keeping", "").unwrap();
    assert_eq!(store.keeping().unwrap(), None);
    assert_eq!(open(&mut store, &many(0..600, "1")), (600, 0, 0));
    let said = calls::call(&mut store, "start", json!({})).unwrap();
    assert!(said["keeping"].is_null());
    let first = json!({ "keep": "limits", "most": 500, "days": 0 });
    assert_eq!(calls::call(&mut store, "over", first.clone()).unwrap(), 100);
    assert_eq!(here(&store)[1].len(), 600);                                      // asking clears nothing
    assert_eq!(calls::call(&mut store, "keep_to", first.clone()).unwrap(), 100);
    assert_eq!(calls::call(&mut store, "start", json!({})).unwrap()["keeping"], first);
    for odd in [json!({ "keep": "none", "most": 1, "days": 0 }), json!({ "keep": "limits", "most": -1, "days": 0 }), json!({ "keep": "limits" })] {
        assert!(calls::call(&mut store, "keep_to", odd).is_err());
    }
    assert!(calls::call(&mut store, "set", json!({ "key": "keeping", "value": "" })).is_err());
    assert_eq!(here(&store)[1].len(), 500);
}

#[test]
fn the_last_packet_takes_the_place_of_the_one_before() {
    let mut store = store(LAST);
    let other = Delivery { board: Board { code: "OTHER".into(), name: "Another".into(), ..packet(vec![]).board }, ..many(90..92, "1") };
    open(&mut store, &other);
    open(&mut store, &packet(vec![message(1, "1"), message(2, "2"), message(3, "0")]));
    let board = |store: &Store| store.boards().unwrap().iter().map(|b| b.areas.iter().map(|a| a.total).sum::<i64>()).collect::<Vec<_>>();
    assert_eq!(board(&store), [2, 3]);
    assert_eq!(open(&mut store, &many(4..6, "1")), (2, 0, 2));                   // 1 and 2 went. 3 is private, and the other board has its own
    assert_eq!(board(&store), [2, 3]);
    assert_eq!(open(&mut store, &many(4..6, "1")), (0, 2, 0));                   // the same one again, and one with nothing in it
    assert_eq!(open(&mut store, &packet(vec![])), (0, 0, 0));
    assert_eq!(open(&mut store, &many(5..8, "1")), (2, 1, 1));                   // 5 is in this one too
    assert_eq!(open(&mut store, &many(1..3, "1")), (2, 0, 3));                   // an old packet can be opened again
    // two that are opened together are one
    store.opening().unwrap();
    for n in [20, 30] {
        store.take("qwk", &many(n..n + 2, "1"), None).unwrap();
    }
    assert_eq!(store.messages(id_of(&store, "The Mill", "General")).unwrap().len(), 4);
}

fn id_of(store: &Store, board: &str, area: &str) -> i64 {
    store.boards().unwrap().iter().find(|b| b.name == board).unwrap().areas.iter().find(|a| a.name == area).unwrap().id
}

struct Mail(RefCell<Store>);

impl Shared for Mail {
    fn with<T>(&self, work: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
        work(&mut self.0.borrow_mut())
    }
}

#[test]
fn a_call_in_several_packets_is_one_and_so_is_one_that_broke() {
    let post = |number| Post { number, area: 1, from: "Rosa Quay", to: "All", subject: "Low water", body: "It is low.", read: false };
    let board = MadeUp::new([vec![post(1)], vec![post(2)], vec![post(3)], vec![post(4)]]);
    let given = line::given(&format!("https://canal.example/mailer#{CODE}")).unwrap();
    let who = line::look(&board, &given).unwrap();
    line::connect(&board, &given, "a computer").unwrap();
    let mail = Mail(RefCell::new(store(LAST)));
    mail.0.borrow_mut().connect(&who.board(), &Way { address: given.address, account: "ann".into(), ..Default::default() }, None).unwrap();
    let call = || line::call(&board, &mail, 1, KEY, NOW, &|_| ()).unwrap();
    let total = || mail.0.borrow().boards().unwrap()[0].areas.iter().map(|a| a.total).sum::<i64>();

    board.next("/have", Fault::Mute);                                            // the first packet is here, and then the line breaks
    let broke = call();
    assert!(!broke.wrong.is_empty() && total() == 1, "{broke:?}");
    let rest = call();
    assert_eq!((&rest.wrong[..], rest.cleared, total()), ("", 0, 4), "{rest:?}");
    assert_eq!((call().cleared, total()), (0, 4));                               // nothing new, so nothing goes

    board.0.lock().unwrap().packets.push_back(vec![post(5)]);
    let next = call();
    assert_eq!((next.new, next.cleared, total()), (1, 4, 1), "{next:?}");
}

#[test]
fn a_store_of_this_version_opens_in_the_one_before_and_gets_smaller() {
    let folder = std::env::temp_dir().join(format!("nocarrier-keeping-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("messages.sqlite3");
    let size = || std::fs::metadata(&file).unwrap().len();
    let mut store = Store::open(&file).unwrap();
    store.keep_to(&ALL).unwrap();
    let long = |n| Message { body: format!("{n} {}", "All the long words of a message. ".repeat(60)), ..message(n, if n % 2 == 0 { "1" } else { "2" }) };
    open(&mut store, &packet((0..20_000).map(long).collect()));
    drop(store);
    let (full, mut store) = (size(), Store::open(&file).unwrap());
    let started = std::time::Instant::now();
    assert_eq!(store.over(&Keeping::FIRST).unwrap(), 19_000);
    let asked = started.elapsed();
    assert_eq!(store.keep_to(&Keeping::FIRST).unwrap(), 19_000);
    println!("{full} bytes, {asked:?} to count, {:?} with the clearing, {} left", started.elapsed(), size());
    assert!(started.elapsed().as_secs() < 20);
    assert!(size() * 5 < full, "{} of {full}", size());
    let started = std::time::Instant::now();
    open(&mut store, &packet((20_000..20_100).map(long).collect()));
    println!("{:?} for a packet of 100 after that", started.elapsed());
    assert_eq!(store.search(&Search { words: "20050".into(), ..Default::default() }).unwrap().rows.len(), 1);
    let highest = store.messages(2).unwrap().iter().chain(&store.messages(3).unwrap()).map(|m| m.id).max().unwrap();
    assert_eq!(highest, 20_100);
    drop(store);
    let version: i64 = rusqlite::Connection::open(&file).unwrap().pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
    assert_eq!(version, 10);                                                     // NoCarrier 0.3.4 reads it
    std::fs::remove_dir_all(&folder).unwrap();
}
