//! Packets in and replies out: Reframe's own packet, the reply file a real MultiMail made, and what other boards may do.

mod common;

use common::*;
use nocarrier_core::{charset, qwk, text, Board, Error, Letter, Posts};

const LONG: &str = "A subject a good deal longer than a header holds";
const ABROAD: &str = "somebody_with_a_long_name@lemmy.example";

fn why(data: &[u8]) -> String {
    match qwk::open(data) {
        Err(Error(why)) => why,
        Ok(_) => panic!("it was taken"),
    }
}

// ---- in -----------------------------------------------------------------------------------------------------

#[test]
fn reframes_packet_reads_as_it_was_written() {
    let got = reframe();
    let b = &got.board;
    assert_eq!((&b.code[..], &b.name[..], &b.location[..], &b.sysop[..], &b.member[..]), ("OLDMILL", "The Old Mill", "Somewhere, Surrey", "Miller", "Ann Example"));
    assert!(b.long_names && !got.damaged);
    let areas: Vec<_> = got.areas.iter().map(|a| (&a.code[..], &a.name[..], a.posts, a.writes)).collect();
    assert_eq!(areas, [("0", "Private mail", Posts::Private, true), ("1", "General", Posts::Public, true), ("2", "News", Posts::Public, false),
                       ("300", "Far away", Posts::Public, true)]);
    let m = &got.messages;
    assert_eq!(m.iter().map(|m| &m.code[..]).collect::<Vec<_>>(), ["101", "102", "103", "104", "105", "70000", "70001"]);
    assert_eq!(m.iter().map(|m| &m.area[..]).collect::<Vec<_>>(), ["0", "1", "1", "1", "2", "300", "300"]);
    assert!(m[0].private && m[0].to_member && !m[1].private && !m[1].to_member && m[2].to_member);
    assert_eq!(m[0].body, "Dear Ann,\n\nOnly you can read this.\n\nBob");
    assert_eq!(m[0].written, "2026-12-28 20:01");
    assert_eq!((&m[2].subject[..], &m[2].from[..], &m[2].reply_to[..]), (LONG, ABROAD, "102"));
    assert_eq!(m[2].body, "It is EUR5 - \"quoted\", café :) and pi");
    assert_eq!(m[3].body, "To: whom it may concern\nHello");
    assert_eq!((&m[5].from[..], &m[5].subject[..], &m[5].body[..]), ("Zoë", "Area 300", "┌──┐\n│ñ │\n└──┘"));
    assert_eq!(m[1].reply_to, "");
}

#[test]
fn a_bare_packet_from_an_old_board() {
    let lines = [
        Raw { number: "7", to: b"Ann Example", status: b'+', area: 0, date: "01/02/9923:59", answers: "0", ..PLAIN },
        Raw { number: "8", live: 226, ..PLAIN },
        Raw { number: "8", status: b'V', text: b"", ..PLAIN },                  // a vote on Synchronet
        Raw { number: "9", area: 77, text: b"One\xe3\x01PID: hidden\xe3Two \xe3\xe3\xe3", ..PLAIN },
        Raw { number: "x", date: "99-99-99later", text: b"", ..PLAIN },
    ];
    let mut data = messages(&lines);
    data.extend([0u8; 128]);
    data.push(0x1a);
    let got = qwk::open(&zip(&[("messages.dat", &data), ("SUB/Control.Dat", &control("OLD-1", &[(0, "E-mail"), (1, "")]))])).unwrap();
    assert!(!got.damaged && !got.board.long_names);
    assert_eq!(got.messages.len(), 3);
    let m = &got.messages;
    assert!(m[0].private && m[0].to_member && m[0].reply_to.is_empty());
    assert_eq!((&m[0].written[..], &m[2].written[..], &m[2].code[..], &m[2].body[..]), ("1999-01-02 23:59", "", "0", ""));
    assert_eq!(m[1].body, "One\nTwo");
    assert_eq!(got.areas.iter().map(|a| &a.name[..]).collect::<Vec<_>>(), ["E-mail", "Area 1", "Area 77"]);
}

#[test]
fn letters_in_every_set() {
    let extra = b"ALIAS Annie\r\nAREA 1 aOU\r\nAREA 2 aXI\r\nAREA 9 aP\r\nAREA\r\n";
    let all = [
        Raw { to: b"annie", subject: b"Caf\xe9", text: b"D\xe9j\xe0 vu", ..PLAIN },
        Raw { area: 2, subject: b"Caf\x82", text: b"D\x82j\x85 vu \xb0\xb1", ..PLAIN },
        Raw { area: 2, subject: "Café".as_bytes(), text: "Déjà vu €5 日本".as_bytes(), ..PLAIN },
        Raw { area: 2, text: "日本 and ひら".as_bytes(), ..PLAIN },
    ];
    let data = messages(&all);
    let at = 128 + all[..3].iter().map(|m| m.blocks().len()).sum::<usize>();
    let headers = format!("[80]\r\nSender: Bob\r\n\r\n[{at:x}]\r\nUtf8 = true\r\nSubject = 日本 is a long way from here, and further back\r\nSender: ひら\r\n");
    let got = qwk::open(&zip(&[("CONTROL.DAT", &control("SETS", &[(1, "Usenet"), (2, "Local")])), ("TOREADER.EXT", extra), ("HEADERS.DAT", headers.as_bytes()),
                               ("MESSAGES.DAT", &data)])).unwrap();
    let m = &got.messages;
    assert_eq!((&m[0].subject[..], &m[0].body[..], m[0].to_member, &m[0].from[..]), ("Café", "Déjà vu", true, "Bob"));
    assert_eq!((&m[1].subject[..], &m[1].body[..]), ("Café", "Déjà vu ░▒"));
    assert_eq!((&m[2].subject[..], &m[2].body[..]), ("Café", "Déjà vu €5 日本"));
    assert_eq!((&m[3].subject[..], &m[3].from[..], &m[3].body[..]), ("日本 is a long way from here, and further back", "ひら", "日本 and ひら"));
    assert!(got.areas[0].latin && got.areas[0].posts == Posts::Public && got.areas[1].posts == Posts::Either && !got.areas[1].latin);
}

#[test]
fn only_what_the_header_cut_short_is_taken_from_the_text() {
    let one = |subject: &'static [u8], text: &'static [u8]| qwk::open(&bare(&[Raw { subject, text, ..PLAIN }])).unwrap().messages.remove(0);
    let m = one(b"This subject is a good de", b"Subject: This subject is a good deal longer\xe3\xe3The text\xe3");
    assert_eq!((&m.subject[..], &m.body[..]), ("This subject is a good deal longer", "The text"));
    let m = one(b"Something else", b"Subject: This subject is a good deal longer\xe3\xe3The text\xe3");
    assert_eq!((&m.subject[..], &m.body[..]), ("Something else", "Subject: This subject is a good deal longer\n\nThe text"));
    let m = one(b"Hello", b"Subject: Hello\xe3From: here\xe3");
    assert_eq!((&m.subject[..], &m.body[..]), ("Hello", "Subject: Hello\nFrom: here"));
    let m = one(b"Hello", b"\xe3\xe3  Art starts low\xe3");
    assert_eq!(m.body, "\n\n  Art starts low");
    let cut = &"Привет, как ваши дела".as_bytes()[..25];
    let m = qwk::open(&bare(&[Raw { subject: cut, text: "Subject: Привет, как ваши дела\n\nХорошо".as_bytes(), ..PLAIN }])).unwrap().messages.remove(0);
    assert_eq!((&m.subject[..], &m.body[..]), ("Привет, как ваши дела", "Хорошо"));
    let m = one(b"Hello", b"@MSGID: <77.general@enigma>\xe3@TZ: 0000\xe3Hello all.\xe3");
    assert_eq!((&m.net_id[..], &m.net_reply[..]), ("<77.general@enigma>", ""));
    let fido = one(b"Hello", b"\x01MSGID: 2:999/14 1a2b\xe3\x01REPLY: 2:999/1 ffff\xe3Hello all.\xe3");
    assert_eq!((&fido.net_id[..], &fido.net_reply[..], &fido.body[..]), ("2:999/14 1a2b", "2:999/1 ffff", "Hello all."));
    assert_eq!(m.body, "Hello all.");
}

#[test]
fn an_answer_can_go_to_where_mail_came_from() {
    let mail = |from: &'static [u8], text: &'static [u8], headers: &str| {
        let raw = Raw { area: 0, from, text, ..PLAIN };
        let mut m = qwk::open(&zip(&[("CONTROL.DAT", &control("SYNC", &[(0, "E-mail")])), ("HEADERS.DAT", headers.as_bytes()), ("MESSAGES.DAT", &messages(&[raw]))])).unwrap().messages;
        (m[0].from.clone(), m.remove(0).body)
    };
    assert_eq!(mail(b"Joe", b"Hi", "[80]\r\nSender: Joe Bloggs\r\nSenderNetAddr: 1:103/705\r\n").0, "Joe Bloggs@1:103/705");
    assert_eq!(mail(b"Joe", b"Hi", "[80]\r\nSender: Joe Bloggs\r\nSenderNetAddr: joe@mail.example\r\n").0, "joe@mail.example");
    let long = mail(b"Joe Bloggs", b"From: joe.bloggs.the.second@mail.example\xe3\xe3Hello Ann.\xe3", "");
    assert_eq!(long, ("joe.bloggs.the.second@mail.example".into(), "Hello Ann.".into()));
}

#[test]
fn no_words_are_lost_with_a_boards_codes() {
    let text = |text: &[u8]| qwk::open(&bare(&[Raw { text, ..PLAIN }])).unwrap().messages.remove(0).body;
    assert_eq!(text(b"\x01hThe meeting is on \x01cMonday\x01n\xe3at 8.\xe3\x01HWELCOME: bring cake\xe3\x01Via 1:2/3\xe3\x01MSGID: 1\xe3"), "The meeting is on Monday\nat 8.\nWELCOME: bring cake");
    assert_eq!(text(b"\x01 a face"), "☺ a face");
    assert_eq!(text("ひらがな を\nかく".as_bytes()), "ひらがな を\nかく");          // 227 starts each of these letters
    let long = text(&[b"word ".repeat(300_000), b"end".to_vec()].concat());
    assert!(long.len() < 1_100_000 && long.ends_with("longer than 1 MB, and the rest is left out.)"));
}

#[test]
fn a_mystic_board() {
    let open = |make: &[u8], extra: &[u8], first| {
        let raw = Raw { text: b"|12Red|07 and |17|15white|16, || |5 |99 |CL a|b |1\xe3Next |", ..PLAIN };
        let got = qwk::open(&zip(&[("control.dat", &control("MYSTIC", &[(first, "Local BBS E-m"), (2, "General")])), ("door.id", make), ("toreader.ext", extra),
                                   ("messages.dat", &messages(&[raw]))])).unwrap();
        (got.areas[0].posts, got.areas[1].posts, got.messages[0].body.clone())
    };
    let written = "|12Red|07 and |17|15white|16, || |5 |99 |CL a|b |1\nNext |";
    let drawn = "\x1b[22;91mRed\x1b[22;37m and \x1b[44m\x1b[22;97mwhite\x1b[40m, || |5 |99 |CL a|b |1\nNext |";
    let mystic = b"DOOR = Mystic BBS\r\nVERSION = 1.12 A48\r\n";
    assert_eq!(open(mystic, b"", 1), (Posts::Mail, Posts::Unsaid, drawn.into()));
    assert_eq!(open(mystic, b"AREA 1 pPHL\r\nAREA 2 aOHL\r\n", 1), (Posts::Mail, Posts::Public, drawn.into()));
    assert_eq!(open(mystic, b"", 7), (Posts::Unsaid, Posts::Unsaid, drawn.into()));               // not the first of the board's own
    assert_eq!(open(b"DOOR = Synchronet\r\nSYSTEM = not Mystic\r\n", b"", 1), (Posts::Unsaid, Posts::Unsaid, written.into()));
}

#[test]
fn what_the_board_says_itself() {
    let extra = b"BULL blt-2.1 The \x01hrules\r\nBULL\r\n";
    let got = qwk::open(&zip(&[
        ("CONTROL.DAT", &control("PAGES", &[(0, "Mail"), (1, "General")])), ("TOREADER.EXT", extra), ("MESSAGES.DAT", &messages(&[PLAIN])),
        ("hello", b"\x1b[1mWelcome\x1b[0m \xe3\r\nNext\r\n\x1aSAUCE00"), ("NEWS", b"  \r\n"), ("BLT-10.1", b"Ten"), ("BLT-2.1", b"Two"), ("..\\NEWFILES.DAT", b"One file"),
        ("SESSION.TXT", &[b'x'; 2 << 20]),
    ]))
    .unwrap();
    let pages: Vec<_> = got.pages.iter().map(|p| (&p.name[..], &p.title[..], &p.body[..])).collect();
    assert_eq!(pages, [("HELLO", "Welcome", "\x1b[1mWelcome\x1b[0m π\nNext"), ("BLT-2.1", "The ☺hrules", "Two"), ("BLT-10.1", "Bulletin 10.1", "Ten"),
                       ("NEWFILES.DAT", "New files", "One file")]);
}

#[test]
fn blank_bulletins_do_not_hold_it_up() {
    let started = std::time::Instant::now();
    let blank = vec![b' '; 100_000];
    let names: Vec<String> = (1000..4000).map(|n| format!("BLT-{n}")).collect();
    let (control, one) = (control("BLANK", &[(0, "Mail")]), messages(&[PLAIN]));
    let mut files: Vec<(&str, &[u8])> = vec![("CONTROL.DAT", &control), ("MESSAGES.DAT", &one), ("HELLO", b"Hello")];
    files.extend(names.iter().map(|n| (&n[..], &blank[..])));
    let data = zip(&files);
    let made = started.elapsed();
    let got = qwk::open(&data).unwrap();
    assert_eq!((got.messages.len(), got.pages.len()), (1, 1));
    assert!(started.elapsed() - made < std::time::Duration::from_secs(3), "{:?}", started.elapsed() - made);
}

#[test]
fn many_areas_and_names_do_not_hold_it_up() {
    let started = std::time::Instant::now();
    let names: Vec<(u32, &str)> = (0..60_000).map(|n| (n, "x")).collect();
    let extra = "AREA 59999 aP\r\n".repeat(40_000) + &(0..40_000).map(|n| format!("ALIAS {n}\r\n")).collect::<String>();
    let all = vec![Raw { area: 59_999, ..PLAIN }; 40_000];
    let got = qwk::open(&zip(&[("CONTROL.DAT", &control("BIG", &names)), ("TOREADER.EXT", extra.as_bytes()), ("MESSAGES.DAT", &messages(&all))])).unwrap();
    assert_eq!((got.messages.len(), got.areas.len()), (40_000, 60_000));
    assert!(started.elapsed().as_secs() < 8, "{:?}", started.elapsed());
}

#[test]
fn what_is_no_packet_is_refused_in_plain_words() {
    let whole = packet("reframe.qwk");
    assert!(why(b"").contains("not a packet"));
    assert!(why(b"Hello").contains("not a packet"));
    assert!(why(&whole[..whole.len() / 2]).contains("did not arrive whole"));
    assert!(why(&zip(&[("README.TXT", b"x")])).contains("CONTROL.DAT is not in it"));
    assert!(why(&packet("multimail-0.52.rep")).contains("not a QWK packet"));
    assert!(why(&zip(&[("CONTROL.DAT", b"just this")])).contains("MESSAGES.DAT is not in it"));
    let hurt = zip(&[("HELLO", b"welcome"), ("CONTROL.DAT", &control("HURT", &[(0, "Mail")])), ("MESSAGES.DAT", &messages(&[PLAIN]))]);
    let mut bad = hurt.clone();
    let central = bad.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    bad[central + 42..central + 46].copy_from_slice(&u32::MAX.to_le_bytes()[..]);          // HELLO is said to be past the end
    assert!(qwk::open(&hurt).is_ok() && qwk::open(&bad).is_ok_and(|got| got.messages.len() == 1));
    for code in ["", "..", "../UP", "A/B", "C:\\X", "TOOLONGNAME", "A B", "A.B"] {
        let data = zip(&[("CONTROL.DAT", &control(code, &[(0, "Mail")])), ("MESSAGES.DAT", &messages(&[]))]);
        assert!(why(&data).contains("which board"), "{code}");
    }
}

#[test]
fn a_damaged_packet_gives_what_came_before() {
    let good = messages(&[PLAIN, Raw { number: "2", text: &[b'x'; 300], ..PLAIN }]);
    let opened = |data: &[u8]| {
        let got = qwk::open(&zip(&[("CONTROL.DAT", &control("HURT", &[(0, "Mail"), (1, "General")])), ("MESSAGES.DAT", data)])).unwrap();
        (got.messages.len(), got.damaged)
    };
    assert_eq!(opened(&good), (2, false));
    assert_eq!(opened(&good[..good.len() - 100]), (2, false));                 // its last block not filled up
    assert_eq!(opened(&good[..good.len() - 200]), (1, true));
    assert_eq!(opened(&good[..128 + 256 + 50]), (1, true));
    for blocks in [&b"0     "[..], b"      ", b"-1    ", b"999999", b"3e5   "] {
        let mut bad = good.clone();
        bad[128 + 256 + 116..128 + 256 + 122].copy_from_slice(blocks);
        assert_eq!(opened(&bad), (1, true));
    }
}

// ---- out ----------------------------------------------------------------------------------------------------

fn mill() -> Board {
    Board { code: "OLDMILL".into(), member: "Ann Example".into(), long_names: true, ..Default::default() }
}

/// Reframe's own code has read the file these make, and found all of it.
fn letters() -> Vec<Letter> {
    let packet = reframe();
    let asked = &packet.messages[2];
    let ann = Letter { from: "Ann Example".into(), ..Default::default() };
    vec![
        Letter { area: "0".into(), reply_to: "101".into(), to: "Bob".into(), subject: "Re: A private letter".into(), written: "2026-12-29 10:15".into(), private: true,
                 body: "Dear Bob,\n\nIt costs €5, café and π 🙂\n\nAnn".into(), ..ann.clone() },
        Letter { area: "1".into(), reply_to: "103".into(), to: asked.from.clone(), subject: format!("Re: {}", asked.subject), written: "2026-12-29 10:16".into(),
                 body: text::quote(&asked.from, &asked.to, &asked.body) + &"Quite so. ".repeat(20), ..ann.clone() },
        Letter { area: "300".into(), subject: "New here".into(), written: "2026-12-29 10:17".into(), body: "Subject: is only a word here\nand more\n".into(), ..ann },
    ]
}

#[test]
fn a_reply_file_is_the_one_reframe_was_shown() {
    let made = qwk::replies(&mill(), &letters(), "--- NoCarrier", false).unwrap();
    // Renegade knows a file it has had by the time of the one inside, so that is when it was made and not always 1980
    assert!(u16::from_le_bytes([made[12], made[13]]) >> 9 >= 2026 - 1980);
    let file = format!("{}/tests/packets/nocarrier.rep", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("NOCARRIER_MAKE").is_some() {
        std::fs::write(&file, &made).unwrap();
    }
    assert!(unzip(&made) == unzip(&std::fs::read(&file).unwrap()), "it has changed: make it again with NOCARRIER_MAKE=1, then have a board read it");
}

#[test]
fn a_reply_is_laid_out_as_multimails() {
    let (name, theirs) = unzip(&packet("multimail-0.52.rep"));
    assert_eq!(name, "REFTEST.MSG");
    let board = Board { code: "REFTEST".into(), long_names: true, ..Default::default() };
    let body = |raw: &[u8], tear: &str| {
        let text = charset::decode(&raw.iter().map(|b| if *b == 227 { b'\n' } else { *b }).collect::<Vec<_>>(), charset::Charset::Cp437);
        text.trim_end().strip_suffix(tear).unwrap().trim_end_matches('\n').to_string()
    };
    let ours = |letter: Letter, tear: &str| unzip(&qwk::replies(&board, &[letter], tear, false).unwrap()).1[128..].to_vec();
    let tear = "--- MultiMail/Linux v0.52";
    let first = Letter { area: "0".into(), reply_to: "184001".into(), from: "Test Member".into(), to: "Bob".into(), subject: "Re: A private letter".into(),
                         written: "2026-12-29 09:42".into(), private: true, body: body(&theirs[256..512], tear), ..Default::default() };
    let long = body(&theirs[640..1152], tear);
    let second = Letter { area: "1".into(), reply_to: "184003".into(), private: false, to: "@somebody_with_a_long_name@lemmy.example.org".into(),
                          subject: "Re: This subject is a good deal longer than the twenty-five letters".into(),
                          body: long.split_once("\n\n").unwrap().1.into(), ..first.clone() };
    for (letter, at, end) in [(first, 128, 512), (second, 512, 1152)] {
        let (mine, theirs) = (ours(letter, tear), &theirs[at..end]);
        assert_eq!(mine.len(), theirs.len());
        for (from, to, spaced) in [(0, 1, false), (1, 8, true), (8, 108, false), (108, 116, true), (116, 122, true), (122, 125, false), (127, 128, false)] {
            let field = |raw: &[u8]| if spaced { charset::trim(&raw[from..to]).to_vec() } else { raw[from..to].to_vec() };      // it puts a space before numbers
            assert_eq!(field(&mine), field(theirs), "bytes {from} to {to}");
        }
        assert_eq!(charset::decode(&mine[128..], charset::Charset::Cp437), charset::decode(&theirs[128..], charset::Charset::Cp437));
    }
}

#[test]
fn a_board_that_takes_only_25_letters_gets_only_25() {
    let letter = Letter { area: "1".into(), to: "a_name_that_is_longer_than_that".into(), subject: LONG.into(), body: "Hi ã\tπ\x1b[31m".into(), latin: true, ..Default::default() };
    let (_, raw) = unzip(&qwk::replies(&Board { code: "OLD".into(), ..Default::default() }, std::slice::from_ref(&letter), "---", false).unwrap());
    assert_eq!(&raw[128 + 71..128 + 96], &LONG.as_bytes()[..25]);
    assert_eq!(&raw[256..384], format!("{:<128}", "Hi a    pi[31m\u{0}---\u{0}").replace('\0', "~").as_bytes().iter().map(|b| if *b == b'~' { 227 } else { *b }).collect::<Vec<u8>>());
    let nowhere = Letter { area: "FIDO.TEST".into(), ..letter };
    assert!(qwk::replies(&mill(), &[nowhere], "---", false).is_err());
    assert_eq!([qwk::reply_name("OLDMILL"), qwk::reply_name("CON"), qwk::reply_name("LPT1"), qwk::reply_name("CONOUT$"), qwk::reply_name("COMB")],
               ["OLDMILL.REP", "_CON.REP", "_LPT1.REP", "_CONOUT$.REP", "COMB.REP"]);
}

#[test]
fn a_reply_comes_back_as_it_was_written() {
    // what a board sends of it, read again: a .REP is laid out as a packet is
    let (_, raw) = unzip(&qwk::replies(&mill(), &letters(), "---", false).unwrap());
    let got = qwk::open(&zip(&[("CONTROL.DAT", &control("OLDMILL", &[(0, "Mail")])), ("MESSAGES.DAT", &raw)])).unwrap();
    assert!(!got.damaged && got.messages.len() == 3);
    for (m, l) in got.messages.iter().zip(letters()) {
        assert_eq!((&m.area, &m.subject, &m.from, &m.written, &m.reply_to, m.private), (&l.area, &l.subject, &l.from, &l.written, &l.reply_to, l.private));
    }
    assert_eq!(got.messages[2].body, "\n Subject: is only a word here\nand more\n---");
}

#[test]
fn no_board_takes_what_was_typed_for_its_own() {
    let sent = |letter: Letter, long_names: bool| {
        let (_, raw) = unzip(&qwk::replies(&Board { long_names, ..mill() }, &[letter], "---", false).unwrap());
        charset::decode(&raw[256..], charset::Charset::Cp437).trim_end().strip_suffix("π---π").unwrap().replace('π', "\n")
    };
    let body = |body: &str| Letter { area: "1".into(), subject: "Hello".into(), body: body.into(), ..Default::default() };
    assert_eq!(sent(body("@Bob I will be there."), false), "\n @Bob I will be there.");
    assert_eq!(sent(body("Hello,\n\nTo: the point\nFrom: here\nTitle: none"), false), "\nHello,\n\n To: the point\n From: here\nTitle: none");
    assert_eq!(sent(body("Nothing odd"), false), "Nothing odd");
    assert_eq!(sent(Letter { subject: LONG.into(), ..body("To: whom it may concern") }, true), format!("Subject: {LONG}\n\n To: whom it may concern"));
    let abroad = Letter { area: "0".into(), private: true, to: "joe.bloggs.the.second@mail.example".into(), ..body("Dear Joe") };
    assert_eq!(sent(abroad.clone(), false), "To: joe.bloggs.the.second@mail.example\n\nDear Joe");
    assert_eq!(sent(Letter { to: "joe@1:2/3".into(), ..abroad }, false), "\nDear Joe");
    let row = "x".repeat(79);
    assert_eq!(sent(body(&row), false), row);
}
