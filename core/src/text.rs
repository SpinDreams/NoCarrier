//! Quoting in the old BBS way, and cutting lines to a width boards can show.

/// Letters in a line of a quote.
const WIDTH: usize = 78;

/// How much of a line's start is quote marks (" Bo> " and " Bo>> "), in bytes. 0 for a line that quotes nothing.
fn marks(line: &str) -> usize {
    let mut at = line.len() - line.trim_start().len();
    let mut found = 0;
    loop {
        let rest = &line[at..];
        let Some(name) = rest.char_indices().map(|(n, _)| n).take(4).find(|n| rest[*n..].starts_with('>')) else { break };
        if !rest[..name].chars().all(|c| c.is_alphanumeric() || c == '_') {
            break;
        }
        at += name + 1;
        found = at;
        if line[at..].starts_with(' ') {
            at += 1;
            found = at;
        }
    }
    found
}

fn length(text: &str) -> usize {
    text.chars().count()
}

/// Whether `after` carries on the sentence of `line`, both quoted from the same writer: it starts with a small letter.
fn goes_on(line: &str, after: &str) -> bool {
    let (a, b) = (marks(line), marks(after));
    a > 0 && line[..a].trim() == after[..b].trim() && after[b..].starts_with(|c: char| c.is_lowercase())
}

/// Lines longer than `width` cut at a space, with their quote marks on every part. What is left over of a quote goes in
/// front of a next line that carries on the same sentence. A web address is never cut.
pub fn wrap(text: &str, width: usize) -> String {
    let rows: Vec<&str> = text.split('\n').map(str::trim_end).collect();
    let mut out: Vec<String> = Vec::new();
    let mut n = 0;
    while n < rows.len() {
        let mut line = rows[n].to_string();
        n += 1;
        if length(&line) <= width {
            out.push(line);
            continue;
        }
        while n < rows.len() && goes_on(&line, rows[n]) {
            line.push(' ');
            line.push_str(&rows[n][marks(rows[n])..]);
            n += 1;
        }
        let at = marks(&line);
        let (mark, words) = if length(&line[..at]) > width / 2 { ("", line.as_str()) } else { line.split_at(at) };
        let room = width - length(mark);
        let start = words.len() - words.trim_start().len();
        let (mut row, mut begun) = (words[..start].to_string(), false);
        for word in words[start..].split(' ') {
            if begun && length(&row) + 1 + length(word) > room {
                out.push(format!("{mark}{}", row.trim_end()));
                row.clear();
                begun = false;
            }
            if begun {
                row.push(' ');
            } else if word.is_empty() {
                continue;                                    // spaces where the line was cut
            }
            row.push_str(word);
            begun = true;
            if !row.contains("://") {
                let mut from = 0;
                while let Some((cut, _)) = row[from..].char_indices().nth(room) {
                    out.push(format!("{mark}{}", &row[from..from + cut]));
                    from += cut;
                }
                row.drain(..from);
            }
        }
        out.push(format!("{mark}{}", row.trim_end()));
    }
    out.join("\n")
}

/// The letters in front of what somebody said: BS for Bill Smith, Bo for Bob.
fn initials(name: &str) -> String {
    let name = name.trim_start_matches('@').split('@').next().unwrap_or_default();
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    match words[..] {
        [] => String::new(),
        [one] => one.chars().take(2).collect(),
        [first, .., last] => first.chars().take(1).chain(last.chars().take(1)).collect(),
    }
}

/// The lines a reader and a network add under a message: a tagline, a tear line (Mystic makes ___ of the one in a reply) and where it came from.
fn without_tail<'a>(rows: &'a [&'a str]) -> &'a [&'a str] {
    let tail = |row: &&str| {
        let row = row.trim();
        row.is_empty() || row == "---" || ["--- ", "___ ", "... ", "* Origin:", "SEEN-BY:"].iter().any(|t| row.starts_with(t))
    };
    let kept = rows.iter().rposition(|row| !tail(row)).map_or(0, |n| n + 1);
    &rows[..kept]
}

/// Of a message that is answered, how much is quoted: lines, and bytes.
const MOST_QUOTED: (usize, usize) = (1000, 100_000);

/// The start of an answer: who said it, and what they said with their initials in front.
pub fn quote(from: &str, to: &str, body: &str) -> String {
    let who = initials(from);
    let rows: Vec<&str> = body.trim_matches('\n').split('\n').map(str::trim_end).collect();
    let kept = without_tail(&rows);
    let mut size = 0;
    let fits = kept.iter().take(MOST_QUOTED.0).take_while(|row| { size += row.len(); size <= MOST_QUOTED.1 }).count();
    let rest = (fits < kept.len()).then(|| format!(" {who}> [...]"));
    let said: Vec<String> = kept[..fits]
        .iter()
        .map(|row| match marks(row) {
            0 if row.is_empty() => String::new(),
            0 => format!(" {who}> {row}"),
            at => {
                let mark = row[..at].trim();
                format!(" {mark}> {}", &row[at..])
            }
        })
        .chain(rest)
        .collect();
    format!("-=> {from} wrote to {to} <=-\n\n{}\n\n", wrap(&said.join("\n"), WIDTH))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_as_a_bbs_does() {
        assert_eq!(quote("Bob", "Ann", "Dear Ann,\n\nHello.\n AB> before\n\n___ A reader\n--- MultiMail\n * Origin: here (1:2/3)\n"),
                   "-=> Bob wrote to Ann <=-\n\n Bo> Dear Ann,\n\n Bo> Hello.\n AB>> before\n\n");
        assert_eq!([initials("Bill Smith"), initials("@some_body@lemmy.example"), initials("X"), initials("?")], ["BS", "sb", "X", ""]);
        assert_eq!(quote("Bob", "All", "a -> b\n> old\n>> older"), "-=> Bob wrote to All <=-\n\n Bo> a -> b\n >> old\n >>> older\n\n");
    }

    #[test]
    fn long_lines_are_cut_at_a_space() {
        let said = "word ".repeat(20);
        let cut = wrap(&format!(" Bo> {said}\n Bo> and on it goes\n Bo> New"), 40);
        assert!(cut.lines().all(|l| l.starts_with(" Bo> ") && l.len() <= 40), "{cut}");
        assert!(cut.ends_with("word and\n Bo> on it goes\n Bo> New"), "{cut}");
        let address = format!("See https://example.org/{} now", "x".repeat(60));
        assert_eq!(wrap(&address, 40), format!("See\nhttps://example.org/{}\nnow", "x".repeat(60)));
        assert_eq!(wrap(&"é".repeat(90), 40).lines().map(length).collect::<Vec<_>>(), [40, 40, 10]);
        assert_eq!(wrap("short\n\n  kept   as it is", 40), "short\n\n  kept   as it is");
        assert!(wrap(&format!("    {}", "word ".repeat(20)), 40).starts_with("    word word"));
        let list = "Bring these to the hall on Friday, please, all of you:\nflour\nsugar";
        assert_eq!(wrap(list, 40), "Bring these to the hall on Friday,\nplease, all of you:\nflour\nsugar");      // a list stays one
    }

    #[test]
    fn a_long_text_does_not_hold_it_up() {
        let started = std::time::Instant::now();
        let said = format!("{}\n{}", "Word ".repeat(20), "and so on\n".repeat(100_000));
        let quoted = quote("Bob", "Ann", &said);
        assert!(quoted.ends_with("\n Bo> [...]\n\n") && quoted.lines().count() < 1010, "{}", quoted.lines().count());
        assert!(quote("Bob", "Ann", &"x".repeat(1_000_000)).ends_with("\n\n Bo> [...]\n\n"));
        assert!(wrap(&said, 78).len() > 900_000 && wrap(&"x".repeat(1_000_000), 78).len() > 1_000_000);
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    }
}
