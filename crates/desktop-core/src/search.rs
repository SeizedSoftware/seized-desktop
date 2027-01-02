//! What the menu finds: tools, open windows, installed programs, answers to
//! sums, and ways to put the computer away.

use crate::{calc, desk::Leave, tools, tools::Tool};

/// An installed program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// The name of its desktop entry.
    pub id: String,
    pub name: String,
    /// What it is, in a few words. May be empty.
    pub comment: String,
    /// Other words to find it with.
    pub keywords: Vec<String>,
}

/// An open window, to go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    /// The one it has in [`crate::desk::Window`].
    pub id: u64,
    pub title: String,
    /// The name of its program.
    pub app: String,
    /// The id of that, empty when it is not known.
    pub program: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Tool(&'static Tool),
    Window(Open),
    App(App),
    Leave(Leave),
    Answer(String),
}

/// Best match first. Without a query that is every tool: the rest only shows
/// once the user asks for it.
pub fn find(query: &str, windows: &[Open], apps: &[App]) -> Vec<Entry> {
    let answer = calc::answer(query).map(Entry::Answer);
    let query = query.trim().to_lowercase();
    let mut found: Vec<_> = tools::ALL
        .iter()
        .filter_map(|tool| Some((tools::score(tool, &query)?, Entry::Tool(tool))))
        .collect();
    if !query.is_empty() {
        found.extend(
            Leave::ALL
                .into_iter()
                .filter_map(|how| Some((score_leave(how, &query)?, Entry::Leave(how)))),
        );
        found.extend(windows.iter().filter_map(|window| {
            let score = score(&[&window.title, &window.app], &[], &query)?;
            Some((score, Entry::Window(window.clone())))
        }));
        found.extend(apps.iter().filter_map(|app| {
            let score = score(&[&app.name], &app.keywords, &query)?;
            Some((score, Entry::App(app.clone())))
        }));
    }
    // A stable sort, so equal matches keep their order: tools, and then a
    // window before the program that would open another one.
    found.sort_by_key(|(score, entry)| {
        let is_asked = matches!(entry, Entry::Leave(how) if is_asked_for(*how, &query));
        (!is_asked, *score)
    });
    answer
        .into_iter()
        .chain(found.into_iter().map(|(_, entry)| entry))
        .collect()
}

/// How well it matches, like [`score`]. Few letters find nothing: who types
/// `s` for a screenshot should not get to put the computer to sleep.
fn score_leave(how: Leave, query: &str) -> Option<u32> {
    let query = without_spaces(query);
    if query.chars().count() < 3 {
        return None;
    }
    let starts = |words: &&str| without_spaces(words).starts_with(&query);
    if starts(&how.name()) {
        return Some(0);
    }
    how.words().iter().any(starts).then_some(1)
}

/// Whether the user typed all of it, so it is what they are after.
fn is_asked_for(how: Leave, query: &str) -> bool {
    let query = without_spaces(query);
    let mut words = how.words().iter().copied().chain([how.name()]);
    words.any(|words| without_spaces(words) == query)
}

/// `power off`, `Power off` and `poweroff` are the same.
fn without_spaces(words: &str) -> String {
    words.split_whitespace().collect::<String>().to_lowercase()
}

/// Lower is better. `None` means no match. A name that starts with the query goes
/// before one that has it further on.
fn score(names: &[&str], keywords: &[String], query: &str) -> Option<u32> {
    let names: Vec<_> = names.iter().map(|name| name.to_lowercase()).collect();
    if names.iter().any(|name| name.starts_with(query)) {
        return Some(0);
    }
    query
        .split_whitespace()
        .map(|word| {
            let mut parts = names.iter().flat_map(|name| name.split_whitespace());
            if parts.any(|part| part.starts_with(word)) {
                Some(1)
            } else if keywords.iter().any(|keyword| keyword.starts_with(word)) {
                Some(2)
            } else {
                None
            }
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ToolId;

    fn app(name: &str, keyword: &str) -> App {
        App {
            id: name.into(),
            name: name.into(),
            comment: String::new(),
            keywords: vec![keyword.into()],
        }
    }

    fn names(query: &str) -> Vec<String> {
        let apps = [
            app("Firefox", "internet"),
            app("Text Editor", "notepad"),
            app("Editor Pro", "x"),
        ];
        let name = |entry| match entry {
            Entry::Tool(tool) => tool.name.to_owned(),
            Entry::Window(window) => window.title,
            Entry::App(app) => app.name,
            Entry::Leave(how) => how.name().to_owned(),
            Entry::Answer(answer) => answer,
        };
        find(query, &[], &apps).into_iter().map(name).collect()
    }

    #[test]
    fn programs_only_show_when_asked_for() {
        assert_eq!(names("").len(), tools::ALL.len());
        assert_eq!(names("fire"), ["Firefox"]);
        assert_eq!(names("intern"), ["Firefox"]);
        assert_eq!(
            names("editor"),
            ["Video editor", "Editor Pro", "Text Editor"]
        );
    }

    #[test]
    fn tools_go_before_programs_that_match_as_well() {
        let found = find("text", &[], &[app("Text Editor", "x")]);
        assert!(matches!(&found[0], Entry::Tool(tool) if tool.id == ToolId::CopyText));
        assert!(found.iter().any(|entry| matches!(entry, Entry::App(_))));
    }

    #[test]
    fn an_open_window_goes_before_its_program() {
        let windows = [Open {
            id: 7,
            title: "Trains to Ghent".into(),
            app: "Firefox".into(),
            program: "firefox".into(),
        }];
        let apps = [app("Firefox", "internet")];
        let found = find("fire", &windows, &apps);
        assert!(matches!(&found[..], [Entry::Window(one), Entry::App(_)] if one.id == 7));
        assert_eq!(find("ghent", &windows, &apps).len(), 1);
        let browsing = find("", &windows, &apps);
        assert!(browsing.iter().all(|one| matches!(one, Entry::Tool(_))));
    }

    #[test]
    fn the_way_to_leave_comes_first_once_it_is_typed() {
        for (query, name) in [
            ("poweroff", "Power off"),
            ("Power off", "Power off"),
            ("shutdown", "Power off"),
            ("afsluiten", "Power off"),
            ("sleep", "Sleep"),
            ("slaapstand", "Sleep"),
            ("reboot", "Restart"),
            ("logout", "Log out"),
            ("lock", "Lock"),
        ] {
            assert_eq!(names(query)[0], name, "{query}");
        }
        let app = app("Sleep", "x");
        assert!(matches!(find("sleep", &[], &[app])[0], Entry::Leave(_)));
        // A few letters are not enough to end up there by accident.
        for query in ["s", "p", "po", "lo", "screen"] {
            let found = find(query, &[], &[]);
            assert!(
                !found.iter().any(|one| matches!(one, Entry::Leave(_))),
                "{query}"
            );
        }
    }

    #[test]
    fn an_answer_comes_first() {
        assert_eq!(names("2*21"), ["42"]);
    }
}
