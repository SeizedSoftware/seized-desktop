//! What the menu finds: tools, open windows, installed programs and answers to
//! sums.

use crate::{calc, tools, tools::Tool};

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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Tool(&'static Tool),
    Window(Open),
    App(App),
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
    found.sort_by_key(|(score, _)| *score);
    answer
        .into_iter()
        .chain(found.into_iter().map(|(_, entry)| entry))
        .collect()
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
        }];
        let apps = [app("Firefox", "internet")];
        let found = find("fire", &windows, &apps);
        assert!(matches!(&found[..], [Entry::Window(one), Entry::App(_)] if one.id == 7));
        assert_eq!(find("ghent", &windows, &apps).len(), 1);
        let browsing = find("", &windows, &apps);
        assert!(browsing.iter().all(|one| matches!(one, Entry::Tool(_))));
    }

    #[test]
    fn an_answer_comes_first() {
        assert_eq!(names("2*21"), ["42"]);
    }
}
