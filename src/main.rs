//! Command-line hint tool: `xlaxle WORD [WORD ...]`.

use std::process::ExitCode;

use xlaxle::dictionary::Dictionary;
use xlaxle::hint::{HintError, hint};

const USAGE: &str = "Usage: xlaxle WORD [WORD ...]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args
        .iter()
        .flat_map(|arg| arg.split(|c: char| c.is_whitespace() || c == ','))
        .filter(|word| !word.is_empty())
        .collect();

    match hint(&Dictionary::embedded(), &words) {
        Ok(outcome) => {
            println!("{outcome}");
            ExitCode::SUCCESS
        }
        Err(HintError::NoInput) => {
            eprintln!("{}\n{USAGE}", HintError::NoInput);
            ExitCode::from(2)
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(1)
        }
    }
}
