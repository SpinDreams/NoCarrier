//! The line to any other make of board: it has the member's packet as CODE.QWK in the root of its FTP server, and takes CODE.REP there.
//! Synchronet does so, and Mystic where its SysOp turned FTP on. docs/connecting.md has what is asked of a board. How a connection
//! is made and protected is a `Net`: the program has the real one, and tests one without protection.
//!
//! It is the member's own password, so there is no second try by itself with one, and a board counts each time it is used as a call.

use crate::line::{Called, Keys, Line, Shared};
use crate::store::{Said, Way, Whose};
use crate::unzip::MOST_FILE;
use crate::{line, qwk, wrong, Board, Error, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};
use url::Url;

/// Seconds a board has for an answer, and for one it makes a packet or posts replies for. Synchronet gives itself ten minutes.
const SOON: u64 = 60;
const LATER: u64 = 660;
/// Seconds a board has to call back.
const BACK: u64 = 30;
/// Letters in one line of an answer, and lines.
const MOST_LINE: usize = 4096;
const MOST_LINES: usize = 1000;
const MOST_LIST: u64 = 4 << 20;
const NOT_FTP: &str = "What answered there is no FTP server";

/// How a connection is made.
pub trait Net {
    type Wire: Read + Write;
    fn dial(&self, host: &str, port: u16) -> Result<Self::Wire>;
    /// Protects it. `cert` is the certificate the member said yes to, or empty.
    fn protect(&self, wire: Self::Wire, host: &str, cert: &[u8]) -> std::result::Result<Self::Wire, Unsafe>;
    /// Waits on a port of its own for the board to call back, at the address this connection has here. Gives the board's address too.
    fn listen(&self, beside: &Self::Wire) -> Result<(TcpListener, IpAddr)>;
    /// The connection the board makes to it.
    fn called_back(&self, ear: TcpListener, board: IpAddr, seconds: u64) -> Result<Self::Wire>;
    /// How many seconds it may stay silent.
    fn patience(&self, wire: &Self::Wire, seconds: u64);
    /// Says that nothing more goes over it.
    fn end(&self, wire: &mut Self::Wire) -> std::io::Result<()>;
}

/// Why a connection is not protected.
pub enum Unsafe {
    /// Nobody vouches for this certificate: the board made it itself, or it is not the board.
    Cert(Vec<u8>),
    /// The two know no protection in common, or what the board has does not work.
    Unfit(String),
    /// The line broke, which says nothing of the board.
    Broken(Error),
}

/// `Net::listen` for an ordinary connection.
pub fn listen(beside: &TcpStream) -> std::io::Result<(TcpListener, IpAddr)> {
    Ok((TcpListener::bind((beside.local_addr()?.ip(), 0))?, beside.peer_addr()?.ip()))
}

/// `Net::called_back` for one, unless `stop` says so meanwhile. Somebody else who calls is not let in.
pub fn called_back(ear: &TcpListener, board: IpAddr, seconds: u64, stop: impl Fn() -> bool) -> std::io::Result<TcpStream> {
    ear.set_nonblocking(true)?;
    let start = Instant::now();
    while !stop() && start.elapsed() < Duration::from_secs(seconds) {
        match ear.accept() {
            Ok((wire, who)) if who.ip() == board => {
                wire.set_nonblocking(false)?;
                return Ok(wire);
            }
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(e),
        }
    }
    Err(ErrorKind::TimedOut.into())
}

/// What tells a board where to call back. A router can put its own address in, but only where it can read the line. Where it cannot, the
/// board would get one that leads nowhere, and Synchronet notes that down as an attack by the member.
pub fn call_me(here: SocketAddr, board: IpAddr, plain: bool) -> Result<(&'static str, String)> {
    if !plain && line::is_home(here.ip()) && !line::is_home(board) {
        return wrong("The board cannot call back to this computer, as it is behind a router and the line is protected. Choose passive");
    }
    Ok(match here {
        SocketAddr::V4(here) => {
            let [a, b, c, d] = here.ip().octets();
            ("PORT", format!("{a},{b},{c},{d},{},{}", here.port() / 256, here.port() % 256))
        }
        SocketAddr::V6(here) => ("EPRT", format!("|2|{}|{}|", here.ip(), here.port())),
    })
}

/// What the member typed and chose.
#[derive(Clone, Deserialize)]
pub struct Typed {
    pub host: String,
    /// Empty for the usual one.
    pub port: String,
    pub name: String,
    pub password: String,
    pub care: Care,
    pub active: bool,
}

/// How a line is protected.
#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Care {
    /// It begins without, and is protected before the name and the password go: FTPS as most boards have it.
    Ftps,
    /// It is protected from its first word, on a port of its own.
    Implicit,
    Ftp,
}

/// What it takes to get in.
#[derive(Clone, PartialEq)]
pub struct Door {
    /// Its name or its numbers, and :port where that is not 21.
    pub host: String,
    pub name: String,
    pub password: String,
    /// The member said yes to a line without protection.
    pub plain: bool,
    /// Protected from its first word.
    pub implicit: bool,
    /// The board calls back for each file. Else this computer makes that connection too, which is called passive.
    pub active: bool,
    /// The certificate the member said yes to, or empty.
    pub cert: Vec<u8>,
}

/// What came of knocking on a board's door.
#[derive(Debug, PartialEq)]
pub enum Met {
    /// It has no protection, or this is what is wrong with it. The password was not sent.
    Plain(String),
    /// Nobody vouches for its certificate. The password was not sent.
    Cert(Vec<u8>),
    /// It did not let the member in, and why.
    Out(Error),
    /// The password is right. The short name its packets have, or empty when it does not show one.
    In(String),
}

/// Takes what the member typed.
pub fn door(typed: &Typed) -> Result<Door> {
    let (host, port, name, password) = (typed.host.trim(), typed.port.trim(), typed.name.trim(), &typed.password[..]);
    let host = host.strip_prefix("ftp://").or_else(|| host.strip_prefix("ftps://")).unwrap_or(host).trim_end_matches('/');
    let url = Url::parse(&format!("ftp://{host}")).ok().filter(|url| {
        url.host().is_some() && url.path() == "/" && url.username().is_empty() && url.password().is_none() && url.query().is_none() && url.fragment().is_none()
    });
    let Some(url) = url else { return wrong("That is not an address. It looks like bbs.example, or bbs.example:2121 for another port") };
    if name.is_empty() || password.is_empty() {
        return wrong("Fill in your name and your password on that board");
    }
    if [name, password].iter().any(|text| text.chars().any(char::is_control)) {
        return wrong("There is something in the name or the password that cannot be typed");
    }
    let chosen = match port.parse::<u16>() {
        Ok(port) if port > 0 => Some(port),
        _ if port.is_empty() => None,
        _ => return wrong("A port is a number from 1 to 65535. Leave it empty for the usual one"),
    };
    if chosen.is_some() && url.port().is_some_and(|port| Some(port) != chosen) {
        return wrong("The address has another port in it. Say it in one place only");
    }
    let implicit = typed.care == Care::Implicit;
    let host = match chosen.or(url.port()).unwrap_or(if implicit { 990 } else { 21 }) {
        21 => url.host_str().unwrap_or_default().into(),
        port => format!("{}:{port}", url.host_str().unwrap_or_default()),
    };
    Ok(Door { host, name: name.into(), password: password.into(), plain: typed.care == Care::Ftp, implicit, active: typed.active, cert: vec![] })
}

impl Door {
    /// What a board's address is in the store. Its first word says whether the line is protected.
    pub fn address(&self) -> String {
        format!("{}://{}", if self.plain { "ftp" } else { "ftps" }, self.host)
    }

    fn of(way: &Way, password: String) -> Self {
        let (scheme, host) = way.address.split_once("://").unwrap_or_default();
        Door { host: host.into(), name: way.login.clone(), password, plain: scheme == "ftp", implicit: way.implicit, active: way.active, cert: way.cert.clone() }
    }

    fn place(&self) -> (&str, u16) {
        match self.host.rsplit_once(':') {
            Some((host, port)) if !host.is_empty() && port.parse::<u16>().is_ok() && !self.host.ends_with(']') => (host, port.parse().unwrap_or(21)),
            _ => (&self.host, 21),
        }
    }
}

// ---- what the two say to each other -------------------------------------------------------------------------

struct Answer {
    code: u16,
    words: String,
}

impl Answer {
    fn good(&self) -> bool {
        (200..300).contains(&self.code)
    }

    fn error(&self) -> Error {
        let words: String = self.words.trim().trim_end_matches('.').chars().filter(|c| !c.is_control()).take(300).collect();
        Error(if words.is_empty() { format!("The board answered with error {}", self.code) } else { format!("The board said: {words}") })
    }
}

/// What came of a file for the board.
enum Stored {
    Has,
    /// It surely has nothing.
    Not(Error),
    /// The line broke when it could have the whole file.
    Unsure(Error),
}

/// What came of asking for a file.
enum Fetched {
    /// All that came, and what went wrong after that, if anything did.
    File(Vec<u8>, Option<Error>),
    Not(Answer),
}

/// The second connection: it is there, or the board has yet to call back.
enum Side<W> {
    Here(W),
    Due(TcpListener, IpAddr),
}

/// A line that is open, and the member is let in.
struct Session<'a, N: Net> {
    net: &'a N,
    door: &'a Door,
    wire: N::Wire,
}

enum Opened<'a, N: Net> {
    In(Session<'a, N>),
    Not(Met),
}

fn broke(e: std::io::Error) -> Error {
    Error(match e.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => "The board did not answer in time".into(),
        ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::BrokenPipe => "The line to the board broke".into(),
        _ => format!("The line to the board broke: {e}"),
    })
}

impl<'a, N: Net> Session<'a, N> {
    fn open(net: &'a N, door: &'a Door) -> Result<Opened<'a, N>> {
        let (host, port) = door.place();
        let mut session = Session { net, door, wire: net.dial(host, port)? };
        net.patience(&session.wire, SOON);
        if door.implicit {
            session = match session.protect()? {
                Ok(session) => session,
                Err(Met::Plain(_)) => return wrong("The board does not begin with protection on that port. Try FTPS as most boards have it"),
                Err(met) => return Ok(Opened::Not(met)),
            };
        }
        let mut hello = session.answer()?;
        while hello.code == 120 {                                // it will be there soon
            hello = session.answer()?;
        }
        if !hello.good() {
            return Err(hello.error());
        }
        if !door.plain && !door.implicit {
            if session.ask("AUTH", "TLS")?.code != 234 {
                return Ok(Opened::Not(Met::Plain(String::new())));
            }
            session = match session.protect()? {
                Ok(session) => session,
                Err(met) => return Ok(Opened::Not(met)),
            };
        }
        if !door.plain {
            session.ask("PBSZ", "0")?;
            // from the first word on it is meant to protect the files as well, and some do not know the question then
            if !session.ask("PROT", "P")?.good() && !door.implicit {
                return Ok(Opened::Not(Met::Plain("It protects the password and not the mail".into())));
            }
        }
        let mut said = session.ask("USER", &door.name)?;
        if said.code == 331 {
            said = session.ask("PASS", &door.password)?;
        }
        if !said.good() {
            return Ok(Opened::Not(Met::Out(said.error())));
        }
        session.ask("TYPE", "I")?;
        Ok(Opened::In(session))
    }

    /// Protects the line, or gives what is in the way.
    fn protect(self) -> Result<std::result::Result<Self, Met>> {
        let Session { net, door, wire } = self;
        match net.protect(wire, door.place().0, &door.cert) {
            Ok(wire) => Ok(Ok(Session { net, door, wire })),
            Err(Unsafe::Cert(cert)) => Ok(Err(Met::Cert(cert))),
            Err(Unsafe::Unfit(why)) => Ok(Err(Met::Plain(why))),
            Err(Unsafe::Broken(why)) => Err(why),
        }
    }

    fn line(&mut self) -> Result<String> {
        let (mut out, mut one) = (Vec::new(), [0]);
        loop {
            match self.wire.read(&mut one) {
                Ok(0) => return wrong("The board hung up"),
                Ok(_) if one[0] == b'\n' => return Ok(String::from_utf8_lossy(&out).trim_end().into()),
                Ok(_) if out.len() < MOST_LINE => out.push(one[0]),
                Ok(_) => return wrong(NOT_FTP),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(broke(e)),
            }
        }
    }

    /// The next answer. One of many lines has a - after its number, and ends with a line that has the number and a space.
    fn answer(&mut self) -> Result<Answer> {
        let mut row = self.line()?;
        let code = row.get(..3).and_then(|n| n.parse().ok()).filter(|n| (100..600).contains(n)).ok_or(Error(NOT_FTP.into()))?;
        if row.as_bytes().get(3) == Some(&b'-') {
            let (mut left, number) = (MOST_LINES, row[..3].to_string());
            while row.get(..3) != Some(&number) || row.as_bytes().get(3) == Some(&b'-') {
                left -= 1;
                if left == 0 {
                    return wrong(NOT_FTP);
                }
                row = self.line()?;
            }
        }
        Ok(Answer { code, words: row.get(4..).unwrap_or_default().into() })
    }

    /// Says something, and gives the answer. Mystic ends a file with two answers, 226 both: the second one is passed over here.
    fn ask(&mut self, what: &str, with: &str) -> Result<Answer> {
        let row = if with.is_empty() { format!("{what}\r\n") } else { format!("{what} {with}\r\n") };
        self.wire.write_all(row.as_bytes()).and_then(|_| self.wire.flush()).map_err(broke)?;
        loop {
            let answer = self.answer()?;
            if !matches!(answer.code, 225 | 226) {
                return Ok(answer);
            }
        }
    }

    /// A second connection, for a file. It goes to the board itself, whatever address the board gives for it. It is made at once, as
    /// Mystic waits for it before it answers anything else.
    fn side(&mut self) -> Result<Side<N::Wire>> {
        if self.door.active {
            return self.ear();
        }
        let odd = || Error("The board did not say where to get the file".into());
        let long = self.ask("EPSV", "")?;
        let port: u16 = if long.code == 229 {
            // (|||6446|), with any sign for |
            let inside = long.words.split_once('(').map(|(_, rest)| rest).ok_or_else(odd)?;
            let sign = inside.chars().next().ok_or_else(odd)?;
            inside.split(sign).nth(3).and_then(|port| port.parse().ok()).ok_or_else(odd)?
        } else {
            let short = self.ask("PASV", "")?;
            if short.code != 227 {
                return Err(short.error());
            }
            let numbers: Vec<u16> = short.words.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
            match numbers[..] {
                [.., high @ 0..=255, low @ 0..=255] if numbers.len() >= 6 => high * 256 + low,
                _ => return Err(odd()),
            }
        };
        self.net.dial(self.door.place().0, port).map(Side::Here)
    }

    /// The same the other way round: tells the board where it can call back.
    fn ear(&mut self) -> Result<Side<N::Wire>> {
        let (ear, board) = self.net.listen(&self.wire)?;
        let here = ear.local_addr().map_err(broke)?;
        let (what, with) = call_me(here, board, self.door.plain)?;
        let said = self.ask(what, &with)?;
        if !said.good() || said.code == 202 {
            return wrong(format!("{}. It will not call back, so try passive", said.error().0.trim_end_matches('.')));
        }
        Ok(Side::Due(ear, board))
    }

    /// The second connection, once the board has begun with the file.
    fn ready(&self, side: Side<N::Wire>) -> Result<N::Wire> {
        let side = match side {
            Side::Here(side) => side,
            Side::Due(ear, board) => self.net.called_back(ear, board, BACK)?,
        };
        self.net.patience(&side, SOON);
        if self.door.plain {
            return Ok(side);
        }
        // on Synchronet both have the one certificate; for another one the member would have to say yes in the middle of a call
        self.net.protect(side, self.door.place().0, &self.door.cert).map_err(|why| match why {
            Unsafe::Cert(_) => Error("The board has another certificate for its files".into()),
            Unsafe::Unfit(why) => Error(why),
            Unsafe::Broken(why) => why,
        })
    }

    /// Asks for a file, or for the list.
    fn fetch(&mut self, what: &str, name: &str, most: u64) -> Result<Fetched> {
        let side = self.side()?;
        self.net.patience(&self.wire, LATER);
        let start = self.ask(what, name)?;
        if !(100..200).contains(&start.code) {
            self.net.patience(&self.wire, SOON);
            return Ok(Fetched::Not(start));
        }
        let mut side = self.ready(side)?;
        self.net.patience(&side, LATER);
        let mut data = Vec::new();
        // many boards end a protected file without the word for it: whether it came whole, the file itself tells
        let mut trouble = match Read::by_ref(&mut side).take(most + 1).read_to_end(&mut data) {
            Err(e) if e.kind() != ErrorKind::UnexpectedEof => Some(broke(e)),
            _ => None,
        };
        drop(side);
        if data.len() as u64 > most {
            return wrong("The board sent more than a packet can be");
        }
        self.net.patience(&self.wire, SOON);
        match self.answer() {
            Ok(end) if end.good() => {}
            Ok(end) => trouble = Some(end.error()),
            Err(why) => trouble = trouble.or(Some(why)),
        }
        Ok(Fetched::File(data, trouble))
    }

    /// The short name of the board's packets: that of the one packet it shows.
    fn code(&mut self) -> Result<String> {
        let Fetched::File(list, None) = self.fetch("LIST", "", MOST_LIST)? else { return Ok(String::new()) };
        let mut found: Vec<String> = String::from_utf8_lossy(&list).lines().filter_map(|row| short_name(row.split_whitespace().last()?, true)).collect();
        found.sort();
        found.dedup();
        Ok(if found.len() == 1 { found.remove(0) } else { String::new() })
    }

    /// The packet, as `fetch` gives it, or None when there is nothing new.
    fn packet(&mut self, code: &str) -> Result<Option<(Vec<u8>, Option<Error>)>> {
        match self.fetch("RETR", &format!("{code}.qwk"), MOST_FILE)? {
            Fetched::File(data, None) if data.is_empty() => Ok(None),
            Fetched::File(data, trouble) => Ok(Some((data, trouble))),
            // Synchronet: "No QWK packet created (no new messages)"
            Fetched::Not(no) if no.code == 550 && ["no new messages", "no qwk packet"].iter().any(|words| no.words.to_lowercase().contains(words)) => Ok(None),
            Fetched::Not(no) => Err(no.error()),
        }
    }

    fn replies(&mut self, code: &str, data: &[u8]) -> Stored {
        let begun = self.side().and_then(|side| {
            let start = self.ask("STOR", &format!("{code}.rep"))?;
            if !(100..200).contains(&start.code) {
                return Err(start.error());
            }
            self.ready(side).inspect_err(|_| {
                let _ = self.answer();                           // that it got no file
            })
        });
        let mut side = match begun {
            Ok(side) => side,
            Err(why) => return Stored::Not(why),
        };
        let sent = side.write_all(data).and_then(|_| side.flush()).and_then(|_| self.net.end(&mut side)).map_err(broke);
        self.net.patience(&self.wire, LATER);
        let end = self.answer();
        self.net.patience(&self.wire, SOON);
        drop(side);                                              // not before the answer: what the board still says there would break it off
        match (end, sent) {
            (Ok(end), _) if !end.good() => Stored::Not(end.error()),
            (Ok(_), Ok(())) => Stored::Has,
            (_, Err(why)) | (Err(why), _) => Stored::Unsure(why),
        }
    }

    fn leave(mut self) {
        self.net.patience(&self.wire, 5);
        let _ = self.ask("QUIT", "");
    }
}

/// A board's short name from what its packet is called, or what the member typed for it.
fn short_name(text: &str, whole: bool) -> Option<String> {
    let text = text.trim().to_uppercase();
    let code = match text.strip_suffix(".QWK") {
        Some(code) => code,
        None if whole => return None,
        None => &text,
    };
    qwk::fits_a_name(code).then(|| code.to_string())
}

// ---- what the window's buttons do ---------------------------------------------------------------------------

/// Tries the door: the board, its protection and the password.
pub fn knock(net: &impl Net, door: &Door) -> Result<Met> {
    match Session::open(net, door)? {
        Opened::Not(met) => Ok(met),
        Opened::In(mut session) => {
            let code = session.code()?;
            session.leave();
            Ok(Met::In(code))
        }
    }
}

/// What there is to say of a board before its first packet came. `code` is what the member typed when it did not show one.
pub fn about(door: &Door, code: &str) -> Result<Board> {
    let Some(code) = short_name(code, false) else { return wrong("That cannot be a packet name. It has up to 8 letters, as in OLDMILL.QWK") };
    Ok(Board { code, name: door.host.clone(), member: door.name.clone(), ..Default::default() })
}

/// What the window was told of a board, until it is connected. The password and the certificate wait here, and are not sent back to it.
#[derive(Default)]
pub struct Visit {
    door: Option<Door>,
    about: Option<Board>,
}

impl Visit {
    /// Tries what the member typed. `yes` is what they said yes to after the last try: "plain", "cert" or nothing. Gives what to ask
    /// them now, or the board.
    pub fn knock(&mut self, net: &impl Net, mail: &impl Shared, mut door: Door, yes: &str) -> Result<Value> {
        let before = std::mem::take(self).door.filter(|before| before.host == door.host);
        door.plain |= yes == "plain";
        if yes == "cert" {
            door.cert = before.map(|before| before.cert).unwrap_or_default();
        }
        let met = knock(net, &door)?;
        if let Met::Cert(cert) = &met {
            door.cert = cert.clone();
        }
        let host = door.host.clone();
        self.door = Some(door);
        match met {
            Met::Out(why) => Err(why),
            Met::Plain(why) => Ok(json!({ "ask": "plain", "host": host, "why": why })),
            Met::Cert(_) => Ok(json!({ "ask": "cert", "host": host })),
            Met::In(code) if code.is_empty() => Ok(json!({ "ask": "code", "host": host })),
            Met::In(code) => self.called(mail, &code),
        }
    }

    /// Takes the short name of its packets, and gives the board: with it those here that have the same one.
    pub fn called(&mut self, mail: &impl Shared, code: &str) -> Result<Value> {
        let about = about(self.door.as_ref().ok_or_else(again)?, code)?;
        let alike = mail.with(|store| store.alike("qwk", &about))?;
        self.about = Some(about.clone());
        Ok(json!({ "host": about.name, "board": about, "alike": alike }))
    }

    pub fn join(&mut self, line: &impl Line, mail: &impl Shared, keys: &impl Keys, whose: Option<Whose>) -> Result<(i64, bool)> {
        match std::mem::take(self) {
            Visit { door: Some(door), about: Some(about) } => join(line, mail, keys, &door, &about, whose),
            _ => Err(again()),
        }
    }
}

fn again() -> Error {
    Error("Fill in the board's address again".into())
}

/// Connects. Gives the board, and whether its password is still there next time.
pub fn join(line: &impl Line, mail: &impl Shared, keys: &impl Keys, door: &Door, about: &Board, whose: Option<Whose>) -> Result<(i64, bool)> {
    let way = Way { code: about.code.clone(), name: about.name.clone(), account: format!("{} at {}", door.name, door.address()), address: door.address(), login: door.name.clone(), implicit: door.implicit, active: door.active, cert: door.cert.clone() };
    let (board, old) = mail.with(|store| store.connect(about, &way, whose))?;
    if let Some(old) = old {
        line::let_go(line, keys, &old);
    }
    Ok((board, keys.keep(&way.account, &door.password)))
}

/// Calls a board: what waits in the outbox goes, and its packet comes. What was done before something went wrong stays done, and is in
/// the answer.
pub fn call(net: &impl Net, mail: &impl Shared, board: i64, way: &Way, password: String, now: &str, tell: &dyn Fn(String)) -> Result<Called> {
    let mut out = Called { board, name: way.name.clone(), ..Default::default() };
    let door = Door::of(way, password);
    let mut run = || -> Result<()> {
        mail.with(|store| store.calling(board))?;
        let left = take_landed(mail, board, &mut out);
        tell(format!("Calling {}", way.name));
        let mut session = match Session::open(net, &door)? {
            Opened::In(session) => session,
            Opened::Not(Met::Cert(_) | Met::In(_)) => {
                return wrong("The board shows another certificate than the one you said yes to, so your password was not sent. If its SysOp has a new one, disconnect the board and connect it again")
            }
            Opened::Not(Met::Out(why)) => return wrong(format!("{}. If you have a new password there, disconnect the board and connect it again", why.0)),
            Opened::Not(Met::Plain(why)) => {
                let why = if why.is_empty() { why } else { format!(" ({why})") };
                return wrong(format!("The line to this board was protected, and now it is not{why}, so your password was not sent. If its SysOp changed that, disconnect the board and connect it again"));
            }
        };
        let sent = send(&mut session, mail, board, &way.code, now, tell, &mut out)?;
        tell("Getting new mail".into());
        let got = session.packet(&way.code)?;
        session.leave();
        if let Some((data, trouble)) = got {
            match (qwk::open(&data), trouble) {
                (Err(_), Some(why)) => return Err(why),          // half a packet. The board still has it
                (Err(why), None) => {
                    mail.with(|store| store.land(board, &data))?;
                    return wrong(format!("The board sent something NoCarrier cannot open. {}. It is kept, for a newer NoCarrier to try", why.0));
                }
                (Ok(_), _) => mail.with(|store| store.land(board, &data))?,
            }
            take_landed(mail, board, &mut out)?;
        }
        sent.and(left)
    };
    match run() {
        Ok(()) => mail.with(|store| store.called(board, now, true))?,
        Err(why) => out.wrong = why.0,
    }
    Ok(out)
}

/// Sends the outbox as one file. The answer inside is why the board has not taken it, when mail can be got all the same.
fn send<N: Net>(session: &mut Session<N>, mail: &impl Shared, board: i64, code: &str, now: &str, tell: &dyn Fn(String), out: &mut Called) -> Result<Result<()>> {
    let packed = mail.with(|store| {
        let packed = store.pack_for_line(board)?;
        if let Some(packed) = &packed {
            store.trying(&packed.letters, now)?;
        }
        Ok(packed)
    })?;
    let Some(packed) = packed else { return Ok(Ok(())) };
    let count = packed.letters.len();
    tell(format!("Sending {count} {}", if count == 1 { "reply" } else { "replies" }));
    match session.replies(code, &packed.data) {
        Stored::Has => {
            mail.with(|store| store.answered(&packed, &vec![Said::Has; count]))?;
            out.sent = count;
            Ok(Ok(()))
        }
        Stored::Not(why) => {
            mail.with(|store| store.not_sent(&packed.letters))?;
            Ok(Err(Error(format!("The replies were not taken. {}", why.0))))
        }
        Stored::Unsure(why) => wrong(format!("{}, and the board did not say whether it has your replies. NoCarrier asks you before it sends them again", why.0)),
    }
}

/// Takes the packets that have come and are not in the store yet. The board throws a packet away once it was fetched, so each is kept as
/// it came until all in it is safe. One that cannot be opened or taken stays, and is no trouble for the others.
fn take_landed(mail: &impl Shared, board: i64, out: &mut Called) -> Result<()> {
    mail.with(|store| {
        let mut came = Ok(());
        for (id, data) in store.landed(board)? {
            let Ok(packet) = qwk::open(&data) else { continue };
            let taken = match store.take("qwk", &packet, Some(Whose::Line(board))) {
                Ok(taken) => taken,
                Err(why) => {
                    came = Err(why);
                    continue;
                }
            };
            store.stowed(id)?;
            (out.new, out.cleared, out.name) = (out.new + taken.new, out.cleared + taken.cleared, taken.name);
            if taken.damaged {
                came = wrong("The packet was damaged. All that could be read in it is here");
            }
        }
        came
    })
}
