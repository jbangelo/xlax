//! Page state: the rows of words, editing rules, and the hint to show.
//!
//! This module has no browser code, so normal `cargo test` tests it. Row
//! indexes come from the page and are not trusted: an index out of range does
//! nothing.

/// The number of letters in a word.
pub const MAX_LETTERS: usize = 4;

/// The text with only ASCII letters kept, made capital, at most
/// [`MAX_LETTERS`] of them.
pub fn clean_row(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
        .take(MAX_LETTERS)
        .collect()
}

/// Pasted text split into words at whitespace and commas. Each word is
/// cleaned with [`clean_row`]; empty words are dropped.
pub fn split_paste(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == ',')
        .map(clean_row)
        .filter(|word| !word.is_empty())
        .collect()
}

/// The rows of words on the page.
///
/// There is always at least one row, and the last row is always empty: it is
/// where the player types the next word.
///
/// Methods that can move the focus return the row to focus, or `None` for no
/// change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    rows: Vec<String>,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// One empty row.
    #[must_use]
    pub fn new() -> State {
        State {
            rows: vec![String::new()],
        }
    }

    /// All rows, with the empty last row.
    #[must_use]
    pub fn rows(&self) -> &[String] {
        &self.rows
    }

    /// The index of the last (empty) row.
    fn last(&self) -> usize {
        self.rows.len().saturating_sub(1)
    }

    /// Adds an empty row at the end if the last row is not empty.
    fn keep_empty_last_row(&mut self) {
        if self.rows.last().is_none_or(|row| !row.is_empty()) {
            self.rows.push(String::new());
        }
    }

    /// Sets the row to the cleaned text. When the row becomes full, the focus
    /// goes to the last row.
    pub fn edit(&mut self, row: usize, text: &str) -> Option<usize> {
        let slot = self.rows.get_mut(row)?;
        *slot = clean_row(text);
        let full = slot.len() == MAX_LETTERS;
        self.keep_empty_last_row();
        full.then(|| self.last())
    }

    /// Enter in a row: if the row has letters, the focus goes to the last row.
    #[must_use]
    pub fn enter(&self, row: usize) -> Option<usize> {
        let text = self.rows.get(row)?;
        (!text.is_empty()).then(|| self.last())
    }

    /// Backspace in an empty row: the focus goes to the row above.
    #[must_use]
    pub fn backspace_on_empty(&self, row: usize) -> Option<usize> {
        let text = self.rows.get(row)?;
        (text.is_empty() && row > 0).then(|| row - 1)
    }

    /// The row lost focus: an empty row that is not the last row is removed.
    pub fn blur(&mut self, row: usize) {
        if row < self.last() && self.rows.get(row).is_some_and(String::is_empty) {
            self.rows.remove(row);
        }
    }

    /// Removes the row, unless it is the last row.
    pub fn remove(&mut self, row: usize) {
        if row < self.last() {
            self.rows.remove(row);
        }
    }

    /// A paste into the row. If the text has fewer than 2 words, nothing
    /// changes and the result is `None`, so the browser does a normal paste.
    /// Else the first word replaces the row, the other words become new rows
    /// after it, and the focus goes to the last row.
    pub fn paste(&mut self, row: usize, text: &str) -> Option<usize> {
        let mut words = split_paste(text).into_iter();
        let slot = self.rows.get_mut(row)?;
        let (Some(first), Some(second)) = (words.next(), words.next()) else {
            return None;
        };
        *slot = first;
        let after = row + 1;
        self.rows
            .splice(after..after, std::iter::once(second).chain(words));
        self.keep_empty_last_row();
        Some(self.last())
    }

    /// Removes all words.
    pub fn clear(&mut self) {
        self.rows = vec![String::new()];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_row_keeps_four_capital_letters() {
        assert_eq!(clean_row("in1ch!"), "INCH");
        assert_eq!(clean_row("abcdefg"), "ABCD");
        assert_eq!(clean_row("é ü"), "");
    }

    #[test]
    fn split_paste_handles_messy_text() {
        assert_eq!(split_paste("inch, itch\n etch!"), ["INCH", "ITCH", "ETCH"]);
        assert_eq!(split_paste("  ,\n "), Vec::<String>::new());
    }

    #[test]
    fn new_has_one_empty_row() {
        assert_eq!(State::new().rows(), [""]);
    }

    #[test]
    fn edit_adds_empty_row_and_moves_focus_when_full() {
        let mut s = State::new();
        assert_eq!(s.edit(0, "in"), None);
        assert_eq!(s.rows(), ["IN", ""]);
        assert_eq!(s.edit(0, "inch"), Some(1));
        assert_eq!(s.rows(), ["INCH", ""]);
    }

    #[test]
    fn edit_out_of_range_does_nothing() {
        let mut s = State::new();
        assert_eq!(s.edit(9, "inch"), None);
        assert_eq!(s.rows(), [""]);
    }

    #[test]
    fn enter_moves_to_last_row_only_when_row_has_letters() {
        let mut s = State::new();
        s.edit(0, "in");
        assert_eq!(s.enter(0), Some(1));
        assert_eq!(s.enter(1), None);
    }

    #[test]
    fn backspace_on_empty_goes_up() {
        let mut s = State::new();
        s.edit(0, "inch");
        assert_eq!(s.backspace_on_empty(1), Some(0));
        assert_eq!(s.backspace_on_empty(0), None);
    }

    #[test]
    fn blur_removes_empty_middle_row_only() {
        let mut s = State::new();
        s.paste(0, "inch itch");
        s.edit(0, "");
        s.blur(0);
        assert_eq!(s.rows(), ["ITCH", ""]);
        s.blur(1); // last row stays
        assert_eq!(s.rows(), ["ITCH", ""]);
    }

    #[test]
    fn remove_keeps_last_empty_row() {
        let mut s = State::new();
        s.paste(0, "inch itch");
        s.remove(0);
        assert_eq!(s.rows(), ["ITCH", ""]);
        s.remove(1);
        assert_eq!(s.rows(), ["ITCH", ""]);
    }

    #[test]
    fn paste_inserts_rows_and_moves_rows_below_down() {
        let mut s = State::new();
        s.paste(0, "inch etch");
        assert_eq!(s.paste(0, "itch, ouch"), Some(3));
        assert_eq!(s.rows(), ["ITCH", "OUCH", "ETCH", ""]);
    }

    #[test]
    fn paste_of_one_word_is_left_to_the_browser() {
        let mut s = State::new();
        assert_eq!(s.paste(0, "inch"), None);
        assert_eq!(s.rows(), [""]);
    }

    #[test]
    fn clear_leaves_one_empty_row() {
        let mut s = State::new();
        s.paste(0, "inch itch");
        s.clear();
        assert_eq!(s.rows(), [""]);
    }
}
