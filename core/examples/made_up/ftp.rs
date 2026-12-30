//! A board by FTP that is not there. It really answers on this computer, as Synchronet does or as Mystic does, or wrongly when it is
//! told to. For the tests of that line, and for trying the window. Everybody on it is made up.

use nocarrier_core::ftp::{self, Net, Unsafe};
use nocarrier_core::{Error, Result};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const NAME: &str = "Ann Example";
pub const PASSWORD: &str = " a made-up passw\u{f6}rd ";

/// What goes wrong, once, with the next command of its kind.
#[derive(Clone, Copy)]
pub enum Fault {
    /// The line breaks when the board hears it.
    Deaf,
    /// The board does it, and the line breaks before it says so.
    Mute,
    /// Half of the file comes, and the line breaks.
    Half,
    /// It thinks for longer than it has to call back.
    Slow,
    Says(&'static str),
}

pub trait Wire: Read + Write + Send {}
impl<T: Read + Write + Send> Wire for T {}

/// The board's side of a protected connection. None when the caller did not go on with it.
pub type Guard = Arc<dyn Fn(TcpStream) -> Option<Box<dyn Wire>> + Send + Sync>;

pub struct State {
    pub code: String,
    /// What is new, a file each.
    pub packets: VecDeque<Vec<u8>>,
    pub mystic: bool,
    /// The list does not show the packet.
    pub hidden: bool,
    /// It begins with protection.
    pub implicit: bool,
    /// None is a board with no protection.
    pub guard: Option<Guard>,
    pub got: Vec<Vec<u8>>,
    pub faults: Vec<(&'static str, Fault)>,
    pub heard: Vec<String>,
}

pub struct Board {
    pub state: Arc<Mutex<State>>,
    pub port: u16,
}

/// Protection that is none, for tests that are not about it.
pub fn pretend() -> Guard {
    Arc::new(|wire| Some(Box::new(wire)))
}

impl Board {
    pub fn new(packets: impl IntoIterator<Item = Vec<u8>>, guard: Option<Guard>) -> Self {
        let state = State { code: "CANAL".into(), packets: packets.into_iter().collect(), mystic: false, hidden: false, implicit: false, guard, got: vec![], faults: vec![], heard: vec![] };
        let (state, door) = (Arc::new(Mutex::new(state)), TcpListener::bind("127.0.0.1:0").unwrap());
        let (board, port) = (state.clone(), door.local_addr().unwrap().port());
        std::thread::spawn(move || {
            for line in door.incoming().flatten() {
                let board = board.clone();
                std::thread::spawn(move || visit(&board, line));
            }
        });
        Board { state, port }
    }

    pub fn host(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    pub fn next(&self, what: &'static str, fault: Fault) {
        self.state.lock().unwrap().faults.push((what, fault));
    }

    /// How often it heard a command.
    pub fn heard(&self, what: &str) -> usize {
        self.state.lock().unwrap().heard.iter().filter(|row| row.split(' ').next() == Some(what)).count()
    }

    pub fn got(&self) -> usize {
        self.state.lock().unwrap().got.len()
    }
}

/// One caller, until they go or the line breaks.
fn visit(board: &Mutex<State>, line: TcpStream) -> Option<()> {
    let plain = line.try_clone().unwrap();
    let mut wire: BufReader<Box<dyn Wire>> = BufReader::new(Box::new(line));
    let (mut protected, mut let_in, mut side) = (false, false, None::<TcpListener>);
    let (mut early, mut back) = (None, None::<(IpAddr, u16)>);
    let first = {
        let state = board.lock().unwrap();
        state.guard.clone().filter(|_| state.implicit)
    };
    if let Some(guard) = first {
        wire = BufReader::new(guard(plain.try_clone().unwrap())?);
        protected = true;
    }
    wire.get_mut().write_all(b"220-The Canal Basin\r\n 220 is not the end\r\n220-Nor this\r\n220 Ready\r\n").ok()?;
    loop {
        let mut row = String::new();
        if wire.read_line(&mut row).ok()? == 0 {
            return None;
        }
        let row = row.trim_end_matches(['\r', '\n']).to_string();
        let (what, with) = row.split_once(' ').unwrap_or((&row, ""));
        let (fault, mystic, guard) = {
            let mut state = board.lock().unwrap();
            state.heard.push(row.clone());
            let at = state.faults.iter().position(|(kind, _)| *kind == what);
            (at.map(|n| state.faults.remove(n).1), state.mystic, state.guard.clone())
        };
        let mut say = |text: &str| wire.get_mut().write_all(format!("{text}\r\n").as_bytes()).and_then(|_| wire.get_mut().flush()).ok();
        match fault {
            Some(Fault::Deaf) => return plain.shutdown(Shutdown::Both).ok(),
            Some(Fault::Says(text)) => {
                say(text)?;
                continue;
            }
            Some(Fault::Slow) => std::thread::sleep(std::time::Duration::from_millis(1500)),
            _ => {}
        }
        match what {
            "AUTH" if guard.is_some() => {
                say("234 Go on")?;
                wire = BufReader::new(guard.unwrap()(plain.try_clone().unwrap())?);
                protected = true;
            }
            "AUTH" if !mystic => say("431 TLS not available")?,
            "PBSZ" | "PROT" if protected => say("200 Good")?,
            "USER" => say("331 Password")?,
            "PASS" => {
                let_in = with == PASSWORD;
                say(if let_in { "230-Welcome\r\n230 In" } else { "530 Invalid login." })?;
            }
            "TYPE" => say("200 Binary")?,
            "QUIT" => return say("221 Bye"),
            "EPSV" | "PASV" if let_in => {
                let door = TcpListener::bind("127.0.0.1:0").unwrap();
                let port = door.local_addr().unwrap().port();
                // an address nobody can use, as a board behind a router gives
                say(&if what == "EPSV" { format!("229 Entering (|||{port}|)") } else { format!("227 Entering (10,9,8,7,{},{})", port / 256, port % 256) })?;
                if mystic {
                    early = door.accept().ok().map(|(line, _)| line);              // before it listens to anything else
                }
                side = Some(door);
            }
            "PORT" if let_in => {
                let n: Vec<u16> = with.split(',').map(|n| n.parse().unwrap()).collect();
                back = Some((IpAddr::from([n[0] as u8, n[1] as u8, n[2] as u8, n[3] as u8]), n[4] * 256 + n[5]));
                say("200 Good")?;
            }
            "LIST" | "RETR" | "STOR" if let_in => {
                let (door, back) = (side.take(), back.take());
                let file = {
                    let state = board.lock().unwrap();
                    let code = state.code.clone();
                    match what {
                        "LIST" if state.hidden => Some(b"-rw-r--r-- 1 x x 9 Dec 30 17:00 readme.txt\r\n".to_vec()),
                        "LIST" => Some(format!("drwxr-xr-x 1 x x 0 Dec 30 17:00 files\r\n-rw-r--r-- 1 x x 9 Dec 30 17:00 {code}.qwk\r\n").into_bytes()),
                        _ if !with.eq_ignore_ascii_case(&format!("{code}.{}", if what == "RETR" { "qwk" } else { "rep" })) => None,
                        "RETR" => state.packets.front().cloned(),
                        _ => Some(vec![]),
                    }
                };
                let Some(file) = file else {
                    say(if what == "RETR" { "550 No QWK packet created (no new messages)" } else { "553 Invalid path or filename." })?;
                    continue;
                };
                say("150 Opening")?;
                let raw = match (early.take(), back) {
                    (Some(line), _) => line,
                    (None, Some(there)) => TcpStream::connect(there).ok()?,
                    (None, None) => door?.accept().ok()?.0,
                };
                let other = raw.try_clone().unwrap();
                let mut data: Box<dyn Wire> = if protected { guard.unwrap()(raw)? } else { Box::new(raw) };
                let mut whole = true;
                if what == "STOR" {
                    let mut got = vec![];
                    whole = data.read_to_end(&mut got).is_ok();
                    if whole {
                        board.lock().unwrap().got.push(got);
                    }
                } else {
                    let half = matches!(fault, Some(Fault::Half));
                    data.write_all(&file[..if half { file.len() / 2 } else { file.len() }]).and_then(|_| data.flush()).ok()?;
                    if half {
                        let _ = other.shutdown(Shutdown::Write);
                        return plain.shutdown(Shutdown::Both).ok();
                    }
                    if what == "RETR" {
                        board.lock().unwrap().packets.pop_front();
                    }
                }
                let _ = other.shutdown(Shutdown::Write);                              // no word that it was the end, as many do
                if matches!(fault, Some(Fault::Mute)) {
                    return plain.shutdown(Shutdown::Both).ok();
                }
                say(if !whole { "426 Broken" } else if mystic { "226 Transfer OK\r\n226 Closing data connection." } else { "226 Done" })?;
            }
            _ if !let_in => say("530 Not logged in")?,
            _ => say(if mystic { "202 Not here" } else { "500 Not here" })?,
        }
    }
}

/// Real connections with protection that is none. `shown` is the certificate the board has, and `vouched` whether that is a good one.
pub struct Wires {
    pub shown: Vec<u8>,
    pub vouched: bool,
}

impl Net for Wires {
    type Wire = TcpStream;

    fn dial(&self, host: &str, port: u16) -> Result<TcpStream> {
        TcpStream::connect((host, port)).map_err(|e| Error(format!("The board could not be reached: {e}")))
    }

    fn listen(&self, beside: &TcpStream) -> Result<(TcpListener, IpAddr)> {
        ftp::listen(beside).map_err(|e| Error(e.to_string()))
    }

    fn called_back(&self, ear: TcpListener, board: IpAddr, seconds: u64) -> Result<TcpStream> {
        ftp::called_back(&ear, board, seconds.min(1), || false).map_err(|e| Error(format!("The board did not call back: {e}")))
    }

    fn protect(&self, wire: TcpStream, _: &str, cert: &[u8]) -> std::result::Result<TcpStream, Unsafe> {
        if self.vouched || cert == self.shown { Ok(wire) } else { Err(Unsafe::Cert(self.shown.clone())) }
    }

    fn patience(&self, wire: &TcpStream, seconds: u64) {
        let _ = wire.set_read_timeout(Some(Duration::from_secs(seconds.min(5))));
    }

    fn end(&self, wire: &mut TcpStream) -> std::io::Result<()> {
        wire.shutdown(Shutdown::Write)
    }
}
