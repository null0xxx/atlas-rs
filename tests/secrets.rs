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
    let text = "hunter2 is only a part, and 3 passed, 0 failed in 0.12s";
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
    // A line break counts once, however it is written.
    assert_eq!(
        Secrets::new(["\r\n\r\n\r\n"]).err(),
        Some(TooShort(vec![0]))
    );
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

/// Pass: after the removal the value does not stand in this text, and values next to each
/// other give one mark. Refuses a remover whose output still contains the value.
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
    let other = "x hunter2+Pa55 is another text than the value";
    assert_eq!(clean(&[PASSWORD], other), other);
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
    // "user:" and "hola mundo"
    let text = "a dXNlcjo= b aG9sYSBtdW5kbw== c";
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
    let rest = "and a rest of more than 24 bytes";
    let text = format!("a {} b {}! {rest}", "\\".repeat(120), "\\".repeat(120));
    let cleaned = clean(&[&value], &text);
    assert_eq!(cleaned, format!("a {} b {MARK} {rest}", "\\".repeat(120)));
}

/// Pass: the letter that the value shares with its neighbour is removed also where it is
/// a plus sign or a slash that a URL or a JSON string wrote in its own way. Refuses a
/// remover that knows the shared letter only as written, which leaves bits of the value.
#[test]
fn a_shared_base64_letter_is_removed_in_its_escaped_form() {
    // "c" before "\u{fffd}key-0?": the shared letter before is a plus sign.
    // "a?" before it: the shared letter before is a slash.
    for (encoded, left) in [
        ("Y++/vWtleS0wPw==", "Y"),
        ("Y%2B%2B%2FvWtleS0wPw%3D%3D", "Y"),
        (r"Y++\/vWtleS0wPw==", "Y"),
        ("YT/vv71rZXktMD8=", "YT"),
        ("YT%2Fvv71rZXktMD8%3D", "YT"),
        (r"YT\/vv71rZXktMD8=", "YT"),
    ] {
        assert_eq!(
            clean(&["\u{fffd}key-0?"], &format!("a {encoded} b")),
            format!("a {left}{MARK} b"),
            "{encoded}"
        );
    }
    // "okey-12?" before "é and more": the shared letter after is a slash.
    for (encoded, left) in [
        ("b2tleS0xMj/DqSBhbmQgbW9yZQ==", "DqSBhbmQgbW9yZQ=="),
        (
            "b2tleS0xMj%2FDqSBhbmQgbW9yZQ%3D%3D",
            "DqSBhbmQgbW9yZQ%3D%3D",
        ),
        (r"b2tleS0xMj\/DqSBhbmQgbW9yZQ==", "DqSBhbmQgbW9yZQ=="),
    ] {
        assert_eq!(
            clean(&["okey-12?"], &format!("a {encoded} b")),
            format!("a {MARK}{left} b"),
            "{encoded}"
        );
    }
}

/// Pass: a place that begins before an earlier one, because its shared letter lies
/// further left, still joins it completely. Refuses a remover that joins places in the
/// order in which it met them, which leaves the start of the later one.
#[test]
fn a_place_that_reaches_back_before_another_joins_it() {
    // The second value stands as written inside the encoded form of the first.
    assert_eq!(
        clean(
            &["\u{fffd}key-0?", "B%2B%2Fv"],
            "a Y%2B%2B%2FvWtleS0wPw%3D%3D b"
        ),
        format!("a Y{MARK} b")
    );
}

/// Pass: values of six, seven and eight bytes are removed from Base64 at each byte
/// position, alone and before a neighbour, and exactly the letters without a bit of the
/// value stay. The table was computed in Python from the positions of the bits. Refuses a
/// remover whose arithmetic is right for one length only.
#[test]
fn base64_is_removed_for_every_length_and_position() {
    for (value, encoded, before, after) in [
        ("Zq9-kT", "WnE5LWtU", "", ""),
        ("Zq9-kT", "WnE5LWtUIQ==", "", "IQ=="),
        ("Zq9-kT", "WnE5LWtUdGFpbA==", "", "dGFpbA=="),
        ("Zq9-kT", "dVpxOS1rVA==", "d", ""),
        ("Zq9-kT", "dVpxOS1rVCE=", "d", "E="),
        ("Zq9-kT", "dVpxOS1rVHRhaWw=", "d", "RhaWw="),
        ("Zq9-kT", "YWJacTkta1Q=", "YW", ""),
        ("Zq9-kT", "YWJacTkta1Qh", "YW", "h"),
        ("Zq9-kT", "YWJacTkta1R0YWls", "YW", "0YWls"),
        ("Zq9-kT4", "WnE5LWtUNA==", "", ""),
        ("Zq9-kT4", "WnE5LWtUNCE=", "", "E="),
        ("Zq9-kT4", "WnE5LWtUNHRhaWw=", "", "RhaWw="),
        ("Zq9-kT4", "dVpxOS1rVDQ=", "d", ""),
        ("Zq9-kT4", "dVpxOS1rVDQh", "d", "h"),
        ("Zq9-kT4", "dVpxOS1rVDR0YWls", "d", "0YWls"),
        ("Zq9-kT4", "YWJacTkta1Q0", "YW", ""),
        ("Zq9-kT4", "YWJacTkta1Q0IQ==", "YW", "IQ=="),
        ("Zq9-kT4", "YWJacTkta1Q0dGFpbA==", "YW", "dGFpbA=="),
        ("Zq9-kT4w", "WnE5LWtUNHc=", "", ""),
        ("Zq9-kT4w", "WnE5LWtUNHch", "", "h"),
        ("Zq9-kT4w", "WnE5LWtUNHd0YWls", "", "0YWls"),
        ("Zq9-kT4w", "dVpxOS1rVDR3", "d", ""),
        ("Zq9-kT4w", "dVpxOS1rVDR3IQ==", "d", "IQ=="),
        ("Zq9-kT4w", "dVpxOS1rVDR3dGFpbA==", "d", "dGFpbA=="),
        ("Zq9-kT4w", "YWJacTkta1Q0dw==", "YW", ""),
        ("Zq9-kT4w", "YWJacTkta1Q0dyE=", "YW", "E="),
        ("Zq9-kT4w", "YWJacTkta1Q0d3RhaWw=", "YW", "RhaWw="),
    ] {
        // The text is nothing but the encoded form, so it begins and ends with it.
        assert_eq!(
            clean(&[value], encoded),
            format!("{before}{MARK}{after}"),
            "{encoded}"
        );
    }
}

/// Pass: the shared letter and the padding are found in every form that the letters
/// between them are found in. Refuses a remover that knows them only as written, which
/// keeps up to four bits of the value at each end.
#[test]
fn a_shared_letter_and_padding_are_removed_in_every_form() {
    // "secretc" before U+10D0: the shared letter after is a plus sign.
    assert_eq!(
        clean(&["secretc"], r"a c2VjcmV0Y\u002BGDkA== b"),
        format!("a {MARK}GDkA== b")
    );
    // "w" before "\u{10de}abcdef": the shared letter before is a plus sign.
    assert_eq!(
        clean(&["\u{10de}abcdef"], r"a d\u002BGDnmFiY2RlZg== b"),
        format!("a d{MARK} b")
    );
    // Every letter of "dVpxOS1rVCE=" as a percent sign and two digits.
    let all: String = "dVpxOS1rVCE="
        .bytes()
        .map(|b| format!("%{b:02X}"))
        .collect();
    assert_eq!(clean(&["Zq9-kT"], &all), format!("%64{MARK}%45%3D"));
    // "hunter2" alone has two padding signs.
    for encoded in [
        "aHVudGVyMg==",
        "aHVudGVyMg%3D%3D",
        "aHVudGVyMg%3d%3d",
        r"aHVudGVyMg\u003d\u003D",
    ] {
        assert_eq!(
            clean(&["hunter2"], &format!("a {encoded} b")),
            format!("a {MARK} b"),
            "{encoded}"
        );
    }
}

/// Pass: a text that is empty, that is the value, or that ends with it is answered
/// rightly. Refuses a remover that misses a value at the last byte.
#[test]
fn the_ends_of_a_text_are_handled() {
    let secrets = Secrets::new([PASSWORD]).unwrap();
    assert_eq!(secrets.remove("").text, "");
    assert_eq!(secrets.remove("").removed, 0);
    assert_eq!(secrets.remove(PASSWORD).text, MARK);
    assert_eq!(secrets.remove("pw=hunter2-Pa55").text, format!("pw={MARK}"));
    let other = "hunter2-Pa5 is not the value, as the rest shows";
    assert_eq!(secrets.remove(other).text, other);
    assert_eq!(secrets.remove("hunter2-Pa55é").text, format!("{MARK}é"));
}

/// Pass: a zero byte, a bell and a vertical tab are found as Rust, Python, Go and C write
/// them in an error. Refuses a remover that knows only the escapes of JSON.
#[test]
fn rare_control_letters_are_found_as_an_error_writes_them() {
    assert_eq!(
        clean(&["abc\0de\u{7}f\u{b}g"], r#"bad key "abc\0de\af\vg" here"#),
        format!(r#"bad key "{MARK}" here"#)
    );
}

/// Pass: Base64 that a tool broke into lines is found, with the break written out or as an
/// escape, also where the break stands next to the shared letter. A line break after the
/// place stays. Refuses a remover that needs the encoded text in one piece.
#[test]
fn base64_broken_into_lines_is_removed() {
    for (encoded, left) in [
        ("aHVudGVy\nMi1QYTU1", MARK.to_owned()),
        ("aHVudGVy\r\nMi1Q\r\nYTU1", MARK.to_owned()),
        (r"aHVudGVy\nMi1QYTU1", MARK.to_owned()),
        // "user:hunter2-Pa55" broken after and before the shared letter
        ("dXNlcjp\nodW50ZXIyLVBhNTU=", format!("dXNlcj{MARK}")),
        ("dXNlcj\npodW50ZXIyLVBhNTU=", format!("dXNlcj\n{MARK}")),
        // "u" before and "tail" after, broken before the shared letter after
        ("dWh1bnRlcjItUGE1N\nXRhaWw=", format!("d{MARK}RhaWw=")),
        ("aHVudGVyMi1QYTU1\nnext line", format!("{MARK}\nnext line")),
    ] {
        assert_eq!(
            clean(&[PASSWORD], &format!("key: {encoded}")),
            format!("key: {left}"),
            "{encoded:?}"
        );
    }
}

/// Pass: the value is found as a report in HTML or XML writes it, with names or numbers.
/// Refuses a remover that reads such a report as plain text.
#[test]
fn the_html_form_is_removed() {
    let value = "Xk9&mQ2<vT\"'>";
    for form in [
        "Xk9&amp;mQ2&lt;vT&quot;&#x27;&gt;",
        "Xk9&amp;mQ2&lt;vT&quot;&apos;&gt;",
        "Xk9&#38;mQ2&#60;vT&#34;&#39;&#62;",
        "Xk9&#x26;mQ2&#x3C;vT&#x22;&#x27;&#x3E;",
    ] {
        assert_eq!(
            clean(&[value], &format!("<failure message=\"got {form}.\"/>")),
            format!("<failure message=\"got {MARK}.\"/>"),
            "{form}"
        );
    }
    // The first letter itself is written as a name.
    assert_eq!(
        clean(&["&token=abc"], "a &amp;token=abc b"),
        format!("a {MARK} b")
    );
    // A number of another letter is no form of this one.
    let other = "hunter2&#46;Pa55 is another text than the value";
    assert_eq!(clean(&[PASSWORD], other), other);
}

/// Pass: the value is found with a backslash before its signs, as a pattern or a shell
/// writes it, and with the line break of another system. Refuses a remover that knows
/// only the escapes of JSON.
#[test]
fn a_backslash_before_a_sign_and_another_line_break_are_known() {
    assert_eq!(
        clean(&[PASSWORD], r"re: hunter2\-Pa55$"),
        format!("re: {MARK}$")
    );
    assert_eq!(
        clean(&["pa$$word 1"], r"+ login pa\$\$word\ 1 ok"),
        format!("+ login {MARK} ok")
    );
    assert_eq!(
        clean(&["line1\nline2"], "x line1\r\nline2 y"),
        format!("x {MARK} y")
    );
    // A backslash before a letter that is no sign is another text.
    assert_eq!(clean(&[PASSWORD], r"h\unter2-Pa55"), r"h\unter2-Pa55");
}

/// Pass: a value that the end of the text cut off is removed if six bytes of it are left.
/// A beginning in the middle of the text stays, as the documentation says. Refuses a
/// remover that needs the whole value.
#[test]
fn a_value_cut_off_by_the_end_of_the_text_is_removed() {
    let value = "sk-live-0123456789abcdef";
    assert_eq!(
        clean(&[value], "key=sk-live-0123456789abc"),
        format!("key={MARK}")
    );
    assert_eq!(clean(&[value], "key=sk-liv"), format!("key={MARK}"));
    assert_eq!(clean(&[value], "key=sk-li"), "key=sk-li");
    // A beginning that breaks off close to the end goes with the rest, whatever that is.
    assert_eq!(
        clean(&[value], "key=sk-live-0123 and more"),
        format!("key={MARK}")
    );
    // Further from the end it is another text.
    let other = "key=sk-live-0123 and then a rest of more than 24 bytes";
    assert_eq!(clean(&[value], other), other);
}

/// Pass: the second alphabet is known also for the first letter that is searched for.
/// Refuses a remover that looks only at places beginning with a letter of the first one.
#[test]
fn the_second_alphabet_may_begin_the_place() {
    // "u" before "\u{3ff}secret": after the shared letter comes a plus sign, here a minus.
    for encoded in ["dc+/c2VjcmV0", "dc-_c2VjcmV0"] {
        assert_eq!(
            clean(&["\u{3ff}secret"], &format!("a {encoded} b")),
            format!("a d{MARK} b"),
            "{encoded}"
        );
    }
}

/// Pass: a value given twice gives one mark for each place, as a value given once does.
#[test]
fn a_value_given_twice_is_one_value() {
    let cleaned = Secrets::new([PASSWORD, PASSWORD])
        .unwrap()
        .remove("a hunter2-Pa55 b");
    assert_eq!(
        (cleaned.text.as_str(), cleaned.removed),
        (format!("a {MARK} b").as_str(), 1)
    );
}

/// Pass: a place is found also where the first letter of the value is not written as
/// itself. Refuses a remover that looks only at places beginning with that letter.
#[test]
fn the_first_letter_may_be_written_in_another_form() {
    for (value, text, left) in [
        ("<tag>secret", "a &lt;tag&gt;secret b", "a "),
        ("hunter2-Pa55", "a &#104;unter2-Pa55 b", "a "),
        ("\"quoted-key\"", r#"{"k":"\"quoted-key\" b"#, r#"{"k":""#),
        ("hunter2-Pa55", r"a \u0068unter2-Pa55 b", "a "),
        ("hunter2-Pa55", "a %68unter2-Pa55 b", "a "),
        (" leading-space", "a=1&b=+leading-space b", "a=1&b="),
    ] {
        assert_eq!(clean(&[value], text), format!("{left}{MARK} b"), "{text}");
    }
    // A line break that is written as an escape before the encoded form is not part of it.
    assert_eq!(
        clean(&[PASSWORD], r"x\naHVudGVyMi1QYTU1"),
        format!(r"x\n{MARK}")
    );
}

/// Pass: the Base64 form that the end of the text cut off is removed at each of the three
/// byte positions, if its letters hold six bytes of the value. Refuses a remover that cuts
/// off only the value as written.
#[test]
fn base64_cut_off_by_the_end_of_the_text_is_removed() {
    for (text, left) in [
        ("key: aHVudGVyMi", format!("key: {MARK}")),
        // "user:hunter2-Pa55" and "u" before the value
        ("key: dXNlcjpodW50ZXIyLV", format!("key: dXNlcj{MARK}")),
        ("key: dWh1bnRlcjItU", format!("key: d{MARK}")),
        // A line break is all that follows.
        ("key: aHVudGVyMi\n", format!("key: {MARK}")),
        // Seven letters hold only five bytes.
        ("key: aHVudGV", "key: aHVudGV".to_owned()),
    ] {
        assert_eq!(clean(&[PASSWORD], text), left, "{text}");
    }
}

/// Pass: a value is removed also where the text ends inside a letter that is written with
/// several signs. Refuses a remover that needs the last letter whole.
#[test]
fn a_value_cut_off_inside_an_escaped_letter_is_removed() {
    for text in [
        "pw=p%22a%5Css%2Fw%C3",
        "pw=p%22a%5Css%2Fw%",
        "pw=p%22a%5Css%2",
        r#"pw=p\"a\\ss/w\u00f"#,
        r#"pw=p\"a\\ss/w\"#,
        "pw=p&quot;a\\ss/w&#24",
    ] {
        assert_eq!(clean(&[AWKWARD], text), format!("pw={MARK}"), "{text}");
    }
    // Three bytes of the value are not enough.
    assert_eq!(clean(&[AWKWARD], "pw=p%22a%5"), "pw=p%22a%5");
    // The value goes on in the middle of the text, so nothing was cut off.
    let other = "pw=p%22a%5Css%2Zw and much more text after it";
    assert_eq!(clean(&[AWKWARD], other), other);
    // The sign that begins the unfinished form is itself the next letter of the value.
    for (value, text) in [
        ("secret&xyz", "pw=secret&am"),
        ("passwd%xyz", "pw=passwd%2"),
        (r"passwd\xyz", r"pw=passwd\u005"),
        // A letter of four bytes as Python writes the bytes of a text.
        ("secret-\u{1F511}-key", r"pw=secret-\xf0\x9f\x94"),
        ("secret-\u{1F511}-key", r"pw=secret-\xf0\x9f\x94\x9"),
        // The text ends between a carriage return and its line feed.
        ("secret1\r\nline2", "pw=secret1\r"),
        ("secret1\nline2", "pw=secret1&#13;"),
    ] {
        assert_eq!(clean(&[value], text), format!("pw={MARK}"), "{text:?}");
    }
    // Base64 before a carriage return, and a shared letter cut off inside its own form.
    assert_eq!(
        clean(&[PASSWORD], "key: aHVudGVyMi\r"),
        format!("key: {MARK}")
    );
    assert_eq!(clean(&["secretc"], "a c2VjcmV0Y%2"), format!("a {MARK}"));
}

/// Pass: a line break of a value is found in either way of writing it, as written, as an
/// escape, in a URL and in Base64. Refuses a remover that takes the value byte by byte.
#[test]
fn a_line_break_of_a_value_is_found_in_either_way_of_writing_it() {
    for value in ["line1\nline2", "line1\r\nline2"] {
        for text in [
            "x line1\nline2 y",
            "x line1\r\nline2 y",
            r"x line1\nline2 y",
            r"x line1\r\nline2 y",
            "x line1%0Aline2 y",
            "x line1%0D%0Aline2 y",
            r"x line1\u000d\u000aline2 y",
            // Base64 of the value with one and with the other line break
            "x bGluZTEKbGluZTI= y",
            "x bGluZTENCmxpbmUy y",
        ] {
            assert_eq!(
                clean(&[value], text),
                format!("x {MARK} y"),
                "{value:?} {text}"
            );
        }
    }
    // A carriage return alone is no line break of the value.
    assert_eq!(
        clean(&["line1\nline2"], "x line1\rline2 y"),
        "x line1\rline2 y"
    );
}

/// Pass: the line break inside Base64 is known in every form in which a letter is known,
/// the next line may be indented, and a break that is written as an escape next to the
/// shared letter is not taken for that letter. Refuses a remover that knows the break only
/// as written, and one that takes the `n` of an escaped break for a Base64 letter.
#[test]
fn a_line_break_inside_base64_is_known_in_every_form() {
    for encoded in [
        "aHVudGVy%0AMi1QYTU1",
        "aHVudGVy%0D%0AMi1QYTU1",
        "aHVudGVy&#10;Mi1QYTU1",
        "aHVudGVy&#xA;Mi1QYTU1",
        r"aHVudGVy\u000aMi1QYTU1",
        r"aHVudGVy\r\nMi1QYTU1",
        "aHVudGVy\n  Mi1QYTU1",
        "aHVudGVy\r\n\tMi1QYTU1",
    ] {
        assert_eq!(
            clean(&[PASSWORD], &format!("key={encoded}")),
            format!("key={MARK}"),
            "{encoded:?}"
        );
    }
    for (encoded, left) in [
        // "user:hunter2-Pa55": the shared letter is the "p" before the break.
        (r"dXNlcjp\nodW50ZXIyLVBhNTU=", "dXNlcj"),
        (r"dXNlcjp\r\nodW50ZXIyLVBhNTU=", "dXNlcj"),
        ("dXNlcjp\n\todW50ZXIyLVBhNTU=", "dXNlcj"),
        ("dXNlcjp%0AodW50ZXIyLVBhNTU=", "dXNlcj"),
        // "uhunter2-Pa55": the shared letter is the "W".
        (r"dW\nh1bnRlcjItUGE1NQ==", "d"),
    ] {
        assert_eq!(
            clean(&[PASSWORD], &format!("key={encoded}")),
            format!("key={left}{MARK}"),
            "{encoded:?}"
        );
    }
    // The indent is written in the form of the text around it. More than 24 bytes follow,
    // so that nothing counts as cut off.
    let rest = " and a rest of more than 24 bytes";
    for encoded in [
        r"aHVudGVy\n\tMi1QYTU1",
        "aHVudGVy%0A%20%20Mi1QYTU1",
        r"aHVudGVy\r\n\u0020\u0009Mi1QYTU1",
    ] {
        assert_eq!(
            clean(&[PASSWORD], &format!("key={encoded}{rest}")),
            format!("key={MARK}{rest}"),
            "{encoded:?}"
        );
    }
    assert_eq!(
        clean(
            &[PASSWORD],
            &format!(r"key=dXNlcjp\n\todW50ZXIyLVBhNTU={rest}")
        ),
        format!("key=dXNlcj{MARK}{rest}")
    );
    // In a form of a web page an indent is written with plus signs.
    for (value, encoded, cleaned) in [
        (PASSWORD, "aHVudGVy%0A++Mi1QYTU1", MARK.to_owned()),
        (PASSWORD, "aHVudGVy%0D%0A+Mi1QYTU1", MARK.to_owned()),
        // "user:" before the value: the shared letter stands before the break.
        (
            PASSWORD,
            "dXNlcjp%0A++odW50ZXIyLVBhNTU=",
            format!("dXNlcj{MARK}"),
        ),
        // "u" before the value and "tail" after it: a shared letter stands behind the break.
        (
            PASSWORD,
            "dWh1bnRlcjItUGE1N%0A++XRhaWw=",
            format!("d{MARK}RhaWw="),
        ),
        // A plus sign that is a letter, in a text that escapes line breaks and no plus.
        ("??>>??>>", "Pz8%0A+Pj8/Pj4=", MARK.to_owned()),
    ] {
        assert_eq!(
            clean(&[value], &format!("key={encoded}{rest}")),
            format!("key={cleaned}{rest}"),
            "{encoded:?}"
        );
    }
    // Behind a break that is written as it is, a plus sign is a letter of Base64 and no
    // indent. The first text has one plus sign too many and is another text. The second
    // is "??>>??>>" broken after three letters.
    assert_eq!(
        clean(&["??>>??>>"], &format!("key=Pz8+\n+Pj8/Pj4={rest}")),
        format!("key=Pz8+\n+Pj8/Pj4={rest}")
    );
    assert_eq!(
        clean(&["??>>??>>"], &format!("key=Pz8\n+Pj8/Pj4={rest}")),
        format!("key={MARK}{rest}")
    );
    // The shared letter itself is a plus sign: "k" before the value "\u{20ac}uro-geld", broken
    // after the first letter. The letter before the break is no part of the place.
    assert_eq!(
        clean(
            &["\u{20ac}uro-geld"],
            &format!("key=a\n+KCrHVyby1nZWxk{rest}")
        ),
        format!("key=a\n{MARK}{rest}")
    );
    // The same behind the value "secret?", in a text that ends the Base64 there.
    assert_eq!(
        clean(&["secret?"], &format!("key=c2VjcmV0P%0A+\"{rest}")),
        format!("key={MARK}\"{rest}")
    );
    // Next to a break with a percent sign a plus sign can be the shared letter or an
    // indent, and the text does not say which. The larger place is removed: here the
    // letter "a" before the break, and the letter "G" behind the plus sign.
    assert_eq!(
        clean(
            &["\u{20ac}uro-geld"],
            &format!("key=a%0A+KCrHVyby1nZWxk{rest}")
        ),
        format!("key={MARK}{rest}")
    );
    assert_eq!(
        clean(&["secretc"], &format!("key=c2VjcmV0Y%0A+GDkA=={rest}")),
        format!("key={MARK}DkA=={rest}")
    );
    // The shared letter cut off inside its own form, behind such an indent.
    assert_eq!(clean(&["okey-12?"], "b2tleS0xMj%0A+%2"), MARK);
    assert_eq!(clean(&["okey-12?"], "b2tleS0xMj%0D%0A++%2"), MARK);
    // The shared letter after, behind a line break and cut off inside its own form.
    assert_eq!(clean(&["okey-12?"], "b2tleS0xMj\n%2"), MARK);
    // The shared letter before as a numbered entity of nine bytes.
    assert_eq!(
        clean(&["\u{10de}abcdef"], "a d&#x0002B;GDnmFiY2RlZg== b"),
        format!("a d{MARK} b")
    );
}
