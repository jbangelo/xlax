use std::process::Command;

/// Runs the binary and returns the exit code, stdout and stderr.
fn run(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_xlaxle"))
        .args(args)
        .output()
        .expect("binary runs");
    (
        output.status.code().expect("exit code"),
        String::from_utf8(output.stdout).expect("utf-8 stdout"),
        String::from_utf8(output.stderr).expect("utf-8 stderr"),
    )
}

#[test]
fn prints_hint() {
    let (code, out, _) = run(&["FOUR", "POUR"]);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "Change letter 3 to O.");
}

#[test]
fn accepts_words_in_one_argument() {
    assert_eq!(run(&["FOUR POUR"]), run(&["FOUR", "POUR"]));
    assert_eq!(run(&["FOUR,POUR"]), run(&["FOUR", "POUR"]));
}

#[test]
fn done_at_poop() {
    let (code, out, _) = run(&["BOOP", "POOP"]);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "You are at POOP. You are done!");
}

#[test]
fn unknown_word_exits_1() {
    let (code, out, err) = run(&["XQZW"]);
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert_eq!(err.trim(), "\"XQZW\" is not in the word list.");
}

#[test]
fn no_input_shows_usage_and_exits_2() {
    let (code, _, err) = run(&[]);
    assert_eq!(code, 2);
    assert!(err.contains("Usage: xlaxle WORD [WORD ...]"));
}

#[test]
fn output_never_shows_next_word() {
    // INCH -> ITCH: the hint must not contain "ITCH".
    let (_, out, _) = run(&["INCH"]);
    assert!(!out.contains("ITCH"));
}

#[cfg(unix)]
#[test]
fn non_utf8_argument_is_unknown_word() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let output = Command::new(env!("CARGO_BIN_EXE_xlaxle"))
        .arg(OsStr::from_bytes(b"AB\xffC"))
        .output()
        .expect("binary runs");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("is not in the word list."));
}
