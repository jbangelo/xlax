//! The word list: each word and its minimum number of steps to POOP.

use std::collections::HashMap;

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
                word.len() == 4 && word.bytes().all(|b| b.is_ascii_uppercase()),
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

    /// The word list compiled into the program.
    #[must_use]
    pub fn embedded() -> Dictionary {
        Dictionary::from_csv(WORDS_CSV)
    }

    /// The stored word and its steps. The input is trimmed and made capital.
    ///
    /// Input that is not ASCII is never found. (Unicode uppercase changes some
    /// non-ASCII letters into ASCII ones, for example the dotless i into I.)
    #[must_use]
    pub fn get(&self, word: &str) -> Option<(&'static str, u8)> {
        let word = word.trim();
        if !word.is_ascii() {
            return None;
        }
        let key = word.to_ascii_uppercase();
        self.steps
            .get_key_value(key.as_str())
            .map(|(&w, &s)| (w, s))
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
