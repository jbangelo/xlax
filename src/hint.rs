//! The next-letter hint: which letter to change, and to what.

use std::fmt;

use crate::dictionary::{Dictionary, WORD_LEN};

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
    /// The word at `index` (ASCII letters made capital) is not in the word
    /// list.
    UnknownWord { index: usize, word: String },
    /// The words at `index - 1` and `index` (in capital letters) are not one
    /// letter apart.
    NotOneLetterApart {
        index: usize,
        first: String,
        second: String,
    },
    /// The word at `index` is not POOP and has no move nearer to POOP. This
    /// cannot occur with [`Dictionary::embedded`].
    NoBestMove { index: usize, word: String },
}

impl HintError {
    /// The 0-based index of the bad word in the words given to [`hint`]. For
    /// [`HintError::NotOneLetterApart`], the second word of the pair. `None`
    /// for [`HintError::NoInput`].
    #[must_use]
    pub fn index(&self) -> Option<usize> {
        match self {
            HintError::NoInput => None,
            HintError::UnknownWord { index, .. }
            | HintError::NotOneLetterApart { index, .. }
            | HintError::NoBestMove { index, .. } => Some(*index),
        }
    }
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
            HintError::UnknownWord { word, .. } => {
                write!(f, "\"{word}\" is not in the word list.")
            }
            HintError::NotOneLetterApart { first, second, .. } => {
                write!(f, "\"{first}\" and \"{second}\" are not one letter apart.")
            }
            HintError::NoBestMove { word, .. } => write!(f, "\"{word}\" has no route to POOP."),
        }
    }
}

impl std::error::Error for HintError {}

/// The position (0-based) of the only byte where `a` and `b` are different,
/// or `None` if they have different lengths or are not different in exactly
/// one position. The words are ASCII, so a byte is a letter.
fn single_difference(a: &str, b: &str) -> Option<usize> {
    if a.len() != b.len() {
        return None;
    }
    let mut positions = a
        .bytes()
        .zip(b.bytes())
        .enumerate()
        .filter(|(_, (x, y))| x != y)
        .map(|(i, _)| i);
    match (positions.next(), positions.next()) {
        (Some(i), None) => Some(i),
        _ => None,
    }
}

/// The alphabetically first word that is one letter different from `word`
/// and one step nearer to POOP. `None` for POOP or an unknown word.
#[must_use]
pub fn best_move(dict: &Dictionary, word: &str) -> Option<&'static str> {
    let key = Dictionary::key(word)?;
    let (_, steps) = dict.get_key(key)?;
    let target = steps.checked_sub(1)?;
    let mut best: Option<&'static str> = None;
    for position in 0..WORD_LEN {
        for letter in b'A'..=b'Z' {
            if letter == key[position] {
                continue;
            }
            let mut candidate = key;
            candidate[position] = letter;
            if let Some((found, s)) = dict.get_key(candidate)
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
/// - [`HintError::NoBestMove`] if the last word is not POOP and has no move
///   nearer to POOP. This cannot occur with [`Dictionary::embedded`]; a test
///   checks that every word in it has a best move.
pub fn hint(dict: &Dictionary, words: &[&str]) -> Result<Outcome, HintError> {
    let mut known: Vec<&'static str> = Vec::with_capacity(words.len());
    for (index, word) in words.iter().enumerate() {
        match dict.get(word) {
            Some((w, _)) => known.push(w),
            None => {
                return Err(HintError::UnknownWord {
                    index,
                    word: word.trim().to_ascii_uppercase(),
                });
            }
        }
    }
    let Some(&last) = known.last() else {
        return Err(HintError::NoInput);
    };
    for (index, (&first, &second)) in known.iter().zip(known.iter().skip(1)).enumerate() {
        if single_difference(first, second).is_none() {
            return Err(HintError::NotOneLetterApart {
                index: index + 1,
                first: first.into(),
                second: second.into(),
            });
        }
    }
    if last == "POOP" {
        return Ok(Outcome::Done);
    }
    let no_best_move = || HintError::NoBestMove {
        index: known.len() - 1,
        word: last.into(),
    };
    let next = best_move(dict, last).ok_or_else(no_best_move)?;
    let position = single_difference(last, next).ok_or_else(no_best_move)?;
    let letter = next.as_bytes().get(position).ok_or_else(no_best_move)?;
    Ok(Outcome::Hint {
        position: position + 1,
        letter: char::from(*letter),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::Dictionary;

    #[test]
    fn best_move_single_option() {
        let d = Dictionary::embedded();
        assert_eq!(best_move(d, "INCH"), Some("ITCH"));
    }

    #[test]
    fn best_move_tie_is_alphabetical() {
        let d = Dictionary::embedded();
        // RUMP (3) -> PUMP or ROMP (both 2); PUMP is first.
        assert_eq!(best_move(d, "RUMP"), Some("PUMP"));
    }

    #[test]
    fn best_move_none_for_poop_and_unknown() {
        let d = Dictionary::embedded();
        assert_eq!(best_move(d, "POOP"), None);
        assert_eq!(best_move(d, "XQZW"), None);
    }

    #[test]
    fn every_word_has_a_best_move() {
        let d = Dictionary::embedded();
        for (w, s) in d.words() {
            if s > 0 {
                assert!(best_move(d, w).is_some(), "{w} has no best move");
            }
        }
    }

    #[test]
    fn hint_single_word() {
        let d = Dictionary::embedded();
        assert_eq!(
            hint(d, &["INCH"]),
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
            hint(d, &["FOUR", "POUR"]),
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
            hint(d, &["RUMP", "ROMP"]),
            Ok(Outcome::Hint {
                position: 1,
                letter: 'P'
            })
        );
    }

    #[test]
    fn hint_ignores_case_and_spaces() {
        let d = Dictionary::embedded();
        assert_eq!(hint(d, &[" inch", "Itch "]), hint(d, &["INCH", "ITCH"]));
    }

    #[test]
    fn hint_done_at_poop() {
        let d = Dictionary::embedded();
        assert_eq!(hint(d, &["BOOP", "POOP"]), Ok(Outcome::Done));
    }

    #[test]
    fn hint_no_input() {
        let d = Dictionary::embedded();
        assert_eq!(hint(d, &[]), Err(HintError::NoInput));
    }

    #[test]
    fn hint_unknown_word() {
        let d = Dictionary::embedded();
        assert_eq!(
            hint(d, &["FOUR", "xqzw"]),
            Err(HintError::UnknownWord {
                index: 1,
                word: "XQZW".into()
            })
        );
        assert_eq!(
            hint(d, &["CARTS"]),
            Err(HintError::UnknownWord {
                index: 0,
                word: "CARTS".into()
            })
        );
        assert_eq!(
            hint(d, &["CAFÉ"]),
            Err(HintError::UnknownWord {
                index: 0,
                word: "CAFÉ".into()
            })
        );
    }

    #[test]
    fn hint_rejects_non_ascii_lookalike() {
        let d = Dictionary::embedded();
        assert_eq!(
            hint(d, &["\u{131}nch"]),
            Err(HintError::UnknownWord {
                index: 0,
                word: "\u{131}NCH".into()
            })
        );
    }

    #[test]
    fn hint_not_one_letter_apart() {
        let d = Dictionary::embedded();
        assert_eq!(
            hint(d, &["RUMP", "FOUL"]),
            Err(HintError::NotOneLetterApart {
                index: 1,
                first: "RUMP".into(),
                second: "FOUL".into()
            })
        );
        assert_eq!(
            hint(d, &["RUMP", "RUMP"]),
            Err(HintError::NotOneLetterApart {
                index: 1,
                first: "RUMP".into(),
                second: "RUMP".into()
            })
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
            HintError::UnknownWord {
                index: 0,
                word: "XQZW".into()
            }
            .to_string(),
            "\"XQZW\" is not in the word list."
        );
        assert_eq!(
            HintError::NotOneLetterApart {
                index: 1,
                first: "RUMP".into(),
                second: "FOUL".into()
            }
            .to_string(),
            "\"RUMP\" and \"FOUL\" are not one letter apart."
        );
    }

    #[test]
    fn hint_dead_end_word_is_error_not_panic() {
        let d = Dictionary::from_csv("POOP,0\nCART,3\n");
        assert_eq!(
            hint(&d, &["CART"]),
            Err(HintError::NoBestMove {
                index: 0,
                word: "CART".into()
            })
        );
    }

    #[test]
    fn error_index() {
        assert_eq!(HintError::NoInput.index(), None);
        assert_eq!(
            HintError::UnknownWord {
                index: 3,
                word: "X".into()
            }
            .index(),
            Some(3)
        );
        assert_eq!(
            HintError::NotOneLetterApart {
                index: 2,
                first: "A".into(),
                second: "B".into()
            }
            .index(),
            Some(2)
        );
        assert_eq!(
            HintError::NoBestMove {
                index: 1,
                word: "X".into()
            }
            .index(),
            Some(1)
        );
    }

    #[test]
    fn no_best_move_message() {
        assert_eq!(
            HintError::NoBestMove {
                index: 0,
                word: "CART".into()
            }
            .to_string(),
            "\"CART\" has no route to POOP."
        );
    }
}
