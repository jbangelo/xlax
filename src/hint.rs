//! The next-letter hint: which letter to change, and to what.

use std::fmt;

use crate::dictionary::Dictionary;

/// The result of a hint request.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The last word is POOP.
    Done,
    /// Change the letter at `position` (1 to 4) to `letter`.
    Hint { position: usize, letter: char },
}

/// Why no hint can be given.
#[derive(Debug, PartialEq, Eq)]
pub enum HintError {
    /// No words were given.
    NoInput,
    /// This word (ASCII letters made capital) is not in the word list.
    UnknownWord(String),
    /// These two adjacent words (in capital letters) are not one letter apart.
    NotOneLetterApart(String, String),
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Outcome::Done => write!(f, "You are at POOP. You are done!"),
            Outcome::Hint { position, letter } => {
                write!(f, "Change letter {position} to {letter}.")
            }
        }
    }
}

impl fmt::Display for HintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HintError::NoInput => write!(
                f,
                "Give the words you have played, from the start word to your current word."
            ),
            HintError::UnknownWord(w) => write!(f, "\"{w}\" is not in the word list."),
            HintError::NotOneLetterApart(a, b) => {
                write!(f, "\"{a}\" and \"{b}\" are not one letter apart.")
            }
        }
    }
}

impl std::error::Error for HintError {}

/// The positions (0-based) where `a` and `b` are different, or `None` if
/// they do not have the same number of letters.
fn different_positions(a: &str, b: &str) -> Option<Vec<usize>> {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len() != b.len() {
        return None;
    }
    Some((0..a.len()).filter(|&i| a[i] != b[i]).collect())
}

/// The alphabetically first word that is one letter different from `word`
/// and one step nearer to POOP. `None` for POOP or an unknown word.
#[must_use]
pub fn best_move(dict: &Dictionary, word: &str) -> Option<&'static str> {
    let (word, steps) = dict.get(word)?;
    let target = steps.checked_sub(1)?;
    let letters: Vec<char> = word.chars().collect();
    let mut best: Option<&'static str> = None;
    for position in 0..letters.len() {
        for letter in 'A'..='Z' {
            if letter == letters[position] {
                continue;
            }
            let mut candidate = letters.clone();
            candidate[position] = letter;
            let candidate: String = candidate.into_iter().collect();
            if let Some((found, s)) = dict.get(&candidate)
                && s == target
                && best.is_none_or(|b| found < b)
            {
                best = Some(found);
            }
        }
    }
    best
}

/// A hint for the next move after the words the player has played.
///
/// The words are trimmed and made capital. Only the last word decides the
/// hint; the earlier words are checked to be valid one-letter steps.
///
/// # Errors
///
/// - [`HintError::NoInput`] if `words` is empty.
/// - [`HintError::UnknownWord`] for the first word that is not in `dict`.
/// - [`HintError::NotOneLetterApart`] for the first pair of adjacent words
///   that are not different in exactly one letter.
///
/// # Panics
///
/// Panics if the last word is not POOP and has no best move. This cannot
/// occur with [`Dictionary::embedded`]; a test checks that every word in it
/// has a best move.
pub fn hint(dict: &Dictionary, words: &[&str]) -> Result<Outcome, HintError> {
    let mut known: Vec<&'static str> = Vec::with_capacity(words.len());
    for word in words {
        match dict.get(word) {
            Some((w, _)) => known.push(w),
            None => return Err(HintError::UnknownWord(word.trim().to_ascii_uppercase())),
        }
    }
    let Some(&last) = known.last() else {
        return Err(HintError::NoInput);
    };
    for pair in known.windows(2) {
        if different_positions(pair[0], pair[1]).is_none_or(|d| d.len() != 1) {
            return Err(HintError::NotOneLetterApart(pair[0].into(), pair[1].into()));
        }
    }
    if last == "POOP" {
        return Ok(Outcome::Done);
    }
    let next = best_move(dict, last)
        .expect("every word other than POOP has a best move (checked by tests)");
    let position = different_positions(last, next)
        .and_then(|d| d.first().copied())
        .expect("a best move is one letter different");
    let letter = next
        .chars()
        .nth(position)
        .expect("position is inside the word");
    Ok(Outcome::Hint {
        position: position + 1,
        letter,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::Dictionary;

    #[test]
    fn best_move_single_option() {
        let d = Dictionary::embedded();
        assert_eq!(best_move(&d, "INCH"), Some("ITCH"));
    }

    #[test]
    fn best_move_tie_is_alphabetical() {
        let d = Dictionary::embedded();
        // RUMP (3) -> PUMP or ROMP (both 2); PUMP is first.
        assert_eq!(best_move(&d, "RUMP"), Some("PUMP"));
    }

    #[test]
    fn best_move_none_for_poop_and_unknown() {
        let d = Dictionary::embedded();
        assert_eq!(best_move(&d, "POOP"), None);
        assert_eq!(best_move(&d, "XQZW"), None);
    }

    #[test]
    fn every_word_has_a_best_move() {
        let d = Dictionary::embedded();
        for (w, s) in d.words() {
            if s > 0 {
                assert!(best_move(&d, w).is_some(), "{w} has no best move");
            }
        }
    }

    #[test]
    fn hint_single_word() {
        let d = Dictionary::embedded();
        assert_eq!(
            hint(&d, &["INCH"]),
            Ok(Outcome::Hint {
                position: 2,
                letter: 'T'
            })
        );
    }

    #[test]
    fn hint_uses_last_word() {
        let d = Dictionary::embedded();
        // FOUR -> POUR; POUR (2) -> POOR.
        assert_eq!(
            hint(&d, &["FOUR", "POUR"]),
            Ok(Outcome::Hint {
                position: 3,
                letter: 'O'
            })
        );
    }

    #[test]
    fn hint_after_non_best_move() {
        let d = Dictionary::embedded();
        // RUMP -> ROMP is valid but not best; hint comes from ROMP -> POMP.
        assert_eq!(
            hint(&d, &["RUMP", "ROMP"]),
            Ok(Outcome::Hint {
                position: 1,
                letter: 'P'
            })
        );
    }

    #[test]
    fn hint_ignores_case_and_spaces() {
        let d = Dictionary::embedded();
        assert_eq!(hint(&d, &[" inch", "Itch "]), hint(&d, &["INCH", "ITCH"]));
    }

    #[test]
    fn hint_done_at_poop() {
        let d = Dictionary::embedded();
        assert_eq!(hint(&d, &["BOOP", "POOP"]), Ok(Outcome::Done));
    }

    #[test]
    fn hint_no_input() {
        let d = Dictionary::embedded();
        assert_eq!(hint(&d, &[]), Err(HintError::NoInput));
    }

    #[test]
    fn hint_unknown_word() {
        let d = Dictionary::embedded();
        assert_eq!(
            hint(&d, &["FOUR", "xqzw"]),
            Err(HintError::UnknownWord("XQZW".into()))
        );
        assert_eq!(
            hint(&d, &["CARTS"]),
            Err(HintError::UnknownWord("CARTS".into()))
        );
        assert_eq!(
            hint(&d, &["CAFÉ"]),
            Err(HintError::UnknownWord("CAFÉ".into()))
        );
    }

    #[test]
    fn hint_rejects_non_ascii_lookalike() {
        let d = Dictionary::embedded();
        assert_eq!(
            hint(&d, &["\u{131}nch"]),
            Err(HintError::UnknownWord("\u{131}NCH".into()))
        );
    }

    #[test]
    fn hint_not_one_letter_apart() {
        let d = Dictionary::embedded();
        assert_eq!(
            hint(&d, &["RUMP", "FOUL"]),
            Err(HintError::NotOneLetterApart("RUMP".into(), "FOUL".into()))
        );
        assert_eq!(
            hint(&d, &["RUMP", "RUMP"]),
            Err(HintError::NotOneLetterApart("RUMP".into(), "RUMP".into()))
        );
    }

    #[test]
    fn messages() {
        assert_eq!(Outcome::Done.to_string(), "You are at POOP. You are done!");
        assert_eq!(
            Outcome::Hint {
                position: 2,
                letter: 'T'
            }
            .to_string(),
            "Change letter 2 to T."
        );
        assert_eq!(
            HintError::UnknownWord("XQZW".into()).to_string(),
            "\"XQZW\" is not in the word list."
        );
        assert_eq!(
            HintError::NotOneLetterApart("RUMP".into(), "FOUL".into()).to_string(),
            "\"RUMP\" and \"FOUL\" are not one letter apart."
        );
    }
}
