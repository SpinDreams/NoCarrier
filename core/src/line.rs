//! The line to a board that runs Reframe (ftp.rs has the one to others): NoCarrier calls it, sends what waits in the outbox and gets what is new. docs/connecting.md has what the two
//! say to each other. How a question reaches the board is a `Line`: the program has one over the web, and tests have a made-up one.

use crate::ftp::{self, Net};
use crate::store::{Said, Store, Way, Whose};
use crate::{qwk, wrong, Board, Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::IpAddr;
use url::{Host, Url};

/// The version of what the two say to each other.
const SPEAKS: u64 = 1;
/// Packets in one call, and files of replies.
const MOST_ROUNDS: usize = 20;
/// Letters of what a board says about one letter, or about what went wrong.
const MOST_WORDS: usize = 300;
const NOT_REFRAME: &str = "That address did not answer as a Reframe board does";

/// One question. `address` is the board's, which ends in /mailer, and `what` comes after it.
pub struct Ask<'a> {
    pub address: &'a str,
    pub what: &'static str,
    pub key: Option<&'a str>,
    /// Nothing for a question that only looks.
    pub body: Option<Body>,
}

pub enum Body {
    Words(Value),
    File(Vec<u8>),
}

/// The names of its headers are in small letters.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

pub trait Line {
    /// Asks, and waits for the whole answer. An error is that there was none.
    fn ask(&self, ask: Ask) -> Result<Reply>;
}

/// The store, for as long as one piece of work with it takes: the window uses it too while a board is called.
pub trait Shared {
    fn with<T>(&self, work: impl FnOnce(&mut Store) -> Result<T>) -> Result<T>;
}

/// Where the keys are, and the passwords for boards by FTP: the computer's own store of passwords. Each is kept under its board's `account`.
pub trait Keys {
    /// Gives whether it is still there after NoCarrier was closed.
    fn keep(&self, account: &str, key: &str) -> bool;
    fn get(&self, account: &str) -> Option<String>;
    fn forget(&self, account: &str);
}

/// The line of text a board's Offline mail page shows, taken apart.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Given {
    pub address: String,
    pub code: String,
    pub host: String,
    /// It is not https: anybody on the same network could listen.
    pub plain: bool,
}

/// Who a code is for, and on which board.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Who {
    pub member: String,
    pub name: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub sysop: String,
    pub packet: String,
    /// What is got is marked read on the board too.
    #[serde(default)]
    pub mark: bool,
}

impl Who {
    pub fn board(&self) -> Board {
        let [member, name, location, sysop] = [&self.member, &self.name, &self.location, &self.sysop].map(|text| short(text));
        Board { code: self.packet.to_uppercase(), name, location, sysop, member, long_names: true, post: String::new() }
    }
}

/// What came of one call.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Called {
    pub board: i64,
    pub name: String,
    /// Letters the board has now, those that wait there for a yes among them.
    pub sent: usize,
    pub waits: usize,
    /// Letters it refused, which are in the drafts.
    pub refused: usize,
    pub new: usize,
    /// Messages that came and were read on the board, or are the member's own.
    pub seen: usize,
    /// Older messages that went from here to make room, or for being too old.
    pub cleared: usize,
    /// Messages that are still on the board.
    pub left: usize,
    /// Why it ended early, or empty.
    pub wrong: String,
    /// The board no longer knows the key.
    pub unknown: bool,
}

fn short(text: &str) -> String {
    crate::charset::one_line(text).chars().take(MOST_WORDS).collect()
}

/// Takes apart what the member pasted.
pub fn given(text: &str) -> Result<Given> {
    let odd = || Error("Copy the whole line from your board's Offline mail page. It looks like https://bbs.example/mailer#ABCD2345".into());
    let url = Url::parse(text.trim()).map_err(|_| odd())?;
    let code: String = url.fragment().unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase();
    let sound = matches!(url.scheme(), "http" | "https") && url.username().is_empty() && url.password().is_none() && url.query().is_none();
    if !sound || code.is_empty() || code.len() > 40 || !url.path().ends_with("/mailer") {
        return Err(odd());
    }
    let plain = url.scheme() == "http";
    if plain && !at_home(&url) {
        return wrong("That address has no protection (http), so NoCarrier will not send a key there. Use the board's https address");
    }
    let host = url.host_str().unwrap_or_default().to_string();
    let mut url = url;
    url.set_fragment(None);
    Ok(Given { address: url.to_string(), code, host, plain })
}

/// This computer, or an address on a home network given as numbers: a name could lead anywhere.
fn at_home(url: &Url) -> bool {
    let ip: IpAddr = match url.host() {
        Some(Host::Ipv4(ip)) => ip.into(),
        Some(Host::Ipv6(ip)) => ip.into(),
        Some(Host::Domain(name)) => return name == "localhost",
        None => return false,
    };
    is_home(ip)
}

/// A number that is good only on this computer or a home network.
pub(crate) fn is_home(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00 || (ip.segments()[0] & 0xffc0) == 0xfe80,
    }
}

/// The board's own words in a refusal. What stands in front of a board, a guard or a proxy, has none in this form.
fn own_words(reply: &Reply) -> Option<String> {
    serde_json::from_slice::<Value>(&reply.body).ok()?["detail"].as_str().map(short).filter(|words| !words.is_empty() && words != "Not Found")
}

/// The board does not know the key.
fn unknown(reply: &Reply) -> bool {
    reply.status == 401 && own_words(reply).is_some()
}

/// What a board's refusal means: its own words where it has some.
fn refusal(reply: &Reply) -> Error {
    Error(match (reply.status, own_words(reply)) {
        (401, Some(_)) => "The board does not know this NoCarrier any more. Connect to it again".into(),
        (_, Some(words)) => words,
        (404, _) => "There is no way in for NoCarrier at that address. The board may have an older Reframe, or its SysOp may not allow it".into(),
        (300..=399, _) => "That address sends callers on to another one. Make a new code on the board's Offline mail page".into(),
        (401 | 403, _) => "The board turned this call away. Its SysOp may know why".into(),
        (429, _) => "The board says that was too often. Try again in a few minutes".into(),
        (status, _) => format!("The board answered with error {status}"),
    })
}

fn words<T: for<'a> Deserialize<'a>>(reply: &Reply) -> Result<T> {
    if reply.status != 200 {
        return Err(refusal(reply));
    }
    serde_json::from_slice(&reply.body).map_err(|_| Error(NOT_REFRAME.into()))
}

/// Asks a board what it is: the short name its packets have now.
fn hello(line: &impl Line, address: &str) -> Result<String> {
    let said: Value = words(&line.ask(Ask { address, what: "", key: None, body: None })?)?;
    match (said["mailer"].as_u64(), said["packet"].as_str()) {
        (Some(SPEAKS), Some(code)) if !code.is_empty() => Ok(code.to_uppercase()),
        (Some(n), _) if n != SPEAKS => wrong("The board is newer than this NoCarrier. Get the newest NoCarrier"),
        _ => wrong(NOT_REFRAME),
    }
}

/// Whose code this is. It can still be used afterwards.
pub fn look(line: &impl Line, given: &Given) -> Result<Who> {
    hello(line, &given.address)?;
    let body = json!({ "code": given.code, "program": "NoCarrier", "look": true });
    let who: Who = words(&line.ask(Ask { address: &given.address, what: "/connect", key: None, body: Some(Body::Words(body)) })?)?;
    if who.member.trim().is_empty() || who.name.trim().is_empty() || !qwk::fits_a_name(&who.packet.to_uppercase()) { wrong(NOT_REFRAME) } else { Ok(who) }
}

/// Swaps the code for a key. `computer` is what the board calls this one in its list.
pub fn connect(line: &impl Line, given: &Given, computer: &str) -> Result<String> {
    let body = json!({ "code": given.code, "program": "NoCarrier", "computer": computer });
    let said: Value = words(&line.ask(Ask { address: &given.address, what: "/connect", key: None, body: Some(Body::Words(body)) })?)?;
    said["key"].as_str().filter(|key| !key.is_empty() && key.len() <= 500 && key.chars().all(|c| c.is_ascii_graphic())).map(Into::into).ok_or_else(|| Error(NOT_REFRAME.into()))
}

/// Tells the board to forget a key.
pub fn leave(line: &impl Line, address: &str, key: &str) -> Result<()> {
    let reply = line.ask(Ask { address, what: "/leave", key: Some(key), body: Some(Body::Words(json!({}))) })?;
    if matches!(reply.status, 200 | 204) || unknown(&reply) { Ok(()) } else { Err(refusal(&reply)) }
}

// ---- what the window's buttons do ---------------------------------------------------------------------------

/// Whose code the member pasted, and which boards here it may be: nothing is connected yet.
pub fn ask_who(line: &impl Line, mail: &impl Shared, text: &str) -> Result<(Given, Who, Vec<i64>)> {
    let given = given(text)?;
    let who = look(line, &given)?;
    let alike = mail.with(|store| store.alike("qwk", &who.board()))?;
    Ok((given, who, alike))
}

/// Connects. Gives the board, and whether its key is still there next time.
pub fn join(line: &impl Line, mail: &impl Shared, keys: &impl Keys, (given, who): (&Given, &Who), computer: &str, whose: Option<Whose>) -> Result<(i64, bool)> {
    let key = connect(line, given, computer)?;
    let account = format!("{} at {}", who.member, given.address);
    let way = Way { address: given.address.clone(), account, ..Default::default() };
    let (board, old) = match mail.with(|store| store.connect(&who.board(), &way, whose)) {
        Ok(done) => done,
        Err(why) => {
            let _ = leave(line, &given.address, &key);           // a key nobody has would stay in the board's list
            return Err(why);
        }
    };
    if let Some(old) = old {
        let_go(line, keys, &old);
    }
    Ok((board, keys.keep(&way.account, &key)))
}

/// Forgets a line, at both ends. Gives whether the board heard it: one by FTP has nothing to forget.
pub(crate) fn let_go(line: &impl Line, keys: &impl Keys, way: &Way) -> bool {
    let told = !way.on_the_web() || keys.get(&way.account).is_some_and(|key| leave(line, &way.address, &key).is_ok());
    keys.forget(&way.account);
    told
}

/// Calls a board, of either kind, with what is kept for it.
pub fn ring(line: &impl Line, net: &impl Net, mail: &impl Shared, keys: &impl Keys, board: i64, now: &str, tell: &dyn Fn(String)) -> Result<Called> {
    let Some(way) = mail.with(|store| store.way(board))? else { return wrong("That board is not connected") };
    match keys.get(&way.account) {
        Some(key) if way.on_the_web() => call(line, mail, board, &key, now, tell),
        Some(password) => ftp::call(net, mail, board, &way, password, now, tell),
        None => {
            let what = if way.on_the_web() { "no key" } else { "no password" };
            Ok(Called { board, name: way.name, wrong: format!("This computer has {what} for the board any more. Connect to it again"), unknown: true, ..Default::default() })
        }
    }
}

/// Disconnects a board at both ends. Gives whether the board heard it.
pub fn part(line: &impl Line, mail: &impl Shared, keys: &impl Keys, board: i64) -> Result<bool> {
    let Some(way) = mail.with(|store| store.way(board))? else { return Ok(true) };
    let told = let_go(line, keys, &way);
    mail.with(|store| store.disconnect(board))?;
    Ok(told)
}

// ---- a call -------------------------------------------------------------------------------------------------

/// Calls a board: what waits in the outbox goes first, then what is new comes. `tell` hears what it is doing. What was done before
/// something went wrong stays done, and is in the answer.
pub fn call(line: &impl Line, mail: &impl Shared, board: i64, key: &str, now: &str, tell: &dyn Fn(String)) -> Result<Called> {
    let Some(way) = mail.with(|store| store.way(board))? else { return wrong("That board is not connected") };
    let mut out = Called { board, name: way.name.clone(), ..Default::default() };
    let mut run = || -> Result<()> {
        tell(format!("Calling {}", way.name));
        let code = hello(line, &way.address)?;
        if code != way.code {
            return wrong(format!("The board at that address calls itself {code} now, and it was {}. If that is right, disconnect it and connect again", way.code));
        }
        mail.with(|store| store.calling(board))?;
        let asked = |what, body| line.ask(Ask { address: &way.address, what, key: Some(key), body: Some(body) });
        let kept = send(&asked, mail, board, now, tell, &mut out)?;
        get(&asked, mail, board, &way.code, tell, &mut out)?;
        kept
    };
    match run() {
        Ok(()) => mail.with(|store| store.called(board, now, out.left == 0))?,
        Err(why) => out.wrong = why.0,
    }
    Ok(out)
}

/// A reply that is a refusal: `unknown` is set when it is of the key itself.
fn refused(reply: &Reply, out: &mut Called) -> Error {
    out.unknown = unknown(reply);
    refusal(reply)
}

/// Sends the outbox. The answer inside is what is wrong with the letters themselves, when mail can be got all the same.
fn send(asked: &impl Fn(&'static str, Body) -> Result<Reply>, mail: &impl Shared, board: i64, now: &str, tell: &dyn Fn(String), out: &mut Called) -> Result<Result<()>> {
    #[derive(Deserialize)]
    struct One {
        state: String,
        #[serde(default)]
        why: String,
    }
    #[derive(Deserialize)]
    struct All {
        replies: Vec<One>,
    }
    for _ in 0..MOST_ROUNDS {
        let packed = mail.with(|store| {
            let packed = store.pack_for_line(board)?;
            if let Some(packed) = &packed {
                store.trying(&packed.letters, now)?;
            }
            Ok(packed)
        })?;
        let Some(mut packed) = packed else { break };
        let count = packed.letters.len();
        tell(format!("Sending {count} {}", if count == 1 { "reply" } else { "replies" }));
        let reply = asked("/send", Body::File(std::mem::take(&mut packed.data)))?;
        if (400..500).contains(&reply.status) {                  // it looked at the file and used none of it
            mail.with(|store| store.not_sent(&packed.letters))?;
            let why = refused(&reply, out);
            return if matches!(reply.status, 400 | 413) { Ok(Err(why)) } else { Err(why) };
        }
        let all: All = words(&reply)?;
        if all.replies.len() != count {
            return wrong("The board did not say what became of each reply. They stay in the outbox");
        }
        let mut said = Vec::with_capacity(count);
        for one in &all.replies {
            said.push(match one.state.as_str() {
                "posted" | "again" => Said::Has,
                "waiting" => Said::Waits,
                "refused" => Said::Refused(""),
                _ => return wrong("The board did not say what became of each reply. They stay in the outbox"),
            });
        }
        let whys: Vec<String> = all.replies.iter().map(|one| if one.why.trim().is_empty() { "The board did not take it, and did not say why".into() } else { short(&one.why) }).collect();
        for (said, why) in said.iter_mut().zip(&whys) {
            if let Said::Refused(words) = said {
                *words = why;
            }
        }
        mail.with(|store| store.answered(&packed, &said))?;
        out.refused += said.iter().filter(|s| matches!(s, Said::Refused(_))).count();
        out.waits += said.iter().filter(|s| **s == Said::Waits).count();
        out.sent += said.iter().filter(|s| !matches!(s, Said::Refused(_))).count();
    }
    Ok(Ok(()))
}

/// Gets all there is: what is new, what was read on the board and what is the member's own. A board starts some days back when it is
/// told `back`, so that goes with each question until one has said that it sends all. An older one takes no notice, and sends what is new.
fn get(asked: &impl Fn(&'static str, Body) -> Result<Reply>, mail: &impl Shared, board: i64, code: &str, tell: &dyn Fn(String), out: &mut Called) -> Result<()> {
    let mut last = String::new();
    let mut whole = mail.with(|store| store.whole(board))?;
    for _ in 0..MOST_ROUNDS {
        tell(if out.new == 0 { "Getting new mail".into() } else { format!("Getting more mail, {} new so far", out.new) });
        let reply = asked("/get", Body::Words(json!({ "everything": true, "back": !whole })))?;
        if reply.status != 200 {
            return Err(refused(&reply, out));
        }
        let header = |name: &str| reply.headers.get(name).map(String::as_str).unwrap_or_default();
        if !whole && header("x-everything") == "true" {
            mail.with(|store| store.set_whole(board))?;           // now, not when it is stored: a packet that is lost here waits there, and comes again
            whole = true;
        }
        let packet = qwk::open(&reply.body).map_err(|_| Error("What came from the board was no packet. It is still there for the next call".into()))?;
        if packet.board.code != code {
            return wrong(format!("The board sent a packet of {}, so it was not used", packet.board.code));
        }
        if packet.damaged {
            return wrong("The packet came damaged, so it was not used. It is still there for the next call");
        }
        let (name, count) = (header("x-packet").to_string(), packet.messages.len());
        let taken = mail.with(|store| store.take("qwk", &packet, Some(Whose::Line(board))))?;
        (out.new, out.seen, out.cleared, out.left) = (out.new + taken.new, out.seen + taken.seen, out.cleared + taken.cleared, header("x-left").parse().unwrap_or(0));
        if count == 0 {
            break;
        }
        let had = asked("/have", Body::Words(json!({ "packet": name })))?;
        if !matches!(had.status, 200 | 204 | 409) {
            return Err(refused(&had, out));
        }
        if out.left == 0 || name == last {                       // one that comes twice would come for ever
            break;
        }
        last = name;
    }
    Ok(())
}