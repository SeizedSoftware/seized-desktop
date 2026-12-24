//! Emoji and symbols to pick from: names, groups, and finding them by words.
//!
//! The emoji and their keywords come from emojibase-data (MIT, see
//! `assets/emoji/LICENSE-emojibase`); the symbols are Seized Desktop's own list.

use std::sync::OnceLock;

/// Where a glyph belongs, in the order the picker shows the groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Smileys,
    People,
    Nature,
    Food,
    Travel,
    Activities,
    Objects,
    Signs,
    Flags,
    /// Arrows, maths, money, typography and keys: what a keyboard lacks.
    Symbols,
}

impl Group {
    pub const ALL: [Self; 10] = [
        Self::Smileys,
        Self::People,
        Self::Nature,
        Self::Food,
        Self::Travel,
        Self::Activities,
        Self::Objects,
        Self::Signs,
        Self::Flags,
        Self::Symbols,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Smileys => "Smileys",
            Self::People => "People",
            Self::Nature => "Nature",
            Self::Food => "Food",
            Self::Travel => "Travel",
            Self::Activities => "Activities",
            Self::Objects => "Objects",
            Self::Signs => "Signs",
            Self::Flags => "Flags",
            Self::Symbols => "Symbols",
        }
    }

    /// The group numbers of emojibase.
    fn from_number(number: u8) -> Option<Self> {
        Some(match number {
            0 => Self::Smileys,
            1 => Self::People,
            3 => Self::Nature,
            4 => Self::Food,
            5 => Self::Travel,
            6 => Self::Activities,
            7 => Self::Objects,
            8 => Self::Signs,
            9 => Self::Flags,
            _ => return None,
        })
    }
}

/// One emoji or symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyph {
    pub text: &'static str,
    pub name: &'static str,
    pub group: Group,
    /// More words it can be found by, separated by spaces.
    pub keywords: &'static str,
}

const EMOJI: &str = include_str!("../../../assets/emoji/emoji.tsv");

/// Symbols a keyboard lacks: the glyph, its name and words to find it by.
const SYMBOLS: &[(&str, &str, &str)] = &[
    ("→", "arrow", "right to rightwards"),
    ("←", "arrow left", "back leftwards"),
    ("↑", "arrow up", "upwards"),
    ("↓", "arrow down", "downwards"),
    ("↔", "arrow left right", "both"),
    ("⇒", "rightwards double arrow", "implies arrow"),
    ("↩", "return arrow", "enter undo"),
    ("✓", "check mark", "tick done yes ok"),
    ("✗", "ballot x", "cross no wrong"),
    ("•", "bullet", "dot point list"),
    ("·", "middle dot", "dot interpunct"),
    ("…", "ellipsis", "dots more"),
    ("—", "em dash", "dash long"),
    ("–", "en dash", "dash range"),
    ("“", "left double quote", "quote quotation"),
    ("”", "right double quote", "quote quotation"),
    ("‘", "left single quote", "quote apostrophe"),
    ("’", "right single quote", "quote apostrophe"),
    ("„", "low double quote", "quote dutch german"),
    ("«", "left guillemet", "quote french"),
    ("»", "right guillemet", "quote french"),
    ("€", "euro", "money currency"),
    ("£", "pound", "money currency sterling"),
    ("¥", "yen", "money currency"),
    ("¢", "cent", "money currency"),
    ("°", "degree", "temperature angle"),
    ("±", "plus minus", "maths tolerance"),
    ("×", "multiplication", "times maths"),
    ("÷", "division", "divide maths"),
    ("≠", "not equal", "maths"),
    ("≈", "almost equal", "approximately maths"),
    ("≤", "less or equal", "maths"),
    ("≥", "greater or equal", "maths"),
    ("∞", "infinity", "maths endless"),
    ("√", "square root", "maths"),
    ("∑", "sum", "sigma maths"),
    ("π", "pi", "maths greek"),
    ("µ", "micro", "mu greek"),
    ("Δ", "delta", "change greek"),
    ("Ω", "omega", "ohm greek"),
    ("½", "one half", "fraction"),
    ("¼", "one quarter", "fraction"),
    ("¾", "three quarters", "fraction"),
    ("²", "superscript two", "squared power"),
    ("³", "superscript three", "cubed power"),
    ("©", "copyright", "legal"),
    ("®", "registered", "legal trademark"),
    ("™", "trade mark", "legal"),
    ("§", "section", "legal paragraph"),
    ("¶", "pilcrow", "paragraph"),
    ("†", "dagger", "footnote"),
    ("⌘", "command key", "mac key"),
    ("⌥", "option key", "alt mac key"),
    ("⇧", "shift key", "key"),
    ("⌃", "control key", "ctrl key"),
    ("⏎", "return key", "enter key"),
    ("⌫", "backspace key", "delete erase key"),
    ("⎋", "escape key", "esc key"),
    ("★", "black star", "favourite rating"),
    ("☆", "white star", "favourite rating"),
    ("♥", "heart suit", "love"),
    ("♪", "music note", "song"),
    ("☐", "ballot box", "checkbox todo"),
    ("☑", "ballot box with check", "checkbox done"),
    ("‰", "per mille", "percent thousand"),
    ("№", "numero", "number"),
];

/// Every glyph: the emoji in Unicode's order, then the symbols.
pub fn all() -> &'static [Glyph] {
    static ALL: OnceLock<Vec<Glyph>> = OnceLock::new();
    ALL.get_or_init(|| {
        let emoji = EMOJI.lines().filter_map(|line| {
            let mut parts = line.split('\t');
            let text = parts.next()?;
            let group = Group::from_number(parts.next()?.parse().ok()?)?;
            let name = parts.next()?;
            let keywords = parts.next().unwrap_or_default();
            Some(Glyph {
                text,
                name,
                group,
                keywords,
            })
        });
        let symbols = SYMBOLS.iter().map(|&(text, name, keywords)| Glyph {
            text,
            name,
            group: Group::Symbols,
            keywords,
        });
        emoji.chain(symbols).collect()
    })
}

/// The glyphs of one group.
pub fn in_group(group: Group) -> impl Iterator<Item = &'static Glyph> {
    all().iter().filter(move |glyph| glyph.group == group)
}

/// The glyphs whose name or keywords start with every word of `query`, best
/// first: a name that starts with the query, then a word of the name, then a
/// keyword. At most `limit`.
pub fn find(query: &str, limit: usize) -> Vec<&'static Glyph> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, usize, &'static Glyph)> = all()
        .iter()
        .enumerate()
        .filter_map(|(order, glyph)| Some((rank(glyph, &words)?, order, glyph)))
        .collect();
    // Then the shortest name: the plainest match.
    found.sort_by_key(|&(rank, order, glyph)| (rank, glyph.name.len(), order));
    found
        .into_iter()
        .take(limit)
        .map(|(_, _, glyph)| glyph)
        .collect()
}

/// Lower is better; `None` when a word matches nothing.
fn rank(glyph: &Glyph, words: &[String]) -> Option<u8> {
    let name = glyph.name.to_lowercase();
    let mut worst = 0;
    for word in words {
        let in_name = name
            .split([' ', '-', ':'])
            .any(|part| part.starts_with(word.as_str()));
        let rank = if name.starts_with(word.as_str()) {
            0
        } else if in_name {
            1
        } else if glyph
            .keywords
            .split(' ')
            .any(|keyword| keyword.starts_with(word.as_str()))
        {
            2
        } else {
            return None;
        };
        worst = worst.max(rank);
    }
    Some(worst)
}

/// The glyphs of `texts`, as kept for "recently used", known ones only.
pub fn by_text<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<&'static Glyph> {
    texts
        .into_iter()
        .filter_map(|text| all().iter().find(|glyph| glyph.text == text))
        .collect()
}

/// `recent` with `used` put first, at most `keep` long.
pub fn remember(recent: &[String], used: &str, keep: usize) -> Vec<String> {
    let mut list = vec![used.to_owned()];
    list.extend(recent.iter().filter(|text| *text != used).cloned());
    list.truncate(keep);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_has_glyphs_and_the_list_is_read_whole() {
        assert!(all().len() > 1800, "{}", all().len());
        for group in Group::ALL {
            assert!(in_group(group).next().is_some(), "{group:?}");
        }
    }

    #[test]
    fn finds_by_name_first_then_keywords() {
        let found = find("thumbs", 5);
        // Some emoji end in a variation selector, which asks for the colour form.
        let plain = |glyph: &&Glyph| glyph.text.trim_end_matches('\u{fe0f}').to_owned();
        assert_eq!(found.first().map(plain).as_deref(), Some("👍"));
        let happy = find("happy", 50);
        assert!(happy.iter().any(|glyph| glyph.text == "😀"));
        assert_eq!(find("arrow", 1).first().map(|glyph| glyph.text), Some("→"));
        assert!(find("arrow left", 3).iter().any(|glyph| glyph.text == "←"));
        assert!(find("euro", 3).iter().any(|glyph| glyph.text == "€"));
        assert!(find("zzzqqq", 10).is_empty());
        assert!(find("   ", 10).is_empty());
    }

    #[test]
    fn recently_used_comes_first_once() {
        let recent = vec!["😀".to_owned(), "👍".to_owned(), "→".to_owned()];
        assert_eq!(remember(&recent, "👍", 3), ["👍", "😀", "→"]);
        assert_eq!(remember(&recent, "✓", 3), ["✓", "😀", "👍"]);
        assert_eq!(by_text(["😀", "nope"]).len(), 1);
    }
}
