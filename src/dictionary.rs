//! The word list: each word and its minimum number of steps to POOP.

use std::collections::HashMap;
use std::sync::LazyLock;

/// The number of letters in each word.
pub(crate) const WORD_LEN: usize = 4;

/// A word as capital ASCII bytes. It is on the stack, so making one does not
/// allocate.
pub(crate) type Key = [u8; WORD_LEN];

/// The embedded word list, one `WORD,steps` entry per line.
const WORDS_CSV: &str = include_str!("../data/poople_words.csv");

/// Words and their minimum number of steps to POOP.
///
/// The keys are slices of the static CSV text, so they are not allocated or
/// copied.
#[derive(Debug, Clone)]
pub struct Dictionary {
    steps: HashMap<&'static str, u8>,
}

impl Dictionary {
    /// Parses `WORD,steps` lines. Empty lines are skipped.
    ///
    /// # Panics
    ///
    /// Panics with the line number if a line is not `WORD,steps`, or if WORD is
    /// not four capital ASCII letters. Lookups make the input capital, so a
    /// lowercase key could never match.
    #[must_use]
    pub fn from_csv(csv: &'static str) -> Dictionary {
        let mut steps = HashMap::new();
        for (index, line) in csv.lines().enumerate() {
            let line_number = index + 1;
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (word, count) = line
                .split_once(',')
                .unwrap_or_else(|| panic!("line {line_number}: expected WORD,steps, got {line:?}"));
            let word = word.trim();
            assert!(
                word.len() == WORD_LEN && word.bytes().all(|b| b.is_ascii_uppercase()),
                "line {line_number}: word {word:?} is not four capital ASCII letters"
            );
            let count = count
                .trim()
                .parse()
                .unwrap_or_else(|_| panic!("line {line_number}: steps {count:?} is not a number"));
            steps.insert(word, count);
        }
        Dictionary { steps }
    }

    /// The word list compiled into the program. It is parsed one time, at
    /// the first call.
    #[must_use]
    pub fn embedded() -> &'static Dictionary {
        static EMBEDDED: LazyLock<Dictionary> = LazyLock::new(|| Dictionary::from_csv(WORDS_CSV));
        &EMBEDDED
    }

    /// The stored word and its steps. The input is trimmed and made capital.
    ///
    /// Input that is not ASCII is never found. (Unicode uppercase changes some
    /// non-ASCII letters into ASCII ones, for example the dotless i into I.)
    #[must_use]
    pub fn get(&self, word: &str) -> Option<(&'static str, u8)> {
        self.get_key(Self::key(word)?)
    }

    /// The stored word and its steps for a key from [`Dictionary::key`].
    #[must_use]
    pub(crate) fn get_key(&self, key: Key) -> Option<(&'static str, u8)> {
        // A key that is not capital ASCII is not UTF-8 or is not stored.
        let key = std::str::from_utf8(&key).ok()?;
        self.steps.get_key_value(key).map(|(&w, &s)| (w, s))
    }

    /// The input trimmed and made capital, or `None` if it is not
    /// [`WORD_LEN`] ASCII characters.
    #[must_use]
    pub(crate) fn key(word: &str) -> Option<Key> {
        let bytes: Key = word.trim().as_bytes().try_into().ok()?;
        bytes
            .is_ascii()
            .then(|| bytes.map(|b| b.to_ascii_uppercase()))
    }

    /// The steps from `word` to POOP. The input is trimmed and made capital.
    #[must_use]
    pub fn steps(&self, word: &str) -> Option<u8> {
        self.get(word).map(|(_, s)| s)
    }

    /// The number of words.
    #[must_use]
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// True if there are no words.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// All words and their steps, in no specific sequence.
    pub fn words(&self) -> impl Iterator<Item = (&'static str, u8)> + '_ {
        self.steps.iter().map(|(&w, &s)| (w, s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_is_built_once() {
        assert!(std::ptr::eq(Dictionary::embedded(), Dictionary::embedded()));
    }

    #[test]
    fn embedded_has_all_words() {
        assert_eq!(Dictionary::embedded().len(), 2398);
    }

    #[test]
    fn steps_known_words() {
        let d = Dictionary::embedded();
        assert_eq!(d.steps("POOP"), Some(0));
        assert_eq!(d.steps("BOOP"), Some(1));
        assert_eq!(d.steps("INCH"), Some(11));
    }

    #[test]
    fn steps_ignores_case_and_spaces() {
        let d = Dictionary::embedded();
        assert_eq!(d.steps("poop"), Some(0));
        assert_eq!(d.steps(" Boop "), Some(1));
    }

    #[test]
    fn steps_unknown_word_is_none() {
        let d = Dictionary::embedded();
        assert_eq!(d.steps("XQZW"), None);
        assert_eq!(d.steps("CAFÉ"), None);
    }

    #[test]
    fn non_ascii_lookalikes_are_unknown() {
        let d = Dictionary::embedded();
        // Unicode uppercase changes these into ASCII words (INCH, SOUP, PUFF).
        assert_eq!(d.get("\u{131}nch"), None); // dotless i
        assert_eq!(d.get("\u{17f}oup"), None); // long s
        assert_eq!(d.get("pu\u{fb00}"), None); // "ff" ligature
    }

    #[test]
    fn key_trims_and_makes_capital() {
        assert_eq!(Dictionary::key(" boop "), Some(*b"BOOP"));
    }

    #[test]
    fn key_rejects_wrong_length() {
        assert_eq!(Dictionary::key("BOO"), None);
        assert_eq!(Dictionary::key("CARTS"), None);
    }

    #[test]
    fn key_rejects_four_bytes_that_are_not_ascii() {
        // "AÉB" is 4 bytes: A, two bytes for É, B.
        assert_eq!(Dictionary::key("A\u{c9}B"), None);
    }

    #[test]
    fn get_key_finds_only_stored_capital_keys() {
        let d = Dictionary::embedded();
        assert_eq!(d.get_key(*b"BOOP"), Some(("BOOP", 1)));
        assert_eq!(d.get_key(*b"boop"), None);
        assert_eq!(d.get_key([0xff; 4]), None);
    }

    #[test]
    fn get_returns_static_key() {
        let d = Dictionary::embedded();
        assert_eq!(d.get("boop"), Some(("BOOP", 1)));
        assert_eq!(d.get("XQZW"), None);
    }

    #[test]
    fn from_csv_skips_blank_and_crlf_lines() {
        let d = Dictionary::from_csv("POOP,0\r\nBOOP,1\r\n\r\n");
        assert_eq!(d.len(), 2);
        assert_eq!(d.steps("BOOP"), Some(1));
    }

    #[test]
    #[should_panic(expected = "line 2")]
    fn from_csv_rejects_lowercase_word() {
        let _ = Dictionary::from_csv("POOP,0\nboop,1\n");
    }

    #[test]
    #[should_panic(expected = "line 1")]
    fn from_csv_rejects_bad_line() {
        let _ = Dictionary::from_csv("POOP\n");
    }
}
