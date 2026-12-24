//! Understands the little Markdown that models write.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(Vec<Piece>),
    Text(Vec<Piece>),
    /// With its mark, such as `•` or `2.`, and how deep it is.
    Point(String, usize, Vec<Piece>),
    Code(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Plain(String),
    Strong(String),
    Code(String),
    /// The number of a source.
    Source(usize),
}

/// Also when the end is still missing. Models sometimes make up a source, so
/// numbers above `sources` are left out, and so are lines with only numbers.
pub fn read(text: &str, sources: usize) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut lines = text.lines();
    let mut joins = false;
    while let Some(line) = lines.next() {
        let inside = line.trim_start();
        let depth = (line.len() - inside.len()) / 2;
        if inside.starts_with("```") {
            let code = lines
                .by_ref()
                .take_while(|line| !line.trim_start().starts_with("```"));
            blocks.push(Block::Code(code.collect::<Vec<_>>().join("\n")));
            joins = false;
        } else if inside.is_empty() {
            joins = false;
        } else if let Some(title) = heading(inside) {
            blocks.push(Block::Heading(pieces(title)));
            joins = false;
        } else if let Some((mark, rest)) = point(inside) {
            blocks.push(Block::Point(mark, depth.min(3), pieces(rest)));
            joins = false;
        } else if let (true, Some(Block::Text(last))) = (joins, blocks.last_mut()) {
            last.push(Piece::Plain(" ".to_owned()));
            last.extend(pieces(inside));
        } else {
            blocks.push(Block::Text(pieces(inside)));
            joins = true;
        }
    }
    for block in &mut blocks {
        if let Block::Heading(pieces) | Block::Text(pieces) | Block::Point(_, _, pieces) = block {
            pieces.retain(|piece| !matches!(piece, Piece::Source(number) if *number > sources));
        }
    }
    blocks.retain(|block| match block {
        Block::Text(pieces) => pieces.iter().any(|piece| match piece {
            Piece::Source(_) => false,
            Piece::Plain(words) => !words.trim().is_empty(),
            _ => true,
        }),
        _ => true,
    });
    blocks
}

fn heading(line: &str) -> Option<&str> {
    let title = line.trim_start_matches('#');
    (title.len() < line.len()).then(|| title.strip_prefix(' '))?
}

fn point(line: &str) -> Option<(String, &str)> {
    for mark in ["- ", "* ", "• "] {
        if let Some(rest) = line.strip_prefix(mark) {
            return Some(("•".to_owned(), rest));
        }
    }
    let (number, rest) = line.split_once(". ")?;
    let is_number = !number.is_empty() && number.len() < 3;
    (is_number && number.bytes().all(|digit| digit.is_ascii_digit()))
        .then(|| (format!("{number}."), rest))
}

fn pieces(text: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        let found = match letter {
            '*' => between(rest, "**", "**").map(|(one, end)| (vec![Piece::Strong(one)], end)),
            '`' => between(rest, "`", "`").map(|(one, end)| (vec![Piece::Code(one)], end)),
            '[' => between(rest, "[", "]").and_then(|(one, end)| Some((sources(&one)?, end))),
            _ => None,
        };
        if let Some((found, end)) = found {
            if !plain.is_empty() {
                pieces.push(Piece::Plain(std::mem::take(&mut plain)));
            }
            pieces.extend(found);
            rest = &rest[end..];
        } else {
            plain.push(letter);
            rest = &rest[letter.len_utf8()..];
        }
    }
    if !plain.is_empty() {
        pieces.push(Piece::Plain(plain));
    }
    pieces
}

/// What is inside, and where it ends.
fn between(text: &str, start: &str, end: &str) -> Option<(String, usize)> {
    let inside = text.strip_prefix(start)?;
    let length = inside.find(end).filter(|length| *length > 0)?;
    Some((
        inside[..length].to_owned(),
        start.len() + length + end.len(),
    ))
}

/// Such as `2` or `1, 4`.
fn sources(text: &str) -> Option<Vec<Piece>> {
    let numbers = text.split(',').map(|number| {
        let number: usize = number.trim().parse().ok()?;
        (1..100).contains(&number).then_some(Piece::Source(number))
    });
    numbers.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_understood() {
        let text = "## Title\nOne **two** [1][2, 3, 9]\nsame `x`.\n\n- a [x]\n  2. b\n\n[1] [2]\n\n```sh\nls\n";
        let plain = |text: &str| Piece::Plain(text.into());
        let expected = vec![
            Block::Heading(vec![plain("Title")]),
            Block::Text(vec![
                plain("One "),
                Piece::Strong("two".into()),
                plain(" "),
                Piece::Source(1),
                Piece::Source(2),
                Piece::Source(3),
                plain(" "),
                plain("same "),
                Piece::Code("x".into()),
                plain("."),
            ]),
            Block::Point("•".into(), 0, vec![plain("a [x]")]),
            Block::Point("2.".into(), 1, vec![plain("b")]),
            Block::Code("ls".into()),
        ];
        assert_eq!(read(text, 3), expected);
        for half in ["**", "**a", "[", "[1", "`", "```", "#", "é**é"] {
            let _ = read(half, 1);
        }
    }
}
