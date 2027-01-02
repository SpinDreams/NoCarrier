//! Everything the member has, in one SQLite file: boards, areas, messages, and what they have written themselves.

use crate::ansi::{draw, plain, Drawn};
use crate::charset::{changes, joined, Charset};
use crate::{qwk, text, thread, wrong, Board, Delivery, Error, Letter, Message, Posts, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;

/// What a search gives at most.
pub const MOST_FOUND: usize = 500;
/// Letters that go over a line at once, and bytes of them. Reframe takes 500 and 8 MB, but writes each by itself, and a slow disk needs its time.
const MOST_LETTERS: usize = 100;
const MOST_BYTES: usize = 6_000_000;

const TABLES: &str = "
CREATE TABLE boards (
    id INTEGER PRIMARY KEY, way TEXT NOT NULL, code TEXT NOT NULL, name TEXT NOT NULL, location TEXT NOT NULL, sysop TEXT NOT NULL,
    member TEXT NOT NULL, long_names INTEGER NOT NULL, replies TEXT NOT NULL DEFAULT '', UNIQUE (way, code));
CREATE TABLE areas (
    id INTEGER PRIMARY KEY, board INTEGER NOT NULL REFERENCES boards ON DELETE CASCADE, code TEXT NOT NULL, name TEXT NOT NULL,
    posts TEXT NOT NULL, writes INTEGER NOT NULL, answers INTEGER NOT NULL, latin INTEGER NOT NULL, UNIQUE (board, code));
CREATE TABLE messages (
    id INTEGER PRIMARY KEY, area INTEGER NOT NULL REFERENCES areas ON DELETE CASCADE, code TEXT NOT NULL, print INTEGER NOT NULL,
    sender TEXT NOT NULL, recipient TEXT NOT NULL, subject TEXT NOT NULL, written TEXT NOT NULL, reply_to TEXT NOT NULL,
    net_id TEXT NOT NULL, net_reply TEXT NOT NULL,
    private INTEGER NOT NULL, to_member INTEGER NOT NULL, read INTEGER NOT NULL DEFAULT 0, starred INTEGER NOT NULL DEFAULT 0, body TEXT NOT NULL,
    UNIQUE (area, code, print));
CREATE INDEX messages_read ON messages (area, read);
CREATE INDEX messages_mine ON messages (written, read) WHERE to_member;
CREATE INDEX messages_starred ON messages (written) WHERE starred;
CREATE INDEX messages_private ON messages (area) WHERE private;
CREATE VIRTUAL TABLE words USING fts5 (sender, recipient, subject, body, content='', contentless_delete=1, tokenize='unicode61 remove_diacritics 2');
CREATE TRIGGER messages_gone AFTER DELETE ON messages BEGIN DELETE FROM words WHERE rowid = old.id; END;
CREATE TABLE letters (
    id INTEGER PRIMARY KEY, area INTEGER NOT NULL REFERENCES areas ON DELETE CASCADE, answers INTEGER REFERENCES messages ON DELETE SET NULL,
    reply_to TEXT NOT NULL, recipient TEXT NOT NULL, subject TEXT NOT NULL, body TEXT NOT NULL, private INTEGER NOT NULL,
    state TEXT NOT NULL, changed TEXT NOT NULL, saved TEXT NOT NULL DEFAULT '');
CREATE INDEX letters_answers ON letters (answers);
CREATE TABLE pages (
    id INTEGER PRIMARY KEY, board INTEGER NOT NULL REFERENCES boards ON DELETE CASCADE, name TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL,
    read INTEGER NOT NULL DEFAULT 0, UNIQUE (board, name));
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

/// What version 2 added. `gone` is the messages the member deleted, so that a later packet with the same ones does not bring them
/// back. `answered` is the message a letter answers, also when that one is gone.
const SECOND: &str = "
CREATE TABLE gone (
    id INTEGER PRIMARY KEY, area INTEGER NOT NULL REFERENCES areas ON DELETE CASCADE, code TEXT NOT NULL, print INTEGER NOT NULL, private INTEGER NOT NULL,
    UNIQUE (area, code, print));
ALTER TABLE letters ADD COLUMN answered INTEGER;
UPDATE letters SET answered = answers;
";

/// What version 3 changed: two boards may have the same short name. SQLite can only take a rule off a table by making it anew.
/// `signs` is how each board has named itself, its SysOp and its member, so that the question whose a packet is comes once.
const THIRD: &str = "
CREATE TABLE boards_new (
    id INTEGER PRIMARY KEY, way TEXT NOT NULL, code TEXT NOT NULL, name TEXT NOT NULL, location TEXT NOT NULL, sysop TEXT NOT NULL,
    member TEXT NOT NULL, long_names INTEGER NOT NULL, replies TEXT NOT NULL DEFAULT '');
INSERT INTO boards_new SELECT id, way, code, name, location, sysop, member, long_names, replies FROM boards;
DROP TABLE boards;
ALTER TABLE boards_new RENAME TO boards;
CREATE TABLE signs (board INTEGER NOT NULL REFERENCES boards ON DELETE CASCADE, name TEXT NOT NULL, sysop TEXT NOT NULL, member TEXT NOT NULL);
CREATE INDEX signs_board ON signs (board);
INSERT INTO signs SELECT id, name, sysop, member FROM boards;
";

/// What version 4 added: a page the member deleted, whose text stays, to know a new one by, and its place in the packet.
const FOURTH: &str = "
ALTER TABLE pages ADD COLUMN gone INTEGER NOT NULL DEFAULT 0;
ALTER TABLE pages ADD COLUMN place INTEGER NOT NULL DEFAULT 0;
";

/// What version 5 added: what a letter began as, which says where it can go and to whom.
const FIFTH: &str = "
ALTER TABLE letters ADD COLUMN kind TEXT NOT NULL DEFAULT 'new';
UPDATE letters SET kind = 'reply' WHERE answered IS NOT NULL;
UPDATE letters SET kind = 'forward' WHERE kind = 'new' AND instr(body, '* Passed on from ');
";

/// What version 6 added: where an area is in its board's tree, as titles with tabs between, its place in the order of that, and
/// where areas and messages are on the web.
const SIXTH: &str = "
ALTER TABLE areas ADD COLUMN path TEXT NOT NULL DEFAULT '';
ALTER TABLE areas ADD COLUMN place INTEGER NOT NULL DEFAULT 0;
ALTER TABLE areas ADD COLUMN web TEXT NOT NULL DEFAULT '';
ALTER TABLE boards ADD COLUMN post TEXT NOT NULL DEFAULT '';
";

/// What version 7 added: the line to a board. `address` is where it answers (empty: no line, only packets), `account` what its key is
/// kept under in the computer's own store of passwords, and `called` when it was last called. For letters: `tried` is when it was
/// sent with no answer from the board yet, and `why` what the board said about it.
const SEVENTH: &str = "
ALTER TABLE boards ADD COLUMN address TEXT NOT NULL DEFAULT '';
ALTER TABLE boards ADD COLUMN account TEXT NOT NULL DEFAULT '';
ALTER TABLE boards ADD COLUMN called TEXT NOT NULL DEFAULT '';
ALTER TABLE letters ADD COLUMN tried TEXT NOT NULL DEFAULT '';
ALTER TABLE letters ADD COLUMN why TEXT NOT NULL DEFAULT '';
";

/// What version 8 added: a line by FTP, which has the member's name there, and the certificate the member said yes to where the board
/// made its own. `landed` is packets as they came over it, until all in them is in the other tables. The line under each letter is no
/// longer the member's to turn off.
const EIGHTH: &str = "
ALTER TABLE boards ADD COLUMN login TEXT NOT NULL DEFAULT '';
ALTER TABLE boards ADD COLUMN cert BLOB NOT NULL DEFAULT x'';
CREATE TABLE landed (id INTEGER PRIMARY KEY, board INTEGER NOT NULL REFERENCES boards ON DELETE CASCADE, data BLOB NOT NULL);
DELETE FROM settings WHERE key = 'tear';
";

/// What version 9 added, for a line by FTP: whether it is protected from its first word, and whether the board calls back for files.
const NINTH: &str = "
ALTER TABLE boards ADD COLUMN implicit INTEGER NOT NULL DEFAULT 0;
ALTER TABLE boards ADD COLUMN active INTEGER NOT NULL DEFAULT 0;
";

/// `whole`: a connected board has begun to send what was read there and what is the member's own (line.rs).
const TENTH: &str = "
ALTER TABLE boards ADD COLUMN whole INTEGER NOT NULL DEFAULT 0;
";

/// What brings a store from each version to the next.
const STEPS: [&str; 10] = [TABLES, SECOND, THIRD, FOURTH, FIFTH, SIXTH, SEVENTH, EIGHTH, NINTH, TENTH];

/// Whether a board has a line over the web, as Reframe has: that one takes and sends every letter there is.
const WEB: &str = "address LIKE 'http%'";

/// How much mail is kept. None chosen yet keeps all.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Keep {
    /// The newest `most` of each area, and none over `days` old.
    Limits,
    /// What came last from each board takes the place of what was there.
    Last,
    All,
}

/// The same for every board. 0 is no limit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Keeping {
    pub keep: Keep,
    pub most: u32,
    pub days: u32,
}

impl Keeping {
    pub const FIRST: Keeping = Keeping { keep: Keep::Limits, most: 500, days: 0 };
}

/// Messages `m` that may be cleared: not the starred or private ones, nor one that a letter still to go answers, which needs its number.
fn clearable() -> String {
    format!(
        "NOT m.starred AND NOT m.private AND m.area IN (SELECT a.id FROM areas a WHERE {} != 'private')
         AND m.id NOT IN (SELECT answered FROM letters WHERE state != 'sent' AND answered IS NOT NULL)",
        posts_of()
    )
}

/// The ids of what is over the limits: ?1 a board or null for all, ?2 the most in an area, ?3 the days. One without a date counts as new.
fn over_limits() -> String {
    format!(
        "SELECT m.id FROM messages m JOIN (SELECT m.id, row_number() OVER (PARTITION BY m.area ORDER BY m.written = '' DESC, m.written DESC, m.id DESC) AS place
         FROM messages m JOIN areas a ON a.id = m.area WHERE ?1 IS NULL OR a.board = ?1) p ON p.id = m.id
         WHERE ((?2 > 0 AND p.place > ?2) OR (?3 > 0 AND m.written != '' AND m.written < strftime('%Y-%m-%d %H:%M', 'now', 'localtime', '-' || ?3 || ' days')))
         AND {}",
        clearable()
    )
}

/// Takes off what is over the limits, of one board or of all. Unlike what the member deletes it leaves no mark: with other limits an old
/// packet can bring it again. Gives how many.
fn clear_over(db: &Connection, board: Option<i64>, limits: &Keeping) -> Result<usize> {
    if limits.keep != Keep::Limits {
        return Ok(0);
    }
    let last = last_message(db)?;
    let done = db.execute(&format!("DELETE FROM messages WHERE id IN ({})", over_limits()), params![board, limits.most, limits.days])?;
    never_again(db, last)?;
    Ok(done)
}

/// No message gets a number up to this one again.
fn never_again(db: &Connection, last: i64) -> Result<()> {
    db.execute("INSERT OR REPLACE INTO settings VALUES ('last_message', ?)", [last.to_string()])?;
    Ok(())
}

/// The setting that has where a call to a board began, until one has got all there is.
fn began(board: i64) -> String {
    format!("began {board}")
}

/// The database, the packets that wait for the member to say whose they are, and the last message there was before the packets that are
/// being opened now.
pub struct Store(Connection, pub(crate) Vec<Held>, i64);

/// A packet that waits: its short name is that of a board here, but it is not surely from that board.
pub(crate) struct Held {
    pub id: i64,
    pub way: &'static str,
    pub file: String,
    pub packet: Delivery,
}

/// Whose a packet is, as the member says it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Whose {
    /// From this board, that is here already.
    Same(i64),
    Another,
    /// It came over this board's own line. Never the window's to say.
    #[serde(skip)]
    Line(i64),
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error(format!("The message store could not be used: {e}"))
    }
}

/// What became of a packet.
#[derive(Debug, Serialize)]
pub struct Taken {
    pub board: i64,
    pub name: String,
    pub new: usize,
    /// Messages that came for the first time and were read on the board, or are the member's own.
    pub seen: usize,
    /// Messages that were here already. Ones the member has deleted are in none of these.
    pub had: usize,
    /// Older messages that went to make room, or for being too old.
    pub cleared: usize,
    pub damaged: bool,
    /// Letters that went back from the outbox to the drafts: the board no longer takes them where they were going.
    pub back: usize,
}

#[derive(Debug, Serialize)]
pub struct BoardRow {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub location: String,
    pub sysop: String,
    pub member: String,
    pub long_names: bool,
    /// Where it answers when NoCarrier calls it, or empty.
    pub address: String,
    /// By FTP: the member's name there, and how it is reached (ftp.rs, `Door`).
    pub login: String,
    pub implicit: bool,
    pub active: bool,
    /// When it was last called, or empty.
    pub called: String,
    pub areas: Vec<AreaRow>,
    pub pages: Vec<PageRow>,
}

/// Something from the board itself, such as its welcome screen.
#[derive(Debug, Serialize)]
pub struct PageRow {
    pub id: i64,
    pub title: String,
    pub read: bool,
}

#[derive(Debug, Serialize)]
pub struct AreaRow {
    pub id: i64,
    pub name: String,
    /// "private", "public" or "either".
    pub posts: String,
    pub writes: bool,
    /// The titles above it in the board's tree, then its own. Empty when the board did not say.
    pub path: Vec<String>,
    /// Its page on the board's web site, or empty.
    pub web: String,
    pub total: i64,
    pub unread: i64,
}

/// A message in a list. `parent` is the id of the one it answers, in an area's list.
#[derive(Debug, Serialize)]
pub struct MessageRow {
    pub id: i64,
    pub area: i64,
    pub from: String,
    pub to: String,
    pub subject: String,
    pub written: String,
    pub private: bool,
    pub to_member: bool,
    pub read: bool,
    pub starred: bool,
    pub parent: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Opened {
    #[serde(flatten)]
    pub row: MessageRow,
    pub drawn: Drawn,
    /// The member has written an answer to it, and not only begun one.
    pub answered: bool,
    /// Its page on the board's web site, or empty.
    pub web: String,
}

#[derive(Debug, Serialize)]
pub struct Found {
    pub rows: Vec<MessageRow>,
    /// There are more than the MOST_FOUND given.
    pub more: bool,
}

/// What waits outside the areas.
#[derive(Debug, PartialEq, Serialize)]
pub struct Counts {
    /// Messages to the member that they have not read.
    pub mine: i64,
}

/// Where to look for words. With `mine` or `starred` it can be without words, for all of those.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Search {
    pub words: String,
    pub board: Option<i64>,
    pub area: Option<i64>,
    /// Only messages to the member.
    pub mine: bool,
    pub starred: bool,
}

/// Something the member wrote, or is writing. id 0 is one not kept yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LetterRow {
    pub id: i64,
    /// What it began as: "new", "reply" or "forward". It stays that.
    pub kind: String,
    pub area: i64,
    pub answers: Option<i64>,
    pub to: String,
    pub subject: String,
    pub body: String,
    pub private: bool,
    /// "draft", "outbox" or "sent".
    pub state: String,
    /// When it was last changed: the date it goes with. A board may know a letter again by it, so nothing else moves it.
    pub changed: String,
    /// When it was last put in a file of replies, or empty.
    pub saved: String,
    /// When it was sent, and the board has not said what became of it. Empty otherwise.
    #[serde(default)]
    pub tried: String,
    /// What the board said about it: why it came back, or that it waits there. Or empty.
    #[serde(default)]
    pub why: String,
}

/// What a board said about one letter that was sent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Said<'a> {
    Has,
    /// It has it, and somebody there reads it first.
    Waits,
    Refused(&'a str),
}

/// The line to a board. `address` begins with https or http for one over the web (line.rs), and with ftps or ftp for the other (ftp.rs).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Way {
    pub code: String,
    pub name: String,
    pub address: String,
    pub account: String,
    /// By FTP: the member's name there, how it is reached (ftp.rs, `Door`), and the certificate they said yes to, or empty.
    pub login: String,
    pub implicit: bool,
    pub active: bool,
    pub cert: Vec<u8>,
}

impl Way {
    pub fn on_the_web(&self) -> bool {
        self.address.starts_with("http")
    }
}

/// A file of replies, and which letters are in it, each with the date it goes with.
pub struct Packed {
    pub name: String,
    pub data: Vec<u8>,
    pub letters: Vec<i64>,
    pub dates: Vec<String>,
}

fn posts_name(posts: Posts) -> &'static str {
    match posts {
        Posts::Private => "private",
        Posts::Mail => "mail",
        Posts::Public => "public",
        Posts::Either => "either",
        Posts::Unsaid => "unsaid",
    }
}

/// Area 0 of a board is its private mail, when it is called something like that. Others are known by the board's make (qwk.rs).
const MAIL: &str = "(a.posts = 'mail' OR (a.code = '0' AND (a.name LIKE '%mail%' OR a.name LIKE '%private%' OR a.name LIKE '%personal%')))";

/// What may be written in an area `a`. When the board did not say, it takes private letters only if it has shown that it
/// does: on some boards a letter marked private in any other area is there for all to read.
fn posts_of() -> String {
    format!(
        "CASE WHEN a.posts NOT IN ('unsaid', 'mail') THEN a.posts WHEN {MAIL} THEN 'private'
         WHEN EXISTS (SELECT 1 FROM messages p WHERE p.area = a.id AND p.private) OR EXISTS (SELECT 1 FROM gone g WHERE g.area = a.id AND g.private)
         THEN 'either' ELSE 'public' END"
    )
}

/// Text for the search: SQLite takes an emoji for a letter of the word beside it.
fn searched(text: &str) -> String {
    joined(text).chars().map(|c| if matches!(c, '\u{1f000}'..='\u{1faff}') { ' ' } else { c }).collect()
}

/// Some boards number their areas by their place in the list, so a new one moves those after it. An area that is in the
/// packet by the same name under another number is still the same one, and keeps its messages and its letters.
fn follow_areas(db: &Connection, board: i64, packet: &Delivery) -> Result<()> {
    let mut named: HashMap<&str, Vec<&str>> = HashMap::new();
    for a in &packet.areas {
        named.entry(&a.name).or_default().push(&a.code);
    }
    let names: HashMap<&str, &str> = packet.areas.iter().map(|a| (&a.code[..], &a.name[..])).collect();
    let here: Vec<(i64, String, String)> = db
        .prepare("SELECT id, code, name FROM areas WHERE board = ?1")?
        .query_map([board], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut times: HashMap<&str, usize> = HashMap::new();
    for (_, _, name) in &here {
        *times.entry(name).or_default() += 1;
    }
    let moved: Vec<(i64, &str)> = here
        .iter()
        .filter(|(_, _, name)| times[&name[..]] == 1)
        .filter_map(|(id, code, name)| match named.get(&name[..])?[..] {
            [now] if now != code => Some((*id, now)),
            _ => None,
        })
        .collect();
    // out of the way first, with whatever has a number that is now another's
    for (id, now) in &moved {
        db.execute("UPDATE areas SET code = 'was ' || id WHERE id = ?1", [id])?;
        db.execute("UPDATE areas SET code = 'was ' || id, writes = 0 WHERE board = ?1 AND code = ?2 AND name != ?3", params![board, now, names[now]])?;
    }
    for (id, now) in &moved {
        db.execute("UPDATE areas SET code = ?2 WHERE id = ?1", params![id, now])?;
    }
    Ok(())
}

/// Tells a message from another with the same number: some boards number theirs again from 1. FNV-1a, which stays the
/// same from one version to the next.
fn print(m: &Message) -> i64 {
    let parts = [&m.from, &m.to, &m.subject, &m.written, &m.body];
    let bytes = parts.iter().flat_map(|part| part.bytes().chain([0]));
    bytes.fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) as i64
}

const ROW: &str = "m.id, m.area, m.sender, m.recipient, m.subject, m.written, m.private, m.to_member, m.read, m.starred";

fn message_row(r: &Row) -> rusqlite::Result<MessageRow> {
    Ok(MessageRow {
        id: r.get(0)?,
        area: r.get(1)?,
        from: r.get(2)?,
        to: r.get(3)?,
        subject: r.get(4)?,
        written: r.get(5)?,
        private: r.get(6)?,
        to_member: r.get(7)?,
        read: r.get(8)?,
        starred: r.get(9)?,
        parent: None,
    })
}

const LETTER: &str = "id, area, answers, recipient, subject, body, private, state, changed, saved, kind, tried, why";

fn letter_row(r: &Row) -> rusqlite::Result<LetterRow> {
    Ok(LetterRow {
        id: r.get(0)?,
        area: r.get(1)?,
        answers: r.get(2)?,
        to: r.get(3)?,
        subject: r.get(4)?,
        body: r.get(5)?,
        private: r.get(6)?,
        state: r.get(7)?,
        changed: r.get(8)?,
        saved: r.get(9)?,
        kind: r.get(10)?,
        tried: r.get(11)?,
        why: r.get(12)?,
    })
}

/// The highest number a message has had. One that is gone is not used again: a letter or the window may still have it.
fn last_message(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row(
        "SELECT max(ifnull((SELECT max(id) FROM messages), 0), ifnull((SELECT max(id) FROM gone), 0),
                    ifnull((SELECT CAST(value AS INTEGER) FROM settings WHERE key = 'last_message'), 0))",
        [],
        |r| r.get(0),
    )
}

/// The board a packet is from, if it is known, and else the boards here that have the same short name.
fn known(db: &Connection, way: &str, packet: &Board) -> Result<(Option<i64>, Vec<i64>)> {
    let sign = |parts: [&str; 3]| parts.map(|part| part.trim().to_lowercase());
    let wanted = sign([&packet.name, &packet.sysop, &packet.member]);
    let mut alike = Vec::new();
    let mut all = db.prepare("SELECT b.id, s.name, s.sysop, s.member FROM boards b JOIN signs s ON s.board = b.id WHERE b.way = ? AND b.code = ? ORDER BY b.id")?;
    let mut rows = all.query([way, &packet.code])?;
    while let Some(r) = rows.next()? {
        let (id, words): (i64, [String; 3]) = (r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?]);
        if sign([&words[0], &words[1], &words[2]]) == wanted {
            return Ok((Some(id), vec![]));
        }
        if alike.last() != Some(&id) {
            alike.push(id);
        }
    }
    Ok((None, alike))
}

/// A board's line, or None for one that has none.
fn way_of(db: &Connection, board: i64) -> Result<Option<Way>> {
    let row = |r: &Row| Ok(Way { code: r.get(0)?, name: r.get(1)?, address: r.get(2)?, account: r.get(3)?, login: r.get(4)?, cert: r.get(5)?, implicit: r.get(6)?, active: r.get(7)? });
    Ok(db.query_row("SELECT code, name, address, account, login, cert, implicit, active FROM boards WHERE id = ? AND address != ''", [board], row).optional()?)
}

fn keeping_of(db: &Connection) -> Result<Option<Keeping>> {
    let kept: Option<String> = db.query_row("SELECT value FROM settings WHERE key = 'keeping'", [], |r| r.get(0)).optional()?;
    Ok(kept.and_then(|kept| serde_json::from_str(&kept).ok()))
}

/// Numbers as json_each() reads them: one change for them all is far quicker than one for each.
fn list(ids: &[i64]) -> String {
    format!("[{}]", ids.iter().map(i64::to_string).collect::<Vec<_>>().join(","))
}

impl Store {
    pub fn open(file: &Path) -> Result<Self> {
        Self::ready(Connection::open(file)?)
    }

    /// One that is gone when it is closed, for tests.
    pub fn in_memory() -> Result<Self> {
        Self::ready(Connection::open_in_memory()?)
    }

    fn ready(mut db: Connection) -> Result<Self> {
        db.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
        db.pragma_update(None, "synchronous", "FULL")?;
        db.pragma_update_and_check(None, "secure_delete", true, |_| Ok(()))?;       // the text of what is deleted is wiped; single words of it may stay in the search's index
        let was = db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))?;
        let Some(steps) = usize::try_from(was).ok().and_then(|was| STEPS.get(was..)) else {
            return wrong("Your messages were last used by a newer NoCarrier. Install that one again to read them");
        };
        if !steps.is_empty() {
            // off, and that only works outside a change: else a table that is made anew takes with it all that belongs to its rows
            db.pragma_update(None, "foreign_keys", false)?;
            let change = db.transaction()?;
            change.execute_batch(&steps.concat())?;
            if was == 0 {                                        // one from before is asked first: it may have more than this
                change.execute("INSERT INTO settings VALUES ('keeping', ?)", [json!(Keeping::FIRST).to_string()])?;
            }
            change.pragma_update(None, "user_version", STEPS.len() as i64)?;
            change.commit()?;
        }
        db.pragma_update(None, "foreign_keys", true)?;
        let last = last_message(&db)?;
        Ok(Store(db, vec![], last))
    }

    // ---- what came in ---------------------------------------------------------------------------------------

    /// The boards here that a packet may be from, when only the member can say: they have its short name, and the board's own
    /// name, the SysOp or the member is another.
    pub fn alike(&self, way: &str, packet: &Board) -> Result<Vec<i64>> {
        Ok(known(&self.0, way, packet)?.1)
    }

    /// Adds a packet: all of it or, if something fails, none. `way` is how it came, such as "qwk". `whose` is what the member
    /// said, for one that is like a board here.
    pub fn take(&mut self, way: &str, packet: &Delivery, whose: Option<Whose>) -> Result<Taken> {
        let db = self.0.transaction()?;
        let b = &packet.board;
        let board = Self::settle(&db, way, b, whose)?;
        let (line, wired) = (matches!(whose, Some(Whose::Line(_))), db.query_row(&format!("SELECT {WEB} FROM boards WHERE id = ?"), [board], |r| r.get::<_, bool>(0))?);
        follow_areas(&db, board, packet)?;
        if packet.areas.iter().all(|a| a.path.is_empty()) {              // no tree now: areas this packet leaves out would keep half of one
            db.execute("UPDATE areas SET path = '', place = 0, web = '' WHERE board = ?", [board])?;
        }
        let mut areas = HashMap::new();
        for a in &packet.areas {
            let id: i64 = db.query_row(
                "INSERT INTO areas (board, code, name, posts, writes, answers, latin, path, place, web) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT (board, code) DO UPDATE SET name = ?3, posts = ?4, writes = ?5, answers = ?6, latin = ?7, path = ?8, place = ?9, web = ?10 RETURNING id",
                params![board, a.code, a.name, posts_name(a.posts), a.writes, a.answers, a.latin, a.path.join("\t"), a.place as i64, a.web],
                |r| r.get(0),
            )?;
            areas.insert(&a.code, id);
        }
        let (mut had, mut here) = (0, Vec::new());               // `here`: what of this packet was here before it
        let before = last_message(&db)?;
        let mut last = before;
        {
            let mut deleted = db.prepare("SELECT 1 FROM gone WHERE area = ?1 AND code = ?2 AND print = ?3")?;
            let mut add = db.prepare(
                "INSERT INTO messages (area, code, print, sender, recipient, subject, written, reply_to, private, to_member, body, net_id, net_reply, id, read)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15) ON CONFLICT DO NOTHING",
            )?;
            let mut known = db.prepare("SELECT id FROM messages WHERE area = ?1 AND code = ?2 AND print = ?3")?;
            let mut same = db.prepare("SELECT id FROM messages WHERE area = ?1 AND code = ?2 AND written = ?3 AND print != ?4")?;
            let mut better = db.prepare("UPDATE messages SET (print, sender, recipient, subject, body, private, to_member) = (?2, ?3, ?4, ?5, ?6, ?7, ?8) WHERE id = ?1")?;
            let mut forget = db.prepare("DELETE FROM words WHERE rowid = ?")?;
            let mut index = db.prepare("INSERT INTO words (rowid, sender, recipient, subject, body) VALUES (?1, ?2, ?3, ?4, ?5)")?;
            for m in &packet.messages {
                let (area, print) = (areas[&m.area], print(m));
                if deleted.exists(params![area, m.code, print])? {
                    continue;
                }
                // a board on the web sends the same message with every letter there is over that, and in a packet with the PC's: the
                // whole one takes the place of the other
                let other: Option<i64> = if wired { same.query_row(params![area, m.code, m.written, print], |r| r.get(0)).optional()? } else { None };
                if let Some(id) = other {
                    had += 1;
                    here.push(id);
                    if line {
                        better.execute(params![id, print, m.from, m.to, m.subject, m.body, m.private, m.to_member])?;
                        forget.execute([id])?;
                        index.execute(params![id, searched(&m.from), searched(&m.to), searched(&m.subject), searched(&plain(&m.body))])?;
                    }
                    continue;
                }
                if add.execute(params![
                    area, m.code, print, m.from, m.to, m.subject, m.written, m.reply_to, m.private, m.to_member, m.body,
                    m.net_id, m.net_reply, last + 1, m.read
                ])? == 1
                {
                    last += 1;
                    index.execute(params![last, searched(&m.from), searched(&m.to), searched(&m.subject), searched(&plain(&m.body))])?;
                } else {
                    had += 1;
                    here.push(known.query_row(params![area, m.code, print], |r| r.get(0))?);
                }
            }
        }
        // one with another text gets another number: the window may still show the old one, and be asked to delete it
        for (place, page) in packet.pages.iter().enumerate() {
            db.execute(
                "INSERT INTO pages (board, name, title, body, place) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (board, name) DO UPDATE SET id = iif(body = ?4, id, (SELECT max(id) + 1 FROM pages)),
                 title = ?3, body = ?4, read = read AND body = ?4, gone = gone AND body = ?4, place = ?5",
                params![board, page.name, page.title, page.body, place as i64],
            )?;
        }
        let back = db.execute(
            &format!(
                "UPDATE letters SET state = 'draft', saved = '', tried = '' WHERE state = 'outbox' AND EXISTS
                 (SELECT 1 FROM areas a WHERE a.id = letters.area AND a.board = ? AND (NOT a.writes OR (letters.private AND {} = 'public')))",
                posts_of()
            ),
            [board],
        )?;
        let cleared = match keeping_of(&db)? {
            Some(Keeping { keep: Keep::Last, .. }) if last > before => {
                let began: Option<i64> = db.query_row("SELECT CAST(value AS INTEGER) FROM settings WHERE key = ?", [began(board)], |r| r.get(0)).optional()?;
                db.execute(
                    &format!(
                        "DELETE FROM messages WHERE id IN (SELECT m.id FROM messages m JOIN areas a ON a.id = m.area WHERE a.board = ?1 AND m.id <= ?2
                         AND m.id NOT IN (SELECT value FROM json_each(?3)) AND {})",
                        clearable()
                    ),
                    params![board, began.unwrap_or(self.2), list(&here)],
                )?
            }
            Some(limits) => clear_over(&db, Some(board), &limits)?,
            None => 0,
        };
        // not one that was over the limits as it came
        let (new, seen): (i64, i64) = db.query_row("SELECT COUNT(*) FILTER (WHERE NOT read), COUNT(*) FILTER (WHERE read) FROM messages WHERE id > ?", [before], |r| Ok((r.get(0)?, r.get(1)?)))?;
        db.commit()?;
        if cleared > 0 {
            self.give_back()?;
        }
        Ok(Taken { board, name: b.name.clone(), new: new as usize, seen: seen as usize, had, cleared, damaged: packet.damaged, back })
    }

    /// Packets come now that the member opens together: what came before them is what Keep::Last clears.
    pub fn opening(&mut self) -> Result<()> {
        self.2 = last_message(&self.0)?;
        Ok(())
    }

    /// The same for a call to a board. One that goes on where another ended early began where that one did.
    pub fn calling(&mut self, board: i64) -> Result<()> {
        self.0.execute("INSERT INTO settings VALUES (?, ?) ON CONFLICT DO NOTHING", params![began(board), last_message(&self.0)?.to_string()])?;
        Ok(())
    }

    /// How much mail is kept, or None when the member has not been asked.
    pub fn keeping(&self) -> Result<Option<Keeping>> {
        keeping_of(&self.0)
    }

    /// How many messages would go with these limits.
    pub fn over(&self, limits: &Keeping) -> Result<usize> {
        if limits.keep != Keep::Limits {
            return Ok(0);
        }
        let over: i64 = self.0.query_row(&format!("SELECT COUNT(*) FROM ({})", over_limits()), params![None::<i64>, limits.most, limits.days], |r| r.get(0))?;
        Ok(over as usize)
    }

    /// Keeps to these limits from now on. Gives how many messages went at once.
    pub fn keep_to(&mut self, limits: &Keeping) -> Result<usize> {
        let db = self.0.transaction()?;
        db.execute("INSERT OR REPLACE INTO settings VALUES ('keeping', ?)", [json!(limits).to_string()])?;
        let done = clear_over(&db, None, limits)?;
        db.commit()?;
        if done > 0 {
            self.give_back()?;
        }
        Ok(done)
    }

    /// Makes the file smaller when much of it is empty. Little room is left as it is: the next messages fill it.
    fn give_back(&self) -> Result<()> {
        let number = |name| self.0.pragma_query_value(None, name, |r| r.get::<_, i64>(0));
        let (free, all, size) = (number("freelist_count")?, number("page_count")?, number("page_size")?);
        if free * size > 1_000_000 && free * 4 > all {
            // it needs room for a second file: without that the first stays as it is, and nothing is wrong with it
            let _ = self.0.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);");
        }
        Ok(())
    }

    /// Which board here this is, by what it says of itself and what the member says. It is added when it is new, else brought up to date.
    fn settle(db: &Connection, way: &str, b: &Board, whose: Option<Whose>) -> Result<i64> {
        let (sure, alike) = known(db, way, b)?;
        let here = match (sure, whose) {
            (_, Some(Whose::Line(id))) => Some(id),
            (None, Some(Whose::Same(id))) if alike.contains(&id) => Some(id),
            (None, Some(Whose::Same(_))) => return wrong("That board is not here now"),
            (None, None) if !alike.is_empty() => return wrong("Say first whether it is the same board"),
            _ => sure,
        };
        let waiting: Option<String> = db
            .query_row(
                "SELECT b.member FROM boards b JOIN areas a ON a.board = b.id JOIN letters l ON l.area = a.id WHERE b.id = ? AND l.state = 'outbox' LIMIT 1",
                [here],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(member) = waiting.filter(|member| member.to_lowercase() != b.member.to_lowercase()) {
            return wrong(format!(
                "That packet is for {}, and {member} has replies for {} in the outbox. They would go out as from {}. Send them first, or make them drafts",
                b.member, b.name, b.member
            ));
        }
        let board: i64 = db.query_row(
            "INSERT INTO boards (id, way, code, name, location, sysop, member, long_names, post) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO UPDATE SET name = ?4, location = ?5, sysop = ?6, member = ?7, long_names = ?8, post = ?9 RETURNING id",
            params![here, way, b.code, b.name, b.location, b.sysop, b.member, b.long_names, b.post],
            |r| r.get(0),
        )?;
        if sure != here || here.is_none() {
            db.execute("INSERT INTO signs (board, name, sysop, member) VALUES (?, ?, ?, ?)", params![board, b.name, b.sysop, b.member])?;
        }
        Ok(board)
    }

    pub fn boards(&self) -> Result<Vec<BoardRow>> {
        let mut boards: Vec<BoardRow> = self
            .0
            .prepare("SELECT id, code, name, location, sysop, member, long_names, address, called, login, implicit, active FROM boards ORDER BY name COLLATE NOCASE, id")?
            .query_map([], |r| {
                Ok(BoardRow {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    name: r.get(2)?,
                    location: r.get(3)?,
                    sysop: r.get(4)?,
                    member: r.get(5)?,
                    long_names: r.get(6)?,
                    address: r.get(7)?,
                    called: r.get(8)?,
                    login: r.get(9)?,
                    implicit: r.get(10)?,
                    active: r.get(11)?,
                    areas: vec![],
                    pages: vec![],
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut areas = self.0.prepare(&format!(
            "SELECT a.id, a.name, {} AS may, a.writes, COUNT(m.id), COALESCE(SUM(m.read = 0), 0), a.path, a.web
             FROM areas a LEFT JOIN messages m ON m.area = a.id WHERE a.board = ? GROUP BY a.id
             ORDER BY a.code LIKE 'was %', may != 'private', a.path = '', a.place, CAST(a.code AS INTEGER), a.code",
            posts_of()
        ))?;
        let mut pages = self.0.prepare("SELECT id, title, read FROM pages WHERE board = ? AND NOT gone ORDER BY place, id")?;
        for board in &mut boards {
            board.pages = pages
                .query_map([board.id], |r| Ok(PageRow { id: r.get(0)?, title: r.get(1)?, read: r.get(2)? }))?
                .collect::<rusqlite::Result<_>>()?;
            board.areas = areas
                .query_map([board.id], |r| {
                    Ok(AreaRow { id: r.get(0)?, name: r.get(1)?, posts: r.get(2)?, writes: r.get(3)?, total: r.get(4)?, unread: r.get(5)?, path: r.get::<_, String>(6)?.split('\t').filter(|t| !t.is_empty()).map(Into::into).collect(), web: r.get(7)? })
                })?
                .collect::<rusqlite::Result<_>>()?;
        }
        Ok(boards)
    }

    /// Takes a board off this computer, with its messages and what was written to it.
    pub fn forget(&mut self, board: i64) -> Result<()> {
        let db = self.0.transaction()?;
        never_again(&db, last_message(&db)?)?;
        db.execute("DELETE FROM boards WHERE id = ?", [board])?;
        db.execute("DELETE FROM settings WHERE key = ?", [began(board)])?;
        db.commit()?;
        Ok(())
    }

    // ---- reading --------------------------------------------------------------------------------------------

    /// An area's messages, oldest first.
    pub fn messages(&self, area: i64) -> Result<Vec<MessageRow>> {
        let (mut rows, items): (Vec<MessageRow>, Vec<thread::Item>) = self
            .0
            .prepare(&format!("SELECT {ROW}, m.code, m.reply_to, m.net_id, m.net_reply FROM messages m WHERE m.area = ? ORDER BY m.written, m.id"))?
            .query_map([area], |r| {
                let row = message_row(r)?;
                let item = thread::Item { code: r.get(10)?, reply_to: r.get(11)?, net_id: r.get(12)?, net_reply: r.get(13)?, subject: row.subject.clone() };
                Ok((row, item))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .unzip();
        for (n, parent) in thread::parents(&items).into_iter().enumerate() {
            rows[n].parent = parent.map(|p| rows[p].id);
        }
        Ok(rows)
    }

    pub fn message(&self, id: i64) -> Result<Opened> {
        let found = self
            .0
            .query_row(
                &format!("SELECT {ROW}, m.body, EXISTS (SELECT 1 FROM letters l WHERE l.answers = m.id AND l.state != 'draft'),
                     (SELECT iif(m.code = '' OR m.code GLOB '*[^0-9]*' OR m.private OR a.code = '0', '', replace(b.post, '{{id}}', m.code)) FROM areas a JOIN boards b ON b.id = a.board WHERE a.id = m.area)
                     FROM messages m WHERE m.id = ?"),
                [id],
                |r| Ok(Opened { row: message_row(r)?, drawn: draw(&r.get::<_, String>(10)?), answered: r.get(11)?, web: r.get(12)? }),
            )
            .optional()?;
        found.ok_or_else(|| Error("That message is not here now".into()))
    }

    /// One of a board's own pages. It is read from then on.
    pub fn page(&mut self, id: i64) -> Result<Drawn> {
        let body: Option<String> = self.0.query_row("UPDATE pages SET read = 1 WHERE id = ? AND NOT gone RETURNING body", [id], |r| r.get(0)).optional()?;
        Ok(draw(&body.ok_or_else(|| Error("That is not here now".into()))?))
    }

    pub fn counts(&self) -> Result<Counts> {
        Ok(self.0.query_row("SELECT COUNT(*) FROM messages WHERE to_member AND NOT read", [], |r| Ok(Counts { mine: r.get(0)? }))?)
    }

    /// Marks a message to come back to.
    pub fn star(&mut self, ids: &[i64], on: bool) -> Result<()> {
        self.0.execute("UPDATE messages SET starred = ? WHERE id IN (SELECT value FROM json_each(?))", params![on, list(ids)])?;
        Ok(())
    }

    /// A message as a text file: (what to call it, the text).
    pub fn as_text(&self, id: i64) -> Result<(String, String)> {
        let found = self
            .0
            .query_row(
                "SELECT m.sender, m.recipient, m.subject, m.written, a.name, b.name, m.body
                 FROM messages m JOIN areas a ON a.id = m.area JOIN boards b ON b.id = a.board WHERE m.id = ?",
                [id],
                |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?]),
            )
            .optional()?;
        let [from, to, subject, written, area, board, body]: [String; 7] = found.ok_or_else(|| Error("That message is not here now".into()))?;
        let mut room = 200;                                      // bytes: Linux takes names of 255
        let safe: String = format!("{board} - {subject}")
            .chars()
            .map(|c| if c.is_alphanumeric() || " -_',".contains(c) { c } else { ' ' })
            .take(80)
            .take_while(|c| {
                room -= c.len_utf8() as i32;
                room >= 0
            })
            .collect();
        let name = safe.split_whitespace().collect::<Vec<_>>().join(" ");
        Ok((
            format!("{}.txt", if name.is_empty() { "Message" } else { &name }),
            format!("From:    {from}\nTo:      {to}\nDate:    {written}\nSubject: {subject}\nArea:    {area}, {board}\n\n{}\n", plain(&body)),
        ))
    }

    /// Who writes on a board, the latest first.
    pub fn names(&self, board: i64) -> Result<Vec<String>> {
        let names = self
            .0
            .prepare("SELECT m.sender FROM messages m JOIN areas a ON a.id = m.area WHERE a.board = ? AND m.sender != '' GROUP BY m.sender ORDER BY MAX(m.written) DESC LIMIT 300")?
            .query_map([board], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(names)
    }

    /// Whether somebody of this name has written on a board, or is its SysOp. Capitals make no difference.
    pub fn knows(&self, board: i64, name: &str) -> Result<bool> {
        let name = name.trim().to_lowercase();
        let known = self
            .0
            .prepare("SELECT DISTINCT m.sender FROM messages m JOIN areas a ON a.id = m.area WHERE a.board = ?1 UNION SELECT sysop FROM boards WHERE id = ?1")?
            .query_map([board], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(name == "sysop" || known.iter().any(|k| k.trim().to_lowercase() == name))
    }

    pub fn mark(&mut self, ids: &[i64], read: bool) -> Result<()> {
        self.0.execute("UPDATE messages SET read = ? WHERE id IN (SELECT value FROM json_each(?))", params![read, list(ids)])?;
        Ok(())
    }

    /// Takes messages off this computer. Gives how many.
    pub fn delete(&mut self, ids: &[i64]) -> Result<usize> {
        let (db, ids) = (self.0.transaction()?, list(ids));
        db.execute("INSERT INTO gone SELECT id, area, code, print, private FROM messages WHERE id IN (SELECT value FROM json_each(?))", [&ids])?;
        let done = db.execute("DELETE FROM messages WHERE id IN (SELECT value FROM json_each(?))", [&ids])?;
        db.commit()?;
        Ok(done)
    }

    /// Takes a board's own pages out of sight, each until the board sends another text for it. Gives how many.
    pub fn delete_pages(&mut self, ids: &[i64]) -> Result<usize> {
        Ok(self.0.execute("UPDATE pages SET gone = 1 WHERE NOT gone AND id IN (SELECT value FROM json_each(?))", [list(ids)])?)
    }

    pub fn mark_area(&mut self, area: i64) -> Result<()> {
        self.0.execute("UPDATE messages SET read = 1 WHERE area = ? AND read = 0", [area])?;
        Ok(())
    }

    /// The messages with every one of these words, or the start of it, newest first. "Words in quotes" stand together.
    pub fn search(&self, search: &Search) -> Result<Found> {
        let words = wanted(&search.words);
        if words.is_empty() && !search.mine && !search.starred {
            return Ok(Found { rows: vec![], more: false });
        }
        let (from, with) = if words.is_empty() { ("messages m", "?1 = ''") } else { ("words JOIN messages m ON m.id = words.rowid", "words MATCH ?1") };
        let only = format!("{}{}", if search.mine { " AND m.to_member" } else { "" }, if search.starred { " AND m.starred" } else { "" });
        let mut rows: Vec<MessageRow> = self
            .0
            .prepare(&format!(
                "SELECT {ROW} FROM {from} JOIN areas a ON a.id = m.area
                 WHERE {with}{only} AND (?2 IS NULL OR a.board = ?2) AND (?3 IS NULL OR a.id = ?3)
                 ORDER BY m.written DESC, m.id DESC LIMIT ?4"
            ))?
            .query_map(params![words, search.board, search.area, MOST_FOUND as i64 + 1], message_row)?
            .collect::<rusqlite::Result<_>>()?;
        let more = rows.len() > MOST_FOUND;
        rows.truncate(MOST_FOUND);
        Ok(Found { rows, more })
    }

    // ---- writing --------------------------------------------------------------------------------------------

    /// An answer to a message, ready to be typed in: nothing is kept yet. `private`: to whoever wrote it, and nobody else.
    pub fn answer(&self, id: i64, private: bool) -> Result<LetterRow> {
        let ((board, mut area, name, open), [from, to, subject, body], was_private): ((i64, i64, String, bool), [String; 4], bool) = self
            .0
            .query_row(
                &format!(
                    "SELECT a.board, a.id, a.name, a.writes AND a.answers, m.sender, m.recipient, m.subject, m.body, m.private OR {} = 'private'
                     FROM messages m JOIN areas a ON a.id = m.area WHERE m.id = ?",
                    posts_of()
                ),
                [id],
                |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?), [r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?], r.get(8)?)),
            )
            .optional()?
            .ok_or_else(|| Error("That message is not here now".into()))?;
        let private = private || was_private;
        if private && !(was_private && open) {
            area = self.mail_area(board, area)?;
        } else if !open {
            return wrong(format!("The board takes no answers in {name}. You can answer privately"));
        }
        let re = subject.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("re:"));
        Ok(LetterRow {
            id: 0,
            area,
            kind: "reply".into(),
            answers: Some(id),
            subject: if re { subject } else { format!("Re: {subject}") },
            body: text::quote(&from, &to, &plain(&body)),
            to: from,
            private,
            state: "draft".into(),
            changed: String::new(),
            saved: String::new(),
            tried: String::new(),
            why: String::new(),
        })
    }

    /// A message to pass on to somebody else, ready to be typed in: nothing is kept yet. A private one stays private.
    pub fn forward(&self, id: i64) -> Result<LetterRow> {
        let found = self
            .0
            .query_row(
                "SELECT a.board, a.id, a.writes, m.private, a.name, m.sender, m.recipient, m.subject, m.written, m.body
                 FROM messages m JOIN areas a ON a.id = m.area WHERE m.id = ?",
                [id],
                |r| {
                    let words: [String; 6] = [r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?];
                    Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, bool>(2)?, r.get::<_, bool>(3)?, words))
                },
            )
            .optional()?;
        let (board, area, writes, private, [name, from, to, subject, written, body]) = found.ok_or_else(|| Error("That message is not here now".into()))?;
        let mail = private || !writes;
        Ok(LetterRow {
            id: 0,
            area: if mail { self.mail_area(board, area)? } else { area },
            kind: "forward".into(),
            answers: None,
            to: String::new(),
            subject: format!("Fwd: {subject}"),
            body: format!("\n* Passed on from {name}\n* Written by {from} to {to}, {written}\n\n{}\n", plain(&body).trim_matches('\n')),
            private: mail,
            state: "draft".into(),
            changed: String::new(),
            saved: String::new(),
            tried: String::new(),
            why: String::new(),
        })
    }

    /// Where a private answer to a message in `area` goes: the board's private mail, another area that is only private, or
    /// the area itself if it may hold private messages.
    fn mail_area(&self, board: i64, area: i64) -> Result<i64> {
        let found = self
            .0
            .query_row(
                &format!(
                    "SELECT id FROM (SELECT a.id, a.code, {} AS posts, {MAIL} AS mail FROM areas a WHERE a.board = ?1 AND a.writes)
                     WHERE posts = 'private' OR (posts = 'either' AND (mail OR id = ?2)) ORDER BY mail OR (code = '0' AND posts = 'private') DESC, posts = 'private' DESC LIMIT 1",
                    posts_of()
                ),
                [board, area],
                |r| r.get(0),
            )
            .optional()?;
        found.ok_or_else(|| Error("This board has no private mail to answer in".into()))
    }

    /// Keeps a letter as a draft, or puts it in the outbox (`letter.state`), and gives its id. `now` is YYYY-MM-DD HH:MM.
    pub fn keep(&mut self, letter: &LetterRow, now: &str) -> Result<i64> {
        let (posts, said, writes, board, long_names): (String, String, bool, i64, bool) = self
            .0
            .query_row(
                &format!("SELECT {}, a.posts, a.writes, a.board, b.long_names FROM areas a JOIN boards b ON b.id = a.board WHERE a.id = ?", posts_of()),
                [letter.area],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
            .ok_or_else(|| Error("Choose where it goes first".into()))?;
        let private = letter.private || posts == "private";
        match letter.state.as_str() {
            "draft" => {}
            "outbox" => {
                if !writes {
                    return wrong("The board says you cannot write in that area");
                }
                if letter.private && posts == "public" {
                    return wrong("That area is public, so it cannot take a private message");
                }
                if letter.subject.trim().is_empty() {
                    return wrong("Give it a subject first");
                }
                if private && letter.to.trim().is_empty() {
                    return wrong("Say who it is to first");
                }
                // a reply goes to the name as the board gave it, which cuts it the same way again
                if private && letter.kind != "reply" && !long_names && !letter.to.contains('@') && letter.to.trim().chars().count() > qwk::LONGEST {
                    return wrong(format!("This board only takes names of up to {} letters", qwk::LONGEST));
                }
                if letter.body.trim().is_empty() {
                    return wrong("There is nothing in it yet");
                }
            }
            _ => return wrong("A letter is kept as a draft or in the outbox"),
        }
        // the number of the message it answers goes with it only where the board knows that number: its area, or an area the
        // board itself says is for private mail. It does so too when the message was deleted here
        let reply_to: String = self
            .0
            .query_row(
                "SELECT m.code FROM (SELECT id, area, code FROM messages UNION ALL SELECT id, area, code FROM gone) m JOIN areas a ON a.id = m.area
                 WHERE m.id = ifnull(?1, (SELECT answered FROM letters WHERE id = ?5)) AND a.board = ?2 AND m.code != '0' AND (a.id = ?3 OR ?4)",
                params![letter.answers, board, letter.area, letter.private && said == "private", letter.id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default();
        if letter.id == 0 {
            self.0.execute(
                "INSERT INTO letters (area, answered, answers, reply_to, recipient, subject, body, private, state, changed, kind)
                 VALUES (?1, ?2, (SELECT id FROM messages WHERE id = ?2), ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![letter.area, letter.answers, reply_to, letter.to, letter.subject, letter.body, private, letter.state, now, letter.kind],
            )?;
            return Ok(self.0.last_insert_rowid());
        }
        // one that is as it was keeps its date, and stays in the file it was saved in. What the board said of one that came back stays
        // until it goes to the outbox again
        let done = self.0.execute(
            "UPDATE letters SET (changed, saved, tried, why) =
             (SELECT iif(same, changed, ?9), iif(same AND ?8 = 'outbox', saved, ''), iif(same AND ?8 = 'outbox', tried, ''), iif(?8 = 'outbox', '', why) FROM
             (SELECT (area, recipient, subject, body, private) = (?1, ?4, ?5, ?6, ?7) AS same)),
             area = ?1, answered = ifnull(?2, answered), answers = (SELECT id FROM messages WHERE id = ?2), reply_to = ?3, recipient = ?4,
             subject = ?5, body = ?6, private = ?7, state = ?8 WHERE id = ?10 AND state != 'sent'",
            params![letter.area, letter.answers, reply_to, letter.to, letter.subject, letter.body, private, letter.state, now, letter.id],
        )?;
        if done == 0 { wrong("That one has been sent, so it cannot be changed") } else { Ok(letter.id) }
    }

    /// Everything the member wrote, newest first.
    pub fn letters(&self) -> Result<Vec<LetterRow>> {
        let rows = self.0.prepare(&format!("SELECT {LETTER} FROM letters ORDER BY changed DESC, id DESC"))?.query_map([], letter_row)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Deletes what the member wrote. Gives how many.
    pub fn drop_letters(&mut self, letters: &[i64]) -> Result<usize> {
        self.each(letters, "DELETE FROM letters WHERE id = ?")
    }

    /// What of a text will be sent as other letters, to an area: (the letter, what it becomes).
    pub fn changes(&self, area: i64, text: &str) -> Result<Vec<(char, String)>> {
        let found = self.0.query_row(&format!("SELECT a.latin, b.{WEB} FROM areas a JOIN boards b ON b.id = a.board WHERE a.id = ?"), [area], |r| Ok((r.get(0)?, r.get(1)?)));
        Ok(match found.optional()?.unwrap_or_default() {
            (_, true) => vec![],                                 // it takes every letter
            (latin, _) => changes(text, if latin { Charset::Latin1 } else { Charset::Cp437 }),
        })
    }

    /// The file of replies for a board, with everything in its outbox. A board with a line over the web gets every letter there is
    /// this way too.
    pub fn pack(&self, board: i64) -> Result<Packed> {
        self.packed(board, false)
    }

    /// The same for its line, with no more at once than Reframe takes. By FTP all go in one file: a board may take only one. None when nothing waits.
    pub fn pack_for_line(&self, board: i64) -> Result<Option<Packed>> {
        let waits = self.0.prepare("SELECT 1 FROM letters l JOIN areas a ON a.id = l.area WHERE a.board = ? AND l.state = 'outbox'")?.exists([board])?;
        waits.then(|| self.packed(board, true)).transpose()
    }

    fn packed(&self, board: i64, line: bool) -> Result<Packed> {
        let (to, web) = self
            .0
            .query_row(&format!("SELECT code, name, member, long_names, {WEB} FROM boards WHERE id = ?"), [board], |r| {
                Ok((Board { code: r.get(0)?, name: r.get(1)?, member: r.get(2)?, long_names: r.get(3)?, ..Default::default() }, r.get::<_, bool>(4)?))
            })
            .optional()?
            .ok_or_else(|| Error("That board is not here now".into()))?;
        let mut room = MOST_BYTES;
        let (ids, letters): (Vec<i64>, Vec<Letter>) = self
            .0
            .prepare(
                "SELECT l.id, a.code, l.reply_to, l.recipient, l.subject, l.changed, l.private, a.latin, l.body
                 FROM letters l JOIN areas a ON a.id = l.area WHERE a.board = ? AND l.state = 'outbox' ORDER BY l.id",
            )?
            .query_map([board], |r| {
                let letter = Letter {
                    area: r.get(1)?,
                    reply_to: r.get(2)?,
                    from: to.member.clone(),
                    to: r.get(3)?,
                    subject: r.get(4)?,
                    written: r.get(5)?,
                    private: r.get(6)?,
                    latin: r.get(7)?,
                    body: r.get(8)?,
                };
                Ok((r.get(0)?, letter))
            })?
            .collect::<rusqlite::Result<Vec<(i64, Letter)>>>()?
            .into_iter()
            .enumerate()
            .take_while(|(n, (_, letter))| {
                room = room.saturating_sub(letter.body.len());
                !(line && web) || *n == 0 || (*n < MOST_LETTERS && room > 0)
            })
            .map(|(_, letter)| letter)
            .unzip();
        if letters.is_empty() {
            return wrong(format!("There is nothing in the outbox for {}", to.name));
        }
        let data = qwk::replies(&to, &letters, qwk::TEAR, web)?;
        Ok(Packed { name: qwk::reply_name(&to.code), data, letters: ids, dates: letters.into_iter().map(|l| l.written).collect() })
    }

    /// These letters are in `file`, a file of replies for the board. They stay in the outbox until the member says it was sent.
    pub fn saved(&mut self, board: i64, letters: &[i64], file: &str, now: &str) -> Result<()> {
        let db = self.0.transaction()?;
        db.execute("UPDATE boards SET replies = ? WHERE id = ?", params![file, board])?;
        for id in letters {
            db.execute("UPDATE letters SET saved = ? WHERE id = ? AND state = 'outbox'", params![now, id])?;
        }
        db.commit()?;
        Ok(())
    }

    /// Where a board's last file of replies was saved.
    pub fn replies_file(&self, board: i64) -> Result<String> {
        let file: Option<String> = self.0.query_row("SELECT replies FROM boards WHERE id = ? AND replies != ''", [board], |r| r.get(0)).optional()?;
        file.ok_or_else(|| Error("No replies have been saved for that board yet".into()))
    }

    /// The board has these letters: they were in a file that was saved, or on their way when the line broke. Gives how many: one that was
    /// changed after that has not been sent.
    pub fn sent(&mut self, letters: &[i64]) -> Result<usize> {
        self.each(letters, "UPDATE letters SET state = 'sent', tried = '' WHERE id = ? AND state = 'outbox' AND (saved != '' OR tried != '')")
    }

    /// The board did not take these after all: back to the outbox, to go in the next file.
    pub fn unsent(&mut self, letters: &[i64]) -> Result<usize> {
        self.each(letters, "UPDATE letters SET state = 'outbox', saved = '', why = '' WHERE id = ? AND state = 'sent'")
    }

    // ---- the line to a board ---------------------------------------------------------------------------------

    /// Gives a board its line, and adds the board when it is not here yet. `about` is what it said of itself, `whose` what the member
    /// said when it is like a board here. Gives the board, and the line it had before.
    pub fn connect(&mut self, about: &Board, way: &Way, whose: Option<Whose>) -> Result<(i64, Option<Way>)> {
        let db = self.0.transaction()?;
        let here = match (known(&db, "qwk", about)?, whose) {
            _ if way.on_the_web() => None,
            ((Some(id), _), _) => Some(id),
            ((_, alike), Some(Whose::Same(id))) if alike.contains(&id) => Some(id),
            _ => None,
        };
        // an FTP server says nothing of its board: what a packet said of one that is here stays
        let board = here.map_or_else(|| Self::settle(&db, "qwk", about, whose), Ok)?;
        let old = way_of(&db, board)?;
        db.execute("UPDATE boards SET (address, account, login, cert, implicit, active, whole) = (?, ?, ?, ?, ?, ?, 0) WHERE id = ?", params![way.address, way.account, way.login, way.cert, way.implicit, way.active, board])?;
        db.commit()?;
        Ok((board, old))
    }

    /// Takes a board's line away. Its messages stay.
    pub fn disconnect(&mut self, board: i64) -> Result<()> {
        self.0.execute("UPDATE boards SET address = '', account = '', login = '', cert = x'', implicit = 0, active = 0 WHERE id = ?", [board])?;
        self.0.execute("DELETE FROM settings WHERE key = ?", [began(board)])?;
        Ok(())
    }

    /// A board's line, or None for one that has none.
    pub fn way(&self, board: i64) -> Result<Option<Way>> {
        way_of(&self.0, board)
    }

    /// Whether a connected board has begun to send all there is, and not only what is new. A new connection begins again.
    pub fn whole(&self, board: i64) -> Result<bool> {
        Ok(self.0.query_row("SELECT whole FROM boards WHERE id = ?", [board], |r| r.get(0))?)
    }

    pub fn set_whole(&mut self, board: i64) -> Result<()> {
        self.0.execute("UPDATE boards SET whole = 1 WHERE id = ?", [board])?;
        Ok(())
    }

    /// Keeps a packet as it came, until `stowed`. The very same one is kept once.
    pub fn land(&mut self, board: i64, data: &[u8]) -> Result<()> {
        self.0.execute("INSERT INTO landed (board, data) SELECT ?1, ?2 WHERE NOT EXISTS (SELECT 1 FROM landed WHERE board = ?1 AND data = ?2)", params![board, data])?;
        Ok(())
    }

    /// The packets of a board that came and are kept so, oldest first.
    pub fn landed(&self, board: i64) -> Result<Vec<(i64, Vec<u8>)>> {
        let rows = self.0.prepare("SELECT id, data FROM landed WHERE board = ? ORDER BY id")?.query_map([board], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// All in this packet is in the store.
    pub fn stowed(&mut self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM landed WHERE id = ?", [id])?;
        Ok(())
    }

    /// A call went well. `all`: nothing is left there.
    pub fn called(&mut self, board: i64, now: &str, all: bool) -> Result<()> {
        self.0.execute("UPDATE boards SET called = ? WHERE id = ?", params![now, board])?;
        if all {
            self.0.execute("DELETE FROM settings WHERE key = ?", [began(board)])?;
        }
        Ok(())
    }

    /// These letters are on their way: kept before they go, as the line may break before the board says it has them.
    pub fn trying(&mut self, letters: &[i64], now: &str) -> Result<()> {
        self.0.execute("UPDATE letters SET tried = ? WHERE state = 'outbox' AND id IN (SELECT value FROM json_each(?))", [now, &list(letters)])?;
        Ok(())
    }

    /// The board surely has none of these.
    pub fn not_sent(&mut self, letters: &[i64]) -> Result<()> {
        self.0.execute("UPDATE letters SET tried = '' WHERE state = 'outbox' AND id IN (SELECT value FROM json_each(?))", [&list(letters)])?;
        Ok(())
    }

    /// What the board said of each letter in `packed`, in that order. One the member changed since it went stays as it is now.
    pub fn answered(&mut self, packed: &Packed, said: &[Said]) -> Result<()> {
        let db = self.0.transaction()?;
        for ((id, date), said) in packed.letters.iter().zip(&packed.dates).zip(said) {
            let (state, why) = match said {
                Said::Has => ("sent", ""),
                Said::Waits => ("sent", "It waits for somebody at the board to approve it"),
                Said::Refused(why) => ("draft", *why),
            };
            db.execute("UPDATE letters SET state = ?, why = ?, tried = '', saved = '' WHERE id = ? AND changed = ? AND tried != ''", params![state, why, id, date])?;
        }
        db.commit()?;
        Ok(())
    }

    fn each(&mut self, letters: &[i64], change: &str) -> Result<usize> {
        let db = self.0.transaction()?;
        let mut done = 0;
        for id in letters {
            done += db.execute(change, [id])?;
        }
        db.commit()?;
        Ok(done)
    }

    // ---- settings -------------------------------------------------------------------------------------------

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.0.query_row("SELECT value FROM settings WHERE key = ?", [key], |r| r.get(0)).optional()?)
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        self.0.execute("INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2", [key, value])?;
        Ok(())
    }
}

/// What the member typed as SQLite's full text search wants it: every word a start of one, words in quotes together.
/// Nothing they type is taken for one of its commands.
fn wanted(typed: &str) -> String {
    let mut out = Vec::new();
    for (n, part) in joined(typed).split('"').enumerate() {
        let words: Vec<String> = part.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect();
        if n % 2 == 1 {
            if !words.is_empty() {
                out.push(format!("\"{}\"", words.join(" ")));
            }
        } else {
            out.extend(words.iter().map(|w| format!("\"{w}\"*")));
        }
    }
    out.join(" AND ")
}
