/// Which row of a list is selected, and which rows are visible.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Choice {
    pub selected: usize,
    first: usize,
}

impl Choice {
    /// Selects a row out of `count`, or the last one, and scrolls until it is
    /// among the `visible` ones.
    pub fn select(&mut self, row: usize, count: usize, visible: usize) {
        self.selected = row.min(count.saturating_sub(1));
        self.first = self
            .first
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(visible));
    }

    /// Selects a row that is visible already. Counted from the first one.
    pub fn point(&mut self, row: usize, count: usize) {
        if self.first + row < count {
            self.selected = self.first + row;
        }
    }

    /// The row at the top.
    pub fn first(&self) -> usize {
        self.first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selected_row_is_always_visible() {
        let mut choice = Choice::default();
        for (row, selected, first) in [(5, 5, 2), (3, 3, 2), (0, 0, 0), (99, 9, 6)] {
            choice.select(row, 10, 4);
            assert_eq!((choice.selected, choice.first()), (selected, first));
        }
        choice.point(1, 10);
        assert_eq!((choice.selected, choice.first()), (7, 6));
        choice.point(9, 10);
        assert_eq!(choice.selected, 7);
        choice.select(3, 0, 4);
        assert_eq!(choice, Choice::default());
    }
}
