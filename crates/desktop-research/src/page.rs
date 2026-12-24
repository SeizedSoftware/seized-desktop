//! Takes the text out of a web page.

use std::{
    io::Write,
    process::{Command, Stdio},
    thread,
};

use crate::curl::Page;

/// What is inside these is not part of the story.
const LEFT_OUT: [&str; 17] = [
    "script", "style", "nav", "header", "footer", "aside", "form", "svg", "noscript", "template",
    "button", "select", "iframe", "head", "dialog", "figure", "menu",
];

/// These start a new line.
const BLOCKS: [&str; 22] = [
    "p",
    "div",
    "br",
    "li",
    "ul",
    "ol",
    "tr",
    "table",
    "section",
    "article",
    "main",
    "pre",
    "blockquote",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "dt",
    "dd",
    "hr",
];

pub fn text(page: Page) -> String {
    if page.kind.starts_with("application/pdf") {
        return pdf(page.body).unwrap_or_default();
    }
    let body = String::from_utf8_lossy(&page.body);
    if page.kind.starts_with("text/plain") || page.kind.contains("markdown") {
        return body.into_owned();
    }
    if page.kind.contains("html") || page.kind.is_empty() {
        html(&body)
    } else {
        String::new()
    }
}

fn html(page: &str) -> String {
    // The same length, so the places are the same too.
    let lower = page.to_ascii_lowercase();
    for tag in ["article", "main"] {
        let start = lower.find(&format!("<{tag}"));
        let end = lower.rfind(&format!("</{tag}"));
        if let (Some(start), Some(end)) = (start, end)
            && start < end
        {
            let story = extract(&page[start..end], &lower[start..end]);
            // Some pages have an empty one, or one for each comment.
            if story.len() > 600 {
                return story;
            }
        }
    }
    extract(page, &lower)
}

fn extract(page: &str, lower: &str) -> String {
    let mut story = Story::default();
    let mut at = 0;
    while let Some(open) = lower[at..].find('<').map(|open| at + open) {
        story.add(&page[at..open]);
        if lower[open..].starts_with("<!--") {
            at = after(lower, open, "-->");
            continue;
        }
        let end = after(lower, open, ">");
        let tag = &lower[open + 1..end];
        let is_end = tag.starts_with('/');
        let name = tag.trim_start_matches('/');
        let name = name
            .split(|letter: char| !letter.is_ascii_alphanumeric())
            .next()
            .unwrap_or_default();
        at = end;
        if name.is_empty() {
            // Not a tag, such as `a < b`.
            story.add("<");
            at = open + 1;
        } else if !is_end && LEFT_OUT.contains(&name) && !tag.ends_with("/>") {
            let close = format!("</{name}");
            if let Some(close) = lower[end..].find(&close) {
                at = after(lower, end + close, ">");
            }
            story.new_line();
        } else if BLOCKS.contains(&name) {
            story.new_line();
            match name {
                "pre" => story.is_code = !is_end,
                "li" if !is_end => story.text.push_str("- "),
                _ => {}
            }
        } else if name == "td" || name == "th" {
            story.add(" ");
        }
    }
    story.add(&page[at..]);
    story.text
}

/// Just after the next `what`, or the end.
fn after(text: &str, from: usize, what: &str) -> usize {
    let next = text[from..].find(what);
    next.map_or(text.len(), |next| from + next + what.len())
}

#[derive(Default)]
struct Story {
    text: String,
    /// Here spaces and new lines have a meaning.
    is_code: bool,
}

impl Story {
    fn add(&mut self, piece: &str) {
        for letter in decode(piece).chars() {
            let is_space = letter.is_whitespace();
            if self.is_code || !is_space {
                self.text.push(letter);
            } else if !self.text.ends_with([' ', '\n']) && !self.text.is_empty() {
                self.text.push(' ');
            }
        }
    }

    fn new_line(&mut self) {
        // Of a point in a list with nothing in it.
        if self.text.ends_with("\n- ") {
            self.text.truncate(self.text.len() - 2);
        }
        let end = self.text.trim_end_matches(' ').len();
        self.text.truncate(end);
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
    }
}

/// Replaces codes such as `&amp;`.
fn decode(text: &str) -> String {
    /// A longer one is no code but an `&`.
    const LONGEST: usize = 10;
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        decoded.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(LONGEST).position(|byte| byte == b';');
        let letter = end.and_then(|end| letter(&rest[1..end]).map(|letter| (letter, end)));
        match letter {
            Some((letter, end)) => {
                decoded.push(letter);
                rest = &rest[end + 1..];
            }
            None => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }
    decoded + rest
}

fn letter(code: &str) -> Option<char> {
    Some(match code {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ndash" | "mdash" => '-',
        "lsquo" | "rsquo" => '\'',
        "ldquo" | "rdquo" => '"',
        "hellip" => '…',
        "euro" => '€',
        _ => {
            let number = code.strip_prefix('#')?;
            let number = match number.strip_prefix(['x', 'X']) {
                Some(number) => u32::from_str_radix(number, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(number).filter(|letter| !letter.is_control() || *letter == '\n')?
        }
    })
}

/// With the program that also makes pictures of them. Without it there is none.
fn pdf(body: Vec<u8>) -> Option<String> {
    let mut child = Command::new("pdftotext")
        .args(["-l", "30", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut input = child.stdin.take()?;
    // Beside, as it may write before it has read everything.
    thread::spawn(move || input.write_all(&body));
    let output = child.wait_with_output().ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_story_is_left() {
        let page = "<html><HEAD><title>No</title></HEAD><body><nav><a>Menu</a></nav>\
            <h1>Big &amp; small</h1><p>One\n  <b>two</b>&nbsp;three &#x41;&#66; R&D</p>\
            <script>if (a < b) { '</p>' }</script><!-- <p>hidden</p> -->\
            <ul><li>a</li><li></li><li>1 < 2</li></ul><pre>x\n  y</pre><footer>No</footer>";
        let expected = "Big & small\nOne two three AB R&D\n- a\n- 1 < 2\nx\n  y\n";
        assert_eq!(html(page), expected);
    }

    #[test]
    fn broken_pages_are_no_problem() {
        for page in [
            "<",
            "<p",
            "<!--",
            "<script>",
            "a &",
            "&#xffffffff;",
            "</",
            "<é>é&é;",
        ] {
            let _ = html(page);
        }
        let story = "word ".repeat(200);
        let page = format!("<p>Around</p><article>{story}</article>");
        assert!(!html(&page).contains("Around"));
    }
}
