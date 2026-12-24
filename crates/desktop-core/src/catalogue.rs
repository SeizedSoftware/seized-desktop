//! The screenshots the user saved, in order and with labels.

use crate::Frame;

/// A saved screenshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Item {
    /// The name of the file.
    pub id: String,
    /// When it was taken, such as `Today 14:30`.
    pub when: String,
    /// The month it was taken in, such as `December 2026`.
    pub month: String,
    /// In alphabetical order.
    pub labels: Vec<String>,
    pub starred: bool,
    /// The text in the picture, once that is read.
    pub text: Option<String>,
}

impl Item {
    /// Whether every word of `query` is somewhere in what is known about it.
    /// `query` is in lower case.
    pub fn matches(&self, query: &str) -> bool {
        let labels = self.labels.join(" ");
        let text = self.text.as_deref().unwrap_or_default();
        let all = [&self.id, &self.when, &self.month, &labels, text]
            .map(|part| part.to_lowercase())
            .join("\n");
        query.split_whitespace().all(|word| all.contains(word))
    }
}

/// Splits what the user typed at the commas, without doubles.
pub fn labels(typed: &str) -> Vec<String> {
    let mut labels: Vec<_> = typed
        .split(',')
        .map(|label| label.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|label| !label.is_empty())
        .collect();
    labels.sort_by_key(|label| label.to_lowercase());
    labels.dedup_by_key(|label| label.to_lowercase());
    labels
}

/// The screenshots, as the window that shows them sees them. It asks from
/// several threads, because pictures take a while. Errors are for the user.
pub trait Catalogue: Send + Sync {
    /// Newest first.
    fn items(&self) -> Vec<Item>;
    /// The picture, at most this many pixels wide and high. `None` when it
    /// cannot be read.
    fn picture(&self, id: &str, side: u32) -> Option<Frame>;
    /// Reads the text in the picture and remembers it.
    fn read(&self, id: &str) -> Result<String, String>;
    /// Remembers the labels and stars of these.
    fn save(&self, items: &[Item]) -> Result<(), String>;
    /// Moves the file to the trash.
    fn delete(&self, id: &str) -> Result<(), String>;
    /// Brings back a file that this window deleted.
    fn restore(&self, id: &str) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_cleaned_up() {
        assert_eq!(
            labels(" work,  big   idea, Work,, art "),
            ["art", "big idea", "work"]
        );
        assert!(labels(" , ").is_empty());
    }

    #[test]
    fn a_picture_is_found_by_its_text_label_and_date() {
        let item = Item {
            id: "Screenshot 2026.png".into(),
            month: "December 2026".into(),
            labels: vec!["Invoices".into()],
            text: Some("Total due\n1,250.00".into()),
            ..Item::default()
        };
        assert!(item.matches("total invoices december"));
        assert!(item.matches(""));
        assert!(!item.matches("total january"));
    }
}
