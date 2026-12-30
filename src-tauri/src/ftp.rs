// Connections for a board by FTP, and their protection. What is said over them is in core/src/ftp.rs. A board's certificate is checked as
// the computer checks one. Many boards made their own: that one is good only when the member said yes to it, and only that very one.

use nocarrier_core::ftp::{self, Net, Unsafe};
use nocarrier_core::{Error, Result};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::{alg_id, AlgorithmIdentifier, CertificateDer, InvalidSignature, ServerName, SignatureVerificationAlgorithm, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const DIALLING: Duration = Duration::from_secs(15);

/// The connections of one call. `hang_up` ends them all, and lets no other begin until `ready`.
#[derive(Default)]
pub struct Wires(Mutex<Going>);

#[derive(Default)]
struct Going {
    open: Vec<TcpStream>,
    hung_up: bool,
    guard: Option<Arc<Guard>>,
}

pub enum Wire {
    Plain(TcpStream),
    Safe(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Wire {
    fn socket(&self) -> &TcpStream {
        match self {
            Wire::Plain(wire) => wire,
            Wire::Safe(wire) => &wire.sock,
        }
    }
}

impl Read for Wire {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Wire::Plain(wire) => wire.read(into),
            Wire::Safe(wire) => wire.read(into),
        }
    }
}

impl Write for Wire {
    fn write(&mut self, from: &[u8]) -> std::io::Result<usize> {
        match self {
            Wire::Plain(wire) => wire.write(from),
            Wire::Safe(wire) => wire.write(from),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Wire::Plain(wire) => wire.flush(),
            Wire::Safe(wire) => wire.flush(),
        }
    }
}

/// A signature by an RSA key of less than 2048 bits, which rustls does not take. Synchronet makes itself one of 1536.
#[derive(Debug)]
struct Short(&'static ring::signature::RsaParameters, AlgorithmIdentifier);

impl SignatureVerificationAlgorithm for Short {
    fn verify_signature(&self, key: &[u8], message: &[u8], signature: &[u8]) -> std::result::Result<(), InvalidSignature> {
        ring::signature::UnparsedPublicKey::new(self.0, key).verify(message, signature).map_err(|_| InvalidSignature)
    }

    fn public_key_alg_id(&self) -> AlgorithmIdentifier {
        alg_id::RSA_ENCRYPTION
    }

    fn signature_alg_id(&self) -> AlgorithmIdentifier {
        self.1
    }
}

static SHORT_256: Short = Short(&ring::signature::RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY, alg_id::RSA_PKCS1_SHA256);
static SHORT_512: Short = Short(&ring::signature::RSA_PKCS1_1024_8192_SHA512_FOR_LEGACY_USE_ONLY, alg_id::RSA_PKCS1_SHA512);
static SHORT: WebPkiSupportedAlgorithms =
    WebPkiSupportedAlgorithms { all: &[&SHORT_256, &SHORT_512], mapping: &[(SignatureScheme::RSA_PKCS1_SHA256, &[&SHORT_256]), (SignatureScheme::RSA_PKCS1_SHA512, &[&SHORT_512])] };

/// Checks certificates. `yes` is the one the member said yes to, and `seen` the last one nobody vouched for.
#[derive(Debug)]
struct Check {
    computer: rustls_platform_verifier::Verifier,
    yes: Vec<u8>,
    seen: Mutex<Option<Vec<u8>>>,
}

impl ServerCertVerifier for Check {
    fn verify_server_cert(&self, cert: &CertificateDer, between: &[CertificateDer], name: &ServerName, ocsp: &[u8], now: UnixTime) -> std::result::Result<ServerCertVerified, rustls::Error> {
        if !self.yes.is_empty() && cert.as_ref() == self.yes {
            return Ok(ServerCertVerified::assertion());
        }
        self.computer.verify_server_cert(cert, between, name, ocsp, now).inspect_err(|_| *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = Some(cert.to_vec()))
    }

    // whoever shows a certificate must have its key as well, the member's yes or not
    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer, signed: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        match self.computer.verify_tls12_signature(message, cert, signed) {
            Err(_) if cert.as_ref() == self.yes => rustls::crypto::verify_tls12_signature(message, cert, signed, &SHORT),
            said => said,
        }
    }

    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer, signed: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.computer.verify_tls13_signature(message, cert, signed)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.computer.supported_verify_schemes()
    }
}

/// One for all connections of a call: some boards want the second to go on from the first.
struct Guard {
    check: Arc<Check>,
    config: Arc<ClientConfig>,
}

impl Guard {
    fn new(yes: &[u8]) -> std::result::Result<Self, rustls::Error> {
        #[allow(deprecated)] // as in web.rs
        let ring = Arc::new(rustls::crypto::ring::default_provider());
        let check = Arc::new(Check { computer: rustls_platform_verifier::Verifier::new(ring.clone())?, yes: yes.into(), seen: Mutex::new(None) });
        let config = ClientConfig::builder_with_provider(ring).with_safe_default_protocol_versions()?.dangerous().with_custom_certificate_verifier(check.clone()).with_no_client_auth();
        Ok(Guard { check, config: Arc::new(config) })
    }
}

impl Wires {
    pub fn ready(&self) {
        *self.going() = Going::default();
    }

    pub fn hang_up(&self) {
        let mut going = self.going();
        going.hung_up = true;
        for wire in going.open.drain(..) {
            let _ = wire.shutdown(Shutdown::Both);
        }
    }

    fn going(&self) -> MutexGuard<'_, Going> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Remembers a connection that was made, so that `hang_up` ends it.
    fn made(&self, wire: std::io::Result<TcpStream>, failed: &str) -> Result<Wire> {
        let mut going = self.going();
        if going.hung_up {
            return Err(Error(crate::web::HUNG_UP.into()));
        }
        let failed = |e: std::io::Error| Error(format!("{failed}: {e}"));
        let wire = wire.map_err(failed)?;
        going.open.push(wire.try_clone().map_err(failed)?);
        Ok(Wire::Plain(wire))
    }

    fn guard(&self, yes: &[u8]) -> std::result::Result<Arc<Guard>, rustls::Error> {
        let mut going = self.going();
        if let Some(guard) = going.guard.as_ref().filter(|guard| guard.check.yes == yes) {
            return Ok(guard.clone());
        }
        let guard = Arc::new(Guard::new(yes)?);
        going.guard = Some(guard.clone());
        Ok(guard)
    }
}

/// `host` as the computer looks it up: [::1] without its brackets.
fn bare(host: &str) -> &str {
    host.trim_start_matches('[').trim_end_matches(']')
}

fn reach(host: &str, port: u16) -> std::io::Result<TcpStream> {
    let mut last = std::io::Error::other("it has no address");
    for address in (bare(host), port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, DIALLING) {
            Ok(wire) => return Ok(wire),
            Err(e) => last = e,
        }
    }
    Err(last)
}

impl Net for Wires {
    type Wire = Wire;

    /// On a thread of its own, as nothing can stop one that is dialling: after `hang_up` it is left to end by itself.
    fn dial(&self, host: &str, port: u16) -> Result<Wire> {
        let (say, came) = mpsc::channel();
        let there = host.to_string();
        std::thread::spawn(move || say.send(reach(&there, port)));
        loop {
            let wire = match came.recv_timeout(Duration::from_millis(100)) {
                Err(RecvTimeoutError::Timeout) if !self.going().hung_up => continue,
                Err(e) => Err(std::io::Error::other(e)),
                Ok(wire) => wire,
            };
            return self.made(wire, "The board could not be reached");
        }
    }

    fn listen(&self, beside: &Wire) -> Result<(TcpListener, IpAddr)> {
        ftp::listen(beside.socket()).map_err(|e| Error(format!("This computer cannot wait for the board to call back: {e}")))
    }

    fn called_back(&self, ear: TcpListener, board: IpAddr, seconds: u64) -> Result<Wire> {
        let wire = ftp::called_back(&ear, board, seconds, || self.going().hung_up);
        self.made(wire, "The board did not call back. A firewall or a router may stop it: passive works in most places")
    }

    fn protect(&self, wire: Wire, host: &str, cert: &[u8]) -> std::result::Result<Wire, Unsafe> {
        let unfit = |e: String| Unsafe::Unfit(format!("Its protection does not work: {e}"));
        let Wire::Plain(mut wire) = wire else { return Ok(wire) };
        let name = ServerName::try_from(bare(host).to_string()).map_err(|e| unfit(e.to_string()))?;
        let guard = self.guard(cert).map_err(|e| unfit(e.to_string()))?;
        let mut talk = ClientConnection::new(guard.config.clone(), name).map_err(|e| unfit(e.to_string()))?;
        while talk.is_handshaking() {
            if let Err(e) = talk.complete_io(&mut wire) {
                let seen = guard.check.seen.lock().unwrap_or_else(|e| e.into_inner()).take();
                return Err(match seen {
                    Some(cert) => Unsafe::Cert(cert),
                    None if e.kind() == ErrorKind::InvalidData => unfit(e.to_string()),              // what rustls itself says
                    None => Unsafe::Broken(Error(format!("The line to the board broke: {e}"))),
                });
            }
        }
        Ok(Wire::Safe(Box::new(StreamOwned::new(talk, wire))))
    }

    fn patience(&self, wire: &Wire, seconds: u64) {
        let long = Some(Duration::from_secs(seconds));
        let _ = wire.socket().set_read_timeout(long).and_then(|_| wire.socket().set_write_timeout(long));
    }

    fn end(&self, wire: &mut Wire) -> std::io::Result<()> {
        if let Wire::Safe(wire) = wire {
            wire.conn.send_close_notify();
            while wire.conn.wants_write() {
                wire.conn.write_tls(&mut wire.sock)?;
            }
        }
        wire.socket().shutdown(Shutdown::Write)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::made_up::ftp::{Board, Fault, Wire as Other, NAME, PASSWORD};
    use crate::web::made_up::{packet, Post};
    use nocarrier_core::ftp::{Care, Door, Met, Typed};
    use nocarrier_core::store::{Store, Way};
    use rustls::pki_types::PrivatePkcs8KeyDer;
    use rustls::{ServerConfig, ServerConnection};
    use std::cell::RefCell;
    use std::time::Instant;

    const CERT: &[u8] = include_bytes!("../../core/examples/made_up/canal.crt");
    const KEY: &[u8] = include_bytes!("../../core/examples/made_up/canal.key");
    const POST: Post = Post { number: 41, area: 1, from: "Rosa Quay", to: "All", subject: "Low water", body: "It is low.", read: false };

    struct Mail(RefCell<Store>);

    impl nocarrier_core::line::Shared for Mail {
        fn with<T>(&self, work: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
            work(&mut self.0.borrow_mut())
        }
    }

    fn door(host: &str) -> Door {
        ftp::door(&Typed { host: host.into(), port: "".into(), name: NAME.into(), password: PASSWORD.into(), care: Care::Ftps, active: false }).unwrap()
    }

    /// A board that made its own certificate. `versions` is which protection it knows.
    fn board(versions: &[&'static rustls::SupportedProtocolVersion]) -> Board {
        #[allow(deprecated)]
        let ring = Arc::new(rustls::crypto::ring::default_provider());
        let config = ServerConfig::builder_with_provider(ring).with_protocol_versions(versions).unwrap().with_no_client_auth();
        let config = Arc::new(config.with_single_cert(vec![CERT.into()], PrivatePkcs8KeyDer::from(KEY).into()).unwrap());
        let guard = move |mut wire: TcpStream| {
            let mut talk = ServerConnection::new(config.clone()).unwrap();
            while talk.is_handshaking() {
                talk.complete_io(&mut wire).ok()?;
            }
            Some(Box::new(StreamOwned::new(talk, wire)) as Box<dyn Other>)
        };
        Board::new([packet("CANAL", &[POST])], Some(Arc::new(guard)))
    }

    #[test]
    fn a_whole_call_with_protection() {
        for (versions, active) in [(&[&rustls::version::TLS13][..], false), (&[&rustls::version::TLS12], false), (&[&rustls::version::TLS13], true)] {
            let (board, wires) = (board(versions), Wires::default());
            let door = Door { active, ..door(&board.host()) };
            assert_eq!(ftp::knock(&wires, &door), Ok(Met::Cert(CERT.into())));
            assert_eq!(board.heard("USER"), 0);                          // the password stays here until the member has said yes
            let door = Door { cert: CERT.into(), ..door };
            assert_eq!(ftp::knock(&wires, &door), Ok(Met::In("CANAL".into())));
            let mail = Mail(RefCell::new(Store::in_memory().unwrap()));
            let way = Way { code: "CANAL".into(), name: "Canal".into(), address: door.address(), account: "a".into(), login: NAME.into(), implicit: false, active, cert: CERT.into() };
            let (id, _) = mail.0.borrow_mut().connect(&ftp::about(&door, "CANAL").unwrap(), &way, None).unwrap();
            let ring = |way: &Way| ftp::call(&wires, &mail, id, way, PASSWORD.into(), "2026-12-30 17:00", &|_| ()).unwrap();
            let called = ring(&way);
            assert_eq!((called.new, &called.wrong[..]), (1, ""));
            let area = mail.0.borrow().boards().unwrap()[0].areas.iter().find(|a| a.name == "Lock keepers").unwrap().id;
            // more than one record of it, and a certificate that is not the one of before
            let body = "A long letter. ".repeat(4000);
            let letter = serde_json::json!({ "id": 0, "kind": "new", "area": area, "answers": null, "to": "All", "subject": "Hello", "body": body, "private": false, "state": "outbox", "changed": "", "saved": "", "tried": "", "why": "" });
            mail.0.borrow_mut().keep(&serde_json::from_value(letter).unwrap(), "2026-12-30 17:05").unwrap();
            let logins = board.heard("USER");
            assert!(ring(&Way { cert: b"another".to_vec(), ..way.clone() }).wrong.contains("another certificate"));
            assert_eq!((board.heard("USER"), board.got()), (logins, 0));
            let called = ring(&way);
            assert_eq!((called.sent, &called.wrong[..], board.got()), (1, "", 1));
            assert!(nocarrier_core::unzip::Zip::open(&board.state.lock().unwrap().got[0]).is_ok());
        }
    }

    #[test]
    fn protection_that_fails() {
        let try_with = |guard: fn(TcpStream)| {
            let board = Board::new([], Some(Arc::new(move |mut wire| {
                let _ = wire.read(&mut [0; 4096]).unwrap();
                guard(wire);
                None
            })));
            let met = ftp::knock(&Wires::default(), &door(&board.host()));
            println!("{met:?}");
            assert_eq!(board.heard("USER"), 0);
            met
        };
        // what the board says makes no sense: it has none that works. The line breaks: that says nothing of the board
        assert!(matches!(try_with(|mut wire| wire.write_all(b"HTTP/1.1 400 Bad\r\n\r\n").unwrap()), Ok(Met::Plain(why)) if why.contains("does not work")));
        assert!(try_with(|wire| wire.shutdown(Shutdown::Both).unwrap()).unwrap_err().0.contains("line to the board broke"));
    }

    #[test]
    fn protected_from_the_first_word() {
        let board = board(&[&rustls::version::TLS13]);
        let door = Door { implicit: true, ..door(&board.host()) };
        assert!(ftp::knock(&Wires::default(), &door).unwrap_err().0.contains("does not begin with protection"));
        board.state.lock().unwrap().implicit = true;
        assert_eq!(ftp::knock(&Wires::default(), &door), Ok(Met::Cert(CERT.into())));
        assert_eq!(ftp::knock(&Wires::default(), &Door { cert: CERT.into(), ..door }), Ok(Met::In("CANAL".into())));
        assert_eq!(board.heard("AUTH"), 0);
    }

    /// Synchronet's own certificate has a key too short for rustls. It is good for the member's yes, and only with the key that belongs to it.
    #[test]
    fn a_short_key() {
        use rustls::internal::msgs::codec::Codec;
        let cert = include_bytes!("../../core/examples/made_up/short.der");
        let signature = include_bytes!("../../core/examples/made_up/short.sig");
        let signed = DigitallySignedStruct::read_bytes(&[&[4, 1, 0, 192], &signature[..]].concat()).unwrap();             // RSA with SHA-256, 192 bytes
        let good = |yes: &[u8], words: &[u8]| Guard::new(yes).unwrap().check.verify_tls12_signature(words, &CertificateDer::from(&cert[..]), &signed).is_ok();
        assert!(good(cert, b"Words the board signed"));
        assert!(!good(cert, b"Words somebody else signed"));
        assert!(!good(b"", b"Words the board signed"));
    }

    /// On a throwaway board of another make with made-up members, never a real one: BOARD is host:port, WHO and PASS the member, OTHER another
    /// one's name, and CARE is ftp where it has no FTPS. AREA is where to post. It says what happens, and what is in the packets.
    #[test]
    #[ignore = "it needs a board with FTP"]
    fn a_real_board() {
        let of = |name: &str| std::env::var(name).unwrap_or_default();
        if of("BOARD").is_empty() {
            return println!("no BOARD: not tried");
        }
        let wires = Wires::default();
        let care = if of("CARE") == "ftp" { Care::Ftp } else { Care::Ftps };
        let typed = Typed { host: of("BOARD"), port: "".into(), name: of("WHO"), password: of("PASS"), care, active: false };
        let mut door = ftp::door(&typed).unwrap();
        let mut met = ftp::knock(&wires, &door);
        if let Ok(Met::Cert(cert)) = met {
            println!("a certificate of its own, {} bytes", cert.len());
            door.cert = cert;
            met = ftp::knock(&wires, &door);
        }
        println!("{met:?}");
        let Ok(Met::In(code)) = met else { panic!("not in") };
        println!("wrong password: {:?}", ftp::knock(&wires, &Door { password: "wrong".into(), ..door.clone() }));
        let mail = Mail(RefCell::new(Store::in_memory().unwrap()));
        let way = Way { code: code.clone(), name: code.clone(), address: door.address(), account: "a".into(), login: door.name.clone(), implicit: false, active: false, cert: door.cert.clone() };
        let (id, _) = mail.0.borrow_mut().connect(&ftp::about(&door, &code).unwrap(), &way, None).unwrap();
        let ring = || println!("{:?}", ftp::call(&wires, &mail, id, &way, door.password.clone(), "2026-12-30 20:00", &|text| println!("  {text}")));
        ring();
        ring();
        for a in &mail.0.borrow().boards().unwrap()[0].areas {
            println!("  {:20} {:8} writes {} total {}", a.name, a.posts, a.writes, a.total);
        }
        let write = |private: bool, to: &str, subject: &str, body: &str| {
            let area = mail.0.borrow().boards().unwrap()[0].areas.iter().find(|a| if private { a.posts != "public" } else { a.name.starts_with(&of("AREA")) }).map(|a| a.id);
            let Some(area) = area else { return println!("no area for {subject}") };
            let letter = serde_json::json!({ "id": 0, "kind": "new", "area": area, "answers": null, "to": to, "subject": subject, "body": body, "private": private, "state": "outbox", "changed": "", "saved": "", "tried": "", "why": "" });
            println!("write {subject}: {:?}", mail.0.borrow_mut().keep(&serde_json::from_value(letter).unwrap(), "2026-12-30 20:05"));
        };
        write(false, "All", "Post from NoCarrier", "First line\n\nCafé €5, ひらがな and ░▒▓\n\n> quoted\nA long line that goes on and on, well past the eightieth column, to see what the board does with it when it comes.\nEnd");
        write(false, "All", "A subject that is longer than a header can take, by far", "Long subject.");
        write(true, &of("OTHER"), "Private to a member", "For you only.");
        write(true, "Nobody Here", "Private to nobody", "Lost.");
        let asked = mail.0.borrow().boards().unwrap()[0].areas.iter().filter(|a| a.posts == "public").find_map(|a| mail.0.borrow().messages(a.id).unwrap().first().map(|m| m.id));
        for private in [false, true] {
            let Some(mut letter) = asked.and_then(|id| mail.0.borrow().answer(id, private).map_err(|e| println!("no answer: {e:?}")).ok()) else { continue };
            (letter.state, letter.body) = ("outbox".into(), format!("{}\n\nAn answer, private: {private}", letter.body));
            println!("answer {} to {}: {:?}", letter.subject, letter.to, mail.0.borrow_mut().keep(&letter, "2026-12-30 20:06"));
        }
        ring();
        ring();
        for l in mail.0.borrow().letters().unwrap() {
            println!("  {} {} {}", l.state, l.subject, l.why);
        }
        let store = mail.0.borrow();
        for a in &store.boards().unwrap()[0].areas {
            for m in store.messages(a.id).unwrap() {
                println!("  [{}] {} > {}: {}", a.name, m.from, m.to, m.subject);
            }
        }
    }

    #[test]
    fn nobody_calls_back() {
        let (wires, start) = (Arc::new(Wires::default()), Instant::now());
        let line = TcpListener::bind("127.0.0.1:0").unwrap();
        let wire = Net::dial(&*wires, "127.0.0.1", line.local_addr().unwrap().port()).unwrap();
        let (ear, board) = wires.listen(&wire).unwrap();
        assert!(wires.called_back(ear, board, 0).err().unwrap().0.contains("did not call back"));
        let (ear, board) = wires.listen(&wire).unwrap();
        let other = wires.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            other.hang_up();
        });
        assert_eq!(wires.called_back(ear, board, 30).err().unwrap().0, crate::web::HUNG_UP);
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn hanging_up_is_at_once() {
        let quiet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();                 // it never says a word
        let (wires, start) = (Arc::new(Wires::default()), Instant::now());
        let silent = door(&quiet.local_addr().unwrap().to_string());
        let other = wires.clone();
        std::thread::spawn(move || {
            let _line = quiet.accept().unwrap();
            other.hang_up();
        });
        assert!(ftp::knock(&*wires, &silent).is_err());
        assert_eq!(ftp::knock(&*wires, &silent).unwrap_err().0, crate::web::HUNG_UP);      // nor does the next one go
        assert!(start.elapsed() < Duration::from_secs(10));
        wires.ready();
        let board = board(&[&rustls::version::TLS13]);
        board.next("AUTH", Fault::Says("500 No"));
        assert_eq!(ftp::knock(&*wires, &door(&board.host())), Ok(Met::Plain(String::new())));
    }
}
