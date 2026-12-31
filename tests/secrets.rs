#![cfg(target_os = "linux")]
//! Known secret values are removed from a text before it reaches a model (decision R2).
//! Each test names what a pass shows and which planted fault it refuses.
//! The encoded texts were produced by Python 3.12 (`json`, `urllib.parse`, `base64`), not by
//! the code under test.

use atlas_kernel::context::secrets::{MARK, MIN_BYTES, Secrets, TooShort};

const PASSWORD: &str = "hunter2-Pa55";
/// A quote, a backslash, a slash, a letter outside ASCII and a space.
const AWKWARD: &str = "p\"a\\ss/w\u{f6}rd 1";

fn clean(values: &[&str], text: &str) -> String {
    Secrets::new(values).unwrap().remove(text).text
}

/// Pass: a known value is gone wherever it stands, also in a path and in an error, and the
/// rest of the text is kept. Refuses a remover that stops after the first place.
#[test]
fn a_known_value_is_removed_from_text_paths_and_errors() {
    let text = "open /srv/hunter2-Pa55/db failed: bad password 'hunter2-Pa55' for app";
    let cleaned = Secrets::new([PASSWORD]).unwrap().remove(text);
    assert_eq!(
        cleaned.text,
        format!("open /srv/{MARK}/db failed: bad password '{MARK}' for app")
    );
    assert_eq!(cleaned.removed, 2);
}

/// Pass: a text without the value comes back unchanged and counts nothing.
/// Refuses a remover that marks text it did not need to touch.
#[test]
fn a_text_without_the_value_is_unchanged() {
    let text = "3 passed, 0 failed in 0.12s (hunter2 is only a part)";
    let cleaned = Secrets::new([PASSWORD]).unwrap().remove(text);
    assert_eq!(cleaned.text, text);
    assert_eq!(cleaned.removed, 0);
}

/// Pass: a value too short to be told from ordinary text is refused by name, so the caller
/// must withhold the output instead. Refuses a remover that accepts an empty value, which
/// would match everywhere.
#[test]
fn a_value_that_is_too_short_is_refused() {
    let short = "a".repeat(MIN_BYTES - 1);
    let enough = "a".repeat(MIN_BYTES);
    assert_eq!(
        Secrets::new(["", PASSWORD, short.as_str()]).err(),
        Some(TooShort(vec![0, 2]))
    );
    assert!(Secrets::new([enough.as_str()]).is_ok());
    // Bytes count, not letters: three letters of two bytes each are long enough.
    assert!(Secrets::new(["\u{f6}\u{f6}\u{f6}"]).is_ok());
}

/// Pass: where one value contains another, nothing of the longer one is left.
/// Refuses a remover that takes the shorter value first and leaves the tail.
#[test]
fn of_two_overlapping_values_nothing_is_left() {
    let text = "token=hunter2-Pa55-extra-tail;";
    for values in [
        [PASSWORD, "hunter2-Pa55-extra-tail"],
        ["hunter2-Pa55-extra-tail", PASSWORD],
    ] {
        assert_eq!(clean(&values, text), format!("token={MARK};"));
    }
    // Two values that overlap in the text without one containing the other.
    assert_eq!(
        clean(&["abcdef-123", "123-ghijkl"], "x abcdef-123-ghijkl y"),
        format!("x {MARK} y")
    );
}

/// Pass: the mark never forms a new value, and values next to each other give one mark each
/// place. Refuses a remover whose output still contains a value.
#[test]
fn the_cleaned_text_contains_no_value() {
    let text = "hunter2-Pa55hunter2-Pa55 hunhunter2-Pa55ter2-Pa55";
    let cleaned = clean(&[PASSWORD], text);
    assert!(!cleaned.contains(PASSWORD));
    assert_eq!(cleaned, format!("{MARK} hun{MARK}ter2-Pa55"));
}

#[test]
fn the_awkward_value_is_removed_as_written() {
    assert_eq!(
        clean(&[AWKWARD], &format!("got {AWKWARD}.")),
        format!("got {MARK}.")
    );
}

/// Pass: the value is found as a JSON encoder writes it, with ASCII only or with the letter
/// kept, with an escaped slash, and with upper or lower case in `\u`. Refuses a remover
/// that looks only for the value as written.
#[test]
fn the_json_form_is_removed() {
    for form in [
        r#"p\"a\\ss/w\u00f6rd 1"#,
        r#"p\"a\\ss/wörd 1"#,
        r#"p\"a\\ss\/w\u00F6rd 1"#,
        r#"p\u0022a\u005css\u002fw\u00f6rd\u00201"#,
    ] {
        let text = format!(r#"{{"error":"login {form} refused","code":7}}"#);
        assert_eq!(
            clean(&[AWKWARD], &text),
            format!(r#"{{"error":"login {MARK} refused","code":7}}"#),
            "{form}"
        );
    }
    // A letter outside the first plane is written as two escapes.
    assert_eq!(
        clean(&["key-\u{1F511}-key"], r"a key-\ud83d\udd11-key b"),
        format!("a {MARK} b")
    );
    assert_eq!(
        clean(&["line1\nline2\ttab"], r"x line1\nline2\ttab y"),
        format!("x {MARK} y")
    );
}

/// Pass: the value is found as it stands in a URL or a form, whichever letters the encoder
/// chose to encode and in whichever case. Refuses a remover that knows one encoder only.
#[test]
fn the_url_form_is_removed() {
    for form in [
        "p%22a%5Css%2Fw%C3%B6rd%201",
        "p%22a%5Css%2Fw%C3%B6rd+1",
        "p%22a%5Css/w%C3%B6rd%201",
        "p%22a%5css%2fw%c3%b6rd%201",
        "%70%22%61%5C%73%73%2F%77%C3%B6%72%64%20%31",
    ] {
        let text = format!("GET /login?user=bob&pw={form}&next=/home 401");
        assert_eq!(
            clean(&[AWKWARD], &text),
            format!("GET /login?user=bob&pw={MARK}&next=/home 401"),
            "{form}"
        );
    }
    // A percent sign of the value itself, written plainly or encoded.
    for form in ["100%25-off", "100%2525-off"] {
        assert_eq!(
            clean(&["100%25-off"], &format!("a {form} b")),
            format!("a {MARK} b")
        );
    }
    // A plus sign stands for a space only. It is no form of another letter.
    assert_eq!(
        clean(&["hunter2 Pa55"], "x hunter2+Pa55 y"),
        format!("x {MARK} y")
    );
    assert_eq!(clean(&[PASSWORD], "x hunter2+Pa55 y"), "x hunter2+Pa55 y");
}

/// Pass: the Base64 form is removed where the value stands alone, and where it stands
/// inside a longer encoded text at each of the three byte positions, as in a Basic
/// authorization of `user:password`. The letters that hold bits of the value and of its
/// neighbour go too, and what belongs only to the neighbour stays. Refuses a remover that
/// knows only the value encoded alone.
#[test]
fn the_base64_form_is_removed_at_every_position() {
    for (encoded, left) in [
        // "hunter2-Pa55" alone
        ("aHVudGVyMi1QYTU1", MARK.to_owned()),
        // "user:hunter2-Pa55": "dXNlcj" holds only bits of "user"
        ("dXNlcjpodW50ZXIyLVBhNTU=", format!("dXNlcj{MARK}")),
        // "u" before and "tail" after
        ("dWh1bnRlcjItUGE1NXRhaWw=", format!("d{MARK}RhaWw=")),
        // "ab" before and "x" after
        ("YWJodW50ZXIyLVBhNTV4", format!("YW{MARK}4")),
        // "zz" after
        ("aHVudGVyMi1QYTU1eno=", format!("{MARK}eno=")),
    ] {
        assert_eq!(
            clean(&[PASSWORD], &format!("Authorization: Basic {encoded}\n")),
            format!("Authorization: Basic {left}\n"),
            "{encoded}"
        );
    }
    // The awkward value ends inside a letter, which is followed by padding.
    assert_eq!(
        clean(&[AWKWARD], "x cCJhXHNzL3fDtnJkIDE= y"),
        format!("x {MARK} y")
    );
}

/// Pass: both Base64 alphabets are known, with and without padding, also when the encoded
/// text was then put into a URL or a JSON string. Refuses a remover that knows only the
/// standard alphabet as written.
#[test]
fn both_base64_alphabets_are_removed_also_inside_a_url_or_json() {
    let value = "??>>??>>";
    for (encoded, left) in [
        ("Pz8+Pj8/Pj4=", MARK.to_owned()),
        ("Pz8-Pj8_Pj4=", MARK.to_owned()),
        ("Pz8+Pj8/Pj4", MARK.to_owned()),
        ("Pz8%2BPj8%2FPj4%3D", MARK.to_owned()),
        // "x" before and "y" after
        ("eD8/Pj4/Pz4+eQ==", format!("e{MARK}eQ==")),
        ("eD8_Pj4_Pz4-eQ==", format!("e{MARK}eQ==")),
        ("eD8%2FPj4%2FPz4%2BeQ%3D%3D", format!("e{MARK}eQ%3D%3D")),
        (r"eD8\/Pj4\/Pz4+eQ==", format!("e{MARK}eQ==")),
    ] {
        assert_eq!(
            clean(&[value], &format!("a {encoded} b")),
            format!("a {left} b"),
            "{encoded}"
        );
    }
}

/// Pass: Base64 of something else is kept. Refuses a remover that takes every encoded
/// text away.
#[test]
fn base64_of_another_text_is_kept() {
    // "user:" and "hunter2-Pa56"
    let text = "a dXNlcjo= b aHVudGVyMi1QYTU2 c";
    assert_eq!(clean(&[PASSWORD], text), text);
}

/// Pass: the value is found as Python and Rust write a text down in an error message.
/// Refuses a remover that knows only the escapes of JSON.
#[test]
fn the_value_is_removed_as_an_error_message_writes_it_down() {
    let value = "it's \"x\"\u{7}-k\u{e9}y\\z";
    for form in [
        // Python: repr of the text, repr of its bytes, ascii()
        r#"it\'s "x"\x07-kéy\\z"#,
        r#"it\'s "x"\x07-k\xc3\xa9y\\z"#,
        r#"it\'s "x"\x07-k\xe9y\\z"#,
        // Rust: {:?} and escape_default
        r#"it's \"x\"\u{7}-kéy\\z"#,
        r#"it\'s \"x\"\u{7}-k\u{e9}y\\z"#,
    ] {
        assert_eq!(
            clean(&[value], &format!("ValueError: bad key '{form}' (line 3)")),
            format!("ValueError: bad key '{MARK}' (line 3)"),
            "{form}"
        );
    }
    assert_eq!(
        clean(&["key-\u{1F511}-key"], r"a key-\U0001f511-key b"),
        format!("a {MARK} b")
    );
}

/// Pass: a text in which the letters of a value can be read in very many ways is still
/// answered at once. Refuses a remover that follows every way by itself, which would not
/// end here in a lifetime.
#[test]
fn many_ways_to_read_a_text_do_not_slow_the_answer() {
    let value = format!("{}!", "\\".repeat(80));
    let text = format!("a {} b {}! c", "\\".repeat(120), "\\".repeat(120));
    let cleaned = clean(&[&value], &text);
    assert_eq!(cleaned, format!("a {} b {MARK} c", "\\".repeat(120)));
}
