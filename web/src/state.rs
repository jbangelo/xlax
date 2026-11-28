//! Page state: the rows of words, editing rules, and the hint to show.
//!
//! This module has no browser code, so normal `cargo test` tests it. Row
//! indexes come from the page and are not trusted: an index out of range does
//! nothing.

use xlax::dictionary::Dictionary;
use xlax::hint::{Outcome, hint};

/// The version text at the start of the page footer, for example
/// "v0.1.0 · ".
#[must_use]
pub fn version_label() -> String {
    format!("v{} · ", xlax::VERSION)
}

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

/// What the hint area shows after a press on the hint button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintView {
    /// `word` is the current (last) word; `marked` is the 0-based tile to
    /// change.
    Hint {
        word: String,
        marked: usize,
        message: String,
    },
    /// The last word is POOP.
    Done { message: String },
    /// No hint. `bad_row` is an index into [`State::rows`], or `None` when
    /// there are no words.
    Error {
        message: String,
        bad_row: Option<usize>,
    },
}

/// The non-empty rows, with their indexes into `rows`.
fn filled(rows: &[String]) -> impl Iterator<Item = (usize, &str)> {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| !row.is_empty())
        .map(|(index, row)| (index, row.as_str()))
}

/// The rows of words on the page.
///
/// There is always at least one row, and the last row is always empty: it is
/// where the player types the next word.
///
/// Methods that can move the focus return the row to focus, or `None` for no
/// change.
///
/// The hint is removed when the list of non-empty rows changes, so it never
/// belongs to different words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    rows: Vec<String>,
    hint: Option<HintView>,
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
            hint: None,
        }
    }

    /// The state from text made by [`State::to_storage`]. Each line is
    /// cleaned with [`clean_row`] and empty lines are dropped, so text that
    /// was changed by hand cannot break the page.
    #[must_use]
    pub fn from_storage(text: &str) -> State {
        let mut rows: Vec<String> = text
            .lines()
            .map(clean_row)
            .filter(|row| !row.is_empty())
            .collect();
        rows.push(String::new());
        State { rows, hint: None }
    }

    /// The non-empty rows, one per line, for local storage.
    #[must_use]
    pub fn to_storage(&self) -> String {
        filled(&self.rows)
            .map(|(_, row)| row)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The hint to show, if any.
    #[must_use]
    pub fn hint(&self) -> Option<&HintView> {
        self.hint.as_ref()
    }

    /// The hint button: makes the hint for the non-empty rows.
    pub fn ask(&mut self, dict: &Dictionary) {
        let rows: Vec<(usize, &str)> = filled(&self.rows).collect();
        let words: Vec<&str> = rows.iter().map(|&(_, word)| word).collect();
        let view = match hint(dict, &words) {
            Ok(outcome @ Outcome::Hint { position, .. }) => HintView::Hint {
                word: words.last().copied().unwrap_or_default().to_owned(),
                marked: position.saturating_sub(1),
                message: outcome.to_string(),
            },
            Ok(outcome @ Outcome::Done) => HintView::Done {
                message: outcome.to_string(),
            },
            Err(error) => HintView::Error {
                message: error.to_string(),
                bad_row: error
                    .index()
                    .and_then(|index| rows.get(index))
                    .map(|&(row, _)| row),
            },
        };
        self.hint = Some(view);
    }

    /// Removes the hint if the non-empty rows are different from `before`.
    fn forget_hint_if_changed(&mut self, before: &[String]) {
        if !filled(before)
            .map(|(_, w)| w)
            .eq(filled(&self.rows).map(|(_, w)| w))
        {
            self.hint = None;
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
        let before = self.rows.clone();
        let slot = self.rows.get_mut(row)?;
        *slot = clean_row(text);
        let full = slot.len() == MAX_LETTERS;
        self.keep_empty_last_row();
        self.forget_hint_if_changed(&before);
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
            let before = self.rows.clone();
            self.rows.remove(row);
            self.forget_hint_if_changed(&before);
            // The words did not change, so the hint stays; a red row below
            // the removed row moved up by one.
            if let Some(HintView::Error {
                bad_row: Some(bad), ..
            }) = &mut self.hint
                && *bad > row
            {
                *bad -= 1;
            }
        }
    }

    /// Removes the row, unless it is the last row.
    pub fn remove(&mut self, row: usize) {
        if row < self.last() {
            let before = self.rows.clone();
            self.rows.remove(row);
            self.forget_hint_if_changed(&before);
        }
    }

    /// A paste into the row. If the text has fewer than 2 words, nothing
    /// changes and the result is `None`, so the browser does a normal paste.
    /// Else the first word replaces the row, the other words become new rows
    /// after it, and the focus goes to the last row.
    pub fn paste(&mut self, row: usize, text: &str) -> Option<usize> {
        let before = self.rows.clone();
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
        self.forget_hint_if_changed(&before);
        Some(self.last())
    }

    /// Removes all words.
    pub fn clear(&mut self) {
        self.rows = vec![String::new()];
        self.hint = None;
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

    fn dict() -> &'static Dictionary {
        Dictionary::embedded()
    }

    #[test]
    fn ask_gives_hint_with_marked_tile() {
        let mut s = State::new();
        s.paste(0, "inch itch");
        s.ask(dict());
        assert_eq!(
            s.hint(),
            Some(&HintView::Hint {
                word: "ITCH".into(),
                marked: 0,
                message: "Change letter 1 to E.".into()
            })
        );
    }

    #[test]
    fn ask_at_poop_is_done() {
        let mut s = State::new();
        s.paste(0, "boop poop");
        s.ask(dict());
        assert_eq!(
            s.hint(),
            Some(&HintView::Done {
                message: "You are at POOP. You are done!".into()
            })
        );
    }

    #[test]
    fn ask_with_no_words_is_error_without_row() {
        let mut s = State::new();
        s.ask(dict());
        assert!(matches!(
            s.hint(),
            Some(HintView::Error { bad_row: None, .. })
        ));
    }

    #[test]
    fn error_row_skips_empty_middle_rows() {
        let mut s = State::new();
        s.paste(0, "inch etch xqzw");
        s.edit(1, ""); // rows: INCH, "", XQZW, ""
        s.ask(dict());
        assert_eq!(
            s.hint(),
            Some(&HintView::Error {
                message: "\"XQZW\" is not in the word list.".into(),
                bad_row: Some(2)
            })
        );
    }

    #[test]
    fn partial_row_is_unknown_word() {
        let mut s = State::new();
        s.edit(0, "in");
        s.ask(dict());
        assert!(matches!(
            s.hint(),
            Some(HintView::Error {
                bad_row: Some(0),
                ..
            })
        ));
    }

    #[test]
    fn bad_pair_marks_second_row() {
        let mut s = State::new();
        s.paste(0, "rump foul");
        s.ask(dict());
        assert!(matches!(
            s.hint(),
            Some(HintView::Error {
                bad_row: Some(1),
                ..
            })
        ));
    }

    #[test]
    fn word_change_removes_hint() {
        let mut s = State::new();
        s.paste(0, "inch itch");
        s.ask(dict());
        s.edit(1, "itc");
        assert_eq!(s.hint(), None);
    }

    #[test]
    fn filtered_keystroke_and_empty_row_blur_keep_hint() {
        let mut s = State::new();
        s.paste(0, "inch itch");
        s.ask(dict());
        s.edit(1, "itch7"); // same word after filtering
        s.blur(2); // last row, nothing removed
        assert!(s.hint().is_some());
    }

    #[test]
    fn clear_and_remove_remove_hint() {
        let mut s = State::new();
        s.paste(0, "inch itch");
        s.ask(dict());
        s.remove(0);
        assert_eq!(s.hint(), None);
        s.ask(dict());
        s.clear();
        assert_eq!(s.hint(), None);
    }

    #[test]
    fn storage_round_trip_keeps_partial_rows() {
        let mut s = State::new();
        s.paste(0, "inch itch");
        s.edit(2, "et");
        assert_eq!(s.to_storage(), "INCH\nITCH\nET");
        assert_eq!(
            State::from_storage(&s.to_storage()).rows(),
            ["INCH", "ITCH", "ET", ""]
        );
    }

    #[test]
    fn from_storage_cleans_bad_text() {
        let s = State::from_storage("in ch\n\n12ab\nabcdefg\n\u{e9}");
        assert_eq!(s.rows(), ["INCH", "AB", "ABCD", ""]);
        assert_eq!(s.hint(), None);
    }

    #[test]
    fn from_storage_empty_text() {
        assert_eq!(State::from_storage("").rows(), [""]);
    }

    #[test]
    fn blur_above_error_row_moves_red_row_with_it() {
        let mut s = State::new();
        s.paste(0, "inch etch xqzw");
        s.edit(1, ""); // rows: INCH, "", XQZW, ""
        s.ask(dict());
        s.blur(1); // rows: INCH, XQZW, ""
        assert_eq!(
            s.hint(),
            Some(&HintView::Error {
                message: "\"XQZW\" is not in the word list.".into(),
                bad_row: Some(1)
            })
        );
    }

    #[test]
    fn version_label_uses_the_shared_workspace_version() {
        // The page and the library have one version (`[workspace.package]`).
        assert_eq!(xlax::VERSION, env!("CARGO_PKG_VERSION"));
        assert_eq!(version_label(), format!("v{} · ", xlax::VERSION));
    }
}
