//! What the menu finds: tools, installed programs and answers to sums.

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Tool(&'static Tool),
    App(App),
    Answer(String),
}

/// Best match first. Without a query that is every tool: programs and sums only
/// show once the user asks for them.
pub fn find(query: &str, apps: &[App]) -> Vec<Entry> {
    let answer = calc::answer(query).map(Entry::Answer);
    let query = query.trim().to_lowercase();
    let mut found: Vec<_> = tools::ALL
        .iter()
        .filter_map(|tool| Some((tools::score(tool, &query)?, Entry::Tool(tool))))
        .collect();
    if !query.is_empty() {
        let apps = apps.iter();
        found.extend(apps.filter_map(|app| Some((score(app, &query)?, Entry::App(app.clone())))));
    }
    // A stable sort, so equal matches keep their order, with tools first.
    found.sort_by_key(|(score, _)| *score);
    answer
        .into_iter()
        .chain(found.into_iter().map(|(_, entry)| entry))
        .collect()
}

/// Lower is better. `None` means no match. A name that starts with the query goes
/// before one that has it further on.
fn score(app: &App, query: &str) -> Option<u32> {
    let name = app.name.to_lowercase();
    if name.starts_with(query) {
        return Some(0);
    }
    query
        .split_whitespace()
        .map(|word| {
            if name.split_whitespace().any(|part| part.starts_with(word)) {
                Some(1)
            } else if app.keywords.iter().any(|keyword| keyword.starts_with(word)) {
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
            Entry::App(app) => app.name,
            Entry::Answer(answer) => answer,
        };
        find(query, &apps).into_iter().map(name).collect()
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
        let found = find("text", &[app("Text Editor", "x")]);
        assert!(matches!(&found[0], Entry::Tool(tool) if tool.id == ToolId::CopyText));
        assert!(found.iter().any(|entry| matches!(entry, Entry::App(_))));
    }

    #[test]
    fn an_answer_comes_first() {
        assert_eq!(names("2*21"), ["42"]);
    }
}
