//! Which message each one answers. A network's own name for it is surest. A board says so by number, but often about a
//! message the member never had, so the subject is looked at too.

use std::collections::{BTreeMap, HashMap};

/// A message of one area, as far as threads go.
#[derive(Default)]
pub struct Item {
    pub code: String,
    pub reply_to: String,
    pub net_id: String,
    pub net_reply: String,
    pub subject: String,
}

/// Letters of a subject in a QWK header, where a longer one is cut.
const CUT: usize = 25;

/// A subject without the Re: in front, and whether there was one.
fn bare(subject: &str) -> (String, bool) {
    let mut rest = subject.trim();
    loop {
        let start: String = rest.chars().take(3).collect::<String>().to_lowercase();
        if start != "re:" {
            break;
        }
        rest = rest[3..].trim_start();
    }
    (rest.to_lowercase(), rest.len() < subject.trim().len())
}

/// The message each one answers, by its place in `items`, which are oldest first. None starts a thread. There is never
/// a circle in it, whatever a board says. A board may number again from 1, and subjects come back, so of several it is
/// the nearest before.
pub fn parents(items: &[Item]) -> Vec<Option<usize>> {
    let subjects: Vec<(String, bool)> = items.iter().map(|m| bare(&m.subject)).collect();
    let mut by_code: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut by_net: HashMap<&str, Vec<usize>> = HashMap::new();
    for (n, item) in items.iter().enumerate() {
        by_code.entry(&item.code).or_default().push(n);
        by_net.entry(&item.net_id).or_default().push(n);
    }
    let nearest = |among: &HashMap<&str, Vec<usize>>, name: &str, n: usize| {
        let all = among.get(name).filter(|_| !name.is_empty())?;
        let later = all.partition_point(|m| *m < n);
        if later > 0 { Some(all[later - 1]) } else { all.iter().copied().find(|m| *m != n) }
    };
    let mut out: Vec<Option<usize>> = Vec::with_capacity(items.len());
    let mut last: BTreeMap<&str, usize> = BTreeMap::new();                  // the last to start a talk on each subject
    for (n, item) in items.iter().enumerate() {
        let (subject, re) = &subjects[n];
        let answers = *re || !item.reply_to.is_empty() || !item.net_reply.is_empty();
        let named = nearest(&by_net, &item.net_reply, n).or_else(|| nearest(&by_code, &item.reply_to, n));
        out.push(named.or_else(|| {
            let cut = item.subject.chars().count() == CUT;
            let (whole, m) = last.range(subject.as_str()..).next().filter(|_| answers && !subject.is_empty())?;
            (whole == subject || (cut && whole.starts_with(subject.as_str()))).then_some(*m)
        }));
        if answers {
            last.entry(subject).or_insert(n);
        } else {
            last.insert(subject, n);
        }
    }
    // up from each message, over every one only once: coming back to where this walk has been is a circle
    let mut seen = vec![usize::MAX; out.len()];
    for n in 0..out.len() {
        let mut at = n;
        while seen[at] == usize::MAX {
            seen[at] = n;
            let Some(up) = out[at] else { break };
            at = up;
        }
        if seen[at] == n {
            out[at] = None;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(items: &[(&str, &str, &str)]) -> Vec<Option<usize>> {
        let items: Vec<Item> = items
            .iter()
            .map(|(code, reply_to, subject)| Item { code: code.to_string(), reply_to: reply_to.to_string(), subject: subject.to_string(), ..Default::default() })
            .collect();
        parents(&items)
    }

    #[test]
    fn by_number_then_by_subject() {
        assert_eq!(found(&[("1", "", "Hello"), ("2", "1", "Re: Hello"), ("3", "2", "Changed")]), [None, Some(0), Some(1)]);
        assert_eq!(found(&[("1", "", "Hello"), ("5", "4", "Re: hello"), ("6", "", "RE: Re: Hello")]), [None, Some(0), Some(0)]);
        assert_eq!(found(&[("1", "", "News"), ("2", "", "News"), ("3", "99", "Other")]), [None, None, None]);
        assert_eq!(found(&[("1", "", "This subject is a good deal longer"), ("2", "", "Re: This subject is a goo")]), [None, Some(0)]);
        assert_eq!(found(&[("1", "", "Hé"), ("2", "", "Reé")]), [None, None]);
    }

    #[test]
    fn a_networks_name_comes_first() {
        let item = |code: &str, reply_to: &str, net_id: &str, net_reply: &str| {
            Item { code: code.into(), reply_to: reply_to.into(), net_id: net_id.into(), net_reply: net_reply.into(), subject: format!("Subject {code}") }
        };
        let items = [item("1", "", "<a>", ""), item("2", "", "<b>", ""), item("3", "1", "", "<b>"), item("4", "1", "", "<gone>"), item("5", "", "", "")];
        assert_eq!(parents(&items), [None, None, Some(1), Some(0), None]);
    }

    #[test]
    fn the_nearest_before_of_several() {
        assert_eq!(found(&[("5", "", "Cooking"), ("5", "", "Trains"), ("6", "5", "Re: Trains")]), [None, None, Some(1)]);
        assert_eq!(found(&[("1", "", "Test"), ("2", "", "Test"), ("3", "", "Re: Test"), ("4", "", "Re: Test")]), [None, None, Some(1), Some(1)]);
    }

    #[test]
    fn a_big_area_does_not_hold_it_up() {
        let started = std::time::Instant::now();
        let chain: Vec<Item> = (0..200_000).map(|n: usize| Item { code: n.to_string(), reply_to: n.saturating_sub(1).to_string(), subject: "x".into(), ..Default::default() }).collect();
        assert_eq!(parents(&chain).iter().filter(|p| p.is_none()).count(), 1);
        let cut: Vec<Item> = (0..100_000).map(|n| Item { code: n.to_string(), subject: format!("Re: {n:021}"), ..Default::default() }).collect();
        assert!(parents(&cut).iter().all(Option::is_none));
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
    }

    #[test]
    fn never_a_circle() {
        assert_eq!(found(&[("1", "1", "a")]), [None]);
        let around = found(&[("1", "3", "a"), ("2", "1", "b"), ("3", "2", "c"), ("4", "3", "d")]);
        assert_eq!(around, [None, Some(0), Some(1), Some(2)]);
        assert_eq!(found(&[("1", "2", "a"), ("2", "3", "b"), ("3", "2", "c")]), [Some(1), None, Some(1)]);
    }
}
