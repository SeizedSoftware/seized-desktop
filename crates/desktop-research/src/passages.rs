//! Chooses the parts of pages that are about the question, as a model reads
//! slowly and forgets what is in the middle.

use std::collections::{HashMap, HashSet};

/// About this many letters in one passage.
const LENGTH: usize = 700;

/// How good the best part of a page has to be, beside the best of all.
const RELATED: f32 = 0.45;

/// The best parts of each page, in their own order. `room` is how many letters
/// there may be in all of them together.
pub fn choose(question: &str, pages: &[String], room: usize) -> Vec<String> {
    let wanted = words(question);
    let passages: Vec<(usize, String)> = pages
        .iter()
        .enumerate()
        .flat_map(|(page, text)| split(text).into_iter().map(move |passage| (page, passage)))
        .collect();
    let found: Vec<HashSet<String>> = passages
        .iter()
        .map(|(_, passage)| {
            let all = words(passage);
            wanted.intersection(&all).cloned().collect()
        })
        .collect();
    // A word that is everywhere tells little.
    let mut common: HashMap<&String, usize> = HashMap::new();
    for word in found.iter().flatten() {
        *common.entry(word).or_default() += 1;
    }
    let count = passages.len() as f32;
    let mut places = HashMap::new();
    let mut scores: Vec<(f32, usize)> = found
        .iter()
        .enumerate()
        .map(|(at, found)| {
            let worth = |word| (1.0 + count / common[word] as f32).ln();
            let score: f32 = found.iter().map(worth).sum();
            let place: &mut usize = places.entry(passages[at].0).or_default();
            *place += 1;
            // The start of a page tells what it is about.
            (score + if *place == 1 { 1.0 } else { 0.0 }, at)
        })
        .collect();
    scores.sort_by(|one, other| other.0.total_cmp(&one.0));
    // A page without one good part is about something else.
    let best = scores.first().map_or(0.0, |(score, _)| *score);
    let about: HashSet<usize> = scores
        .iter()
        .filter(|(score, _)| *score >= best * RELATED)
        .map(|(_, at)| passages[*at].0)
        .collect();

    // So that one long page does not take everything.
    let most = 2 * room / pages.len().max(1);
    let mut used = vec![0; pages.len()];
    let mut left = room;
    let mut chosen = Vec::new();
    for (score, at) in scores {
        let (page, length) = (passages[at].0, passages[at].1.len());
        if score > 0.0
            && about.contains(&page)
            && length <= left
            && used[page] + length <= most.max(LENGTH * 2)
        {
            used[page] += length;
            left -= length;
            chosen.push(at);
        }
    }
    chosen.sort_unstable();
    let mut texts = vec![String::new(); pages.len()];
    let mut last = None;
    for at in chosen {
        let (page, passage) = &passages[at];
        if !texts[*page].is_empty() {
            let follows = last == Some(at.wrapping_sub(1));
            texts[*page].push_str(if follows { "\n" } else { "\n[...]\n" });
        }
        texts[*page].push_str(passage);
        last = Some(at);
    }
    texts
}

fn split(text: &str) -> Vec<String> {
    let mut passages = Vec::new();
    let mut passage = String::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        // Some pages are one endless line.
        let mut rest = line;
        while !rest.is_empty() {
            let mut end = rest.len().min(LENGTH);
            while !rest.is_char_boundary(end) {
                end -= 1;
            }
            let (piece, after) = rest.split_at(end);
            if !passage.is_empty() && passage.len() + piece.len() > LENGTH {
                passages.push(std::mem::take(&mut passage));
            }
            if !passage.is_empty() {
                passage.push('\n');
            }
            passage.push_str(piece);
            rest = after;
        }
    }
    if !passage.is_empty() {
        passages.push(passage);
    }
    passages
}

fn words(text: &str) -> HashSet<String> {
    const SMALL: [&str; 24] = [
        "the", "and", "for", "what", "how", "why", "who", "when", "are", "was", "does", "with",
        "that", "this", "from", "een", "het", "van", "wat", "hoe", "wie", "zijn", "voor", "met",
    ];
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| word.chars().count() > 2 || word.chars().any(char::is_numeric))
        .map(str::to_lowercase)
        .filter(|word| !SMALL.contains(&word.as_str()))
        // Also finds the plural.
        .map(|word| word.strip_suffix('s').map(str::to_owned).unwrap_or(word))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_about_the_question_is_chosen() {
        let filler = "Nothing of interest here at all, only talk.\n".repeat(80);
        let page = format!("{filler}Parrots can live for eighty years.\n{filler}");
        let chosen = choose("How old does a parrot get?", &[page, "Bread".into()], 2000);
        assert!(chosen[0].contains("eighty") && chosen[0].contains("[...]"));
        assert!(chosen[0].len() < 2100);
        assert_eq!(chosen[1], "");
        assert!(choose("", &[], 10).is_empty());
        assert_eq!(split(&"é".repeat(1000)).concat().chars().count(), 1000);
    }
}
