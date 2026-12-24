//! Finds details in text that people rather keep to themselves: addresses,
//! phone numbers, account numbers and keys. It knows patterns, not meaning, so
//! it can miss some.

use crate::Area;

/// A word, and where it is in the picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub area: Area,
    /// Words with the same number are on one line, in order.
    pub line: usize,
}

/// A number can be written as at most this many words, as an IBAN is.
const MOST_WORDS: usize = 9;

/// How keys of well-known services start.
const KEY_STARTS: &[&str] = &[
    "sk-",
    "sk_",
    "pk_",
    "rk_",
    "ghp_",
    "gho_",
    "ghs_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "AIza",
    "eyJ",
];

/// Where the private details are. A detail of several words is one area.
pub fn find(words: &[Word]) -> Vec<Area> {
    let mut areas = Vec::new();
    for line in words.chunk_by(|a, b| a.line == b.line) {
        let mut start = 0;
        while start < line.len() {
            let most = MOST_WORDS.min(line.len() - start);
            // The longest first: part of a number can look like a number too.
            let found = (1..=most)
                .rev()
                .find(|count| is_private(&line[start..start + count]));
            if let Some(count) = found {
                let parts = line[start..start + count].iter().map(|word| word.area);
                areas.extend(parts.reduce(around));
            }
            start += found.unwrap_or(1);
        }
    }
    areas
}

fn around(a: Area, b: Area) -> Area {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Area {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

fn is_private(words: &[Word]) -> bool {
    let edge = |c: char| ",.;:\"'<>[]{}|".contains(c);
    let texts: Vec<&str> = words.iter().map(|w| w.text.trim_matches(edge)).collect();
    if let [text] = texts[..]
        && (is_mail(text) || is_key(text) || is_network_address(text))
    {
        return true;
    }
    // "IBAN:" and "Tel." stand before a number and are not part of it.
    if texts.iter().any(|text| text.is_empty()) {
        return false;
    }
    is_phone(&texts) || is_card(&texts) || is_bank_account(&texts)
}

fn is_mail(text: &str) -> bool {
    text.split_once('@').is_some_and(|(name, host)| {
        let end = host.rsplit_once('.').map_or("", |(_, end)| end);
        !name.is_empty() && end.len() >= 2 && end.chars().all(|c| c.is_ascii_alphabetic())
    })
}

fn is_key(text: &str) -> bool {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "_-.=+".contains(c);
    // It may follow a name, as in KEY=value.
    text.split(['=', ':', '"', '\'']).any(|part| {
        let known = KEY_STARTS.iter().any(|start| part.starts_with(start));
        let has = |kind: fn(&char) -> bool| part.chars().filter(kind).count();
        let is_mixed = has(char::is_ascii_uppercase) >= 3
            && has(char::is_ascii_lowercase) >= 3
            && has(char::is_ascii_digit) >= 3;
        let least = if known { 16 } else { 24 };
        part.len() >= least && part.chars().all(is_plain) && (known || is_mixed)
    })
}

fn is_network_address(text: &str) -> bool {
    let text = text.split([':', '/']).next().unwrap_or_default();
    text.parse::<std::net::Ipv4Addr>()
        .is_ok_and(|address| !address.is_loopback() && !address.is_unspecified())
}

fn digits(text: &str) -> Vec<u32> {
    text.chars().filter_map(|c| c.to_digit(10)).collect()
}

fn is_phone(texts: &[&str]) -> bool {
    let is_part = |text: &&str| {
        text.chars()
            .all(|c| c.is_ascii_digit() || "+-()./".contains(c))
    };
    if !texts.iter().all(is_part) || texts.iter().any(|text| is_date(text)) {
        return false;
    }
    let text = texts.join(" ");
    let count = digits(&text).len();
    let groups = text.split(|c: char| !c.is_ascii_digit());
    let groups: Vec<_> = groups.map(str::len).filter(|length| *length > 0).collect();
    let is_decimal = groups.len() == 2 && text.contains('.');
    let starts = text.starts_with(['+', '0']) || text.starts_with("(0") || text.starts_with("(+");
    (9..=15).contains(&count) && !is_decimal && (starts || groups == [3, 3, 4])
}

fn is_date(text: &str) -> bool {
    let groups: Vec<_> = text.split(['-', '.', '/']).map(str::len).collect();
    matches!(groups[..], [1..=2, 1..=2, 2 | 4] | [4, 1..=2, 1..=2])
}

fn is_card(texts: &[&str]) -> bool {
    let text = texts.concat();
    let digits = digits(&text);
    let is_plain = text.chars().all(|c| c.is_ascii_digit() || c == '-');
    // Every second digit from the end counts double: the check in each card.
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(place, digit)| match place % 2 {
            0 => *digit,
            _ => digit * 2 / 10 + digit * 2 % 10,
        })
        .sum();
    is_plain && (13..=19).contains(&digits.len()) && sum > 0 && sum.is_multiple_of(10)
}

fn is_bank_account(texts: &[&str]) -> bool {
    let text = texts.concat();
    let is_shaped = (15..=34).contains(&text.len())
        && text
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && text.chars().take(2).all(|c| c.is_ascii_uppercase())
        && text.chars().skip(2).take(2).all(|c| c.is_ascii_digit());
    // With its first four at the end and letters as numbers, an IBAN leaves 1.
    let moved = text.chars().skip(4).chain(text.chars().take(4));
    let rest = moved.filter_map(|c| c.to_digit(36)).fold(0, |rest, value| {
        (rest * if value < 10 { 10 } else { 100 } + value) % 97
    });
    is_shaped && rest == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many words of each line are hidden, as the areas cover them.
    fn hidden(line: &str) -> Vec<(u32, u32)> {
        let words: Vec<_> = line
            .split(' ')
            .enumerate()
            .map(|(at, text)| Word {
                text: text.to_owned(),
                area: Area {
                    x: at as u32 * 10,
                    y: 0,
                    width: 10,
                    height: 5,
                },
                line: 0,
            })
            .collect();
        let areas = find(&words).into_iter();
        areas.map(|area| (area.x / 10, area.width / 10)).collect()
    }

    #[test]
    fn details_are_found_whole() {
        assert_eq!(hidden("Mail jan@example.com, please"), [(1, 1)]);
        assert_eq!(
            hidden("Tel. +31 6 1234 5678 or 555-123-4567"),
            [(1, 4), (6, 1)]
        );
        assert_eq!(hidden("Call 06-12345678 today"), [(1, 1)]);
        assert_eq!(hidden("Card 4111 1111 1111 1111 12/28"), [(1, 4)]);
        assert_eq!(hidden("IBAN: NL91 ABNA 0417 1643 00 Jan"), [(1, 5)]);
        assert_eq!(hidden("KEY=sk-test-51Habcdefghijk done"), [(0, 1)]);
        assert_eq!(hidden("from 203.0.113.7:443 to"), [(1, 1)]);
    }

    #[test]
    fn ordinary_text_stays() {
        for line in [
            "Invoice 2026-118 of 17-12-2026 14:30",
            "Total due: 1,250.00 euro for 12 x 104.17",
            "From 01-02-2026 12 to 05-02-2026 18",
            "@robin saved screenshot-2026-12-17-140323.png",
            "pi is 3.14159265358979 and 0.123456789",
            "version 0.13.0 on 127.0.0.1",
            "/home/me/projects/Desktop2026/ReadMe100.md",
        ] {
            assert_eq!(hidden(line), [], "{line}");
        }
    }

    #[test]
    fn a_detail_does_not_go_on_to_the_next_line() {
        let word = |text: &str, line| Word {
            text: text.to_owned(),
            area: Area {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            line,
        };
        assert!(find(&[word("06", 0), word("12345678", 1)]).is_empty());
    }
}
