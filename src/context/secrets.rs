//! Known secret values are removed from a text before it reaches a model (rule 25, R2).
//!
//! Pure code. It takes the values and a text, and gives the text back without them. Which
//! files hold secrets and how a file is split into values is decided elsewhere.
//!
//! This lowers the risk and does not exclude it. See `remove` for what is not found.

/// A shorter value cannot be told from ordinary text, and its Base64 form is only a few
/// letters. The caller must then withhold the whole output.
pub const MIN_BYTES: usize = 6;
/// Stands where a value was.
pub const MARK: &str = "[removed]";
/// A value that breaks off this close to the end of a text counts as cut off by the end.
/// No letter, and no line break, is longer in any form.
const NEAR_END: usize = 24;

/// The positions, in the order given, of the values shorter than `MIN_BYTES`.
#[derive(Debug, PartialEq, Eq)]
pub struct TooShort(pub Vec<usize>);

pub struct Cleaned {
    pub text: String,
    /// Places where a mark was set. Values that touch or overlap share one mark.
    pub removed: usize,
}

/// One way in which a value can stand in a text.
struct Needle {
    chars: Vec<char>,
    /// Set for a Base64 form: the letter before, or after, holds bits of the value too.
    base64: Option<(bool, bool)>,
    /// The bytes with which the first letter can begin as written.
    first: Vec<u8>,
}

impl Needle {
    fn new(chars: Vec<char>, base64: Option<(bool, bool)>) -> Self {
        let mut first = vec![];
        let mut starts = |c: char| first.push(c.encode_utf8(&mut [0; 4]).as_bytes()[0]);
        match (chars.first(), base64) {
            (Some('+'), Some(_)) => "+-".chars().for_each(&mut starts),
            (Some('/'), Some(_)) => "/_".chars().for_each(&mut starts),
            (Some(&c), _) => starts(c),
            (None, _) => {}
        }
        Self {
            chars,
            base64,
            first,
        }
    }
}

/// The known values. It has no `Debug`, so that no value is printed by accident.
pub struct Secrets {
    needles: Vec<Needle>,
}

impl Secrets {
    /// Refuses all values if one is too short, and says which.
    pub fn new<I, S>(values: I) -> Result<Self, TooShort>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut needles = vec![];
        let mut short = vec![];
        for (at, value) in values.into_iter().enumerate() {
            let value = value.as_ref();
            // A line break is searched for in either way of writing it, see `forms`, so
            // the shorter way counts.
            let unix = value.replace("\r\n", "\n");
            if unix.len() < MIN_BYTES {
                short.push(at);
                continue;
            }
            needles.push(Needle::new(unix.chars().collect(), None));
            // Inside a longer encoded text the value begins at one of three byte positions,
            // and each gives other letters. Only letters that the value alone fills are
            // searched for. A letter shared with a neighbour is removed with the place.
            // In Base64 the two ways of writing a line break give other letters.
            for bytes in [value, &unix, &unix.replace('\n', "\r\n")] {
                for shift in 0..3 {
                    let mut data = vec![0; shift];
                    data.extend_from_slice(bytes.as_bytes());
                    let letters = base64(&data);
                    let filled = data.len() * 8 / 6;
                    needles.push(Needle::new(
                        letters[[0, 2, 3][shift]..filled].to_vec(),
                        Some((shift != 0, filled < letters.len())),
                    ));
                }
            }
        }
        // The same value given twice is searched for once.
        needles.sort_by(|a, b| (&a.chars, a.base64).cmp(&(&b.chars, b.base64)));
        needles.dedup_by(|a, b| a.chars == b.chars && a.base64 == b.base64);
        if short.is_empty() {
            Ok(Self { needles })
        } else {
            Err(TooShort(short))
        }
    }

    /// Replace every place where a value stands by `MARK`: as written, in its JSON, URL,
    /// HTML and Base64 forms, with a backslash before a sign as a pattern or a shell
    /// writes it, and as Python, Rust, Go or C write a text down in an error. Base64 may
    /// be broken into lines and indented, and a line break in a value may be written in
    /// either way.
    ///
    /// A value that the end of the text cuts off is removed if at least `MIN_BYTES` of it
    /// are left, a line break counted as one. For this, such a beginning of a value is
    /// removed together with the rest of the text wherever it breaks off fewer than 24
    /// bytes before the end, also if the rest is something else. In Base64 a line break
    /// counts as the bytes that were encoded, and a text that differs from the value only
    /// in the bits of a letter that it shares with a neighbour is removed too. Next to
    /// a line break written with a percent sign and followed by plus signs, one letter of
    /// the neighbour may be removed as well, since a plus sign is an indent or a letter.
    ///
    /// Not found:
    /// - a value split over two texts, cut off anywhere but at the end, or shortened with
    ///   dots in the middle. So pass each text whole, and clean it before it is shortened
    /// - a value of several lines that is printed with something before each line. Give
    ///   each of its lines as a value of its own
    /// - a letter written as an HTML name other than amp, lt, gt, quot and apos
    /// - an apostrophe as a shell writes it between apostrophes, and a backslash before a
    ///   tab or a line break
    /// - a value encoded twice, in other upper and lower case, as UTF-16, as hex digits or
    ///   as a list of byte numbers, with octal escapes, with colour codes inside it,
    ///   compressed or encrypted
    ///
    /// A text that lists many guesses shows by the place of the mark which guess was right.
    /// Code that can read a value can also print it in a form that nothing here knows.
    pub fn remove(&self, text: &str) -> Cleaned {
        let bytes = text.as_bytes();
        let (mut at, mut next) = (vec![], vec![]);
        let mut places: Vec<(usize, usize)> = vec![];
        for (start, byte) in bytes.iter().enumerate() {
            // Every other form of a letter begins with one of these signs.
            let escaped = matches!(byte, b'%' | b'\\' | b'+' | b'&' | b'\r');
            for needle in &self.needles {
                if escaped || needle.first.contains(byte) {
                    places.extend(needle.place(bytes, start, &mut at, &mut next));
                }
            }
        }
        places.sort_unstable();
        let mut found: Vec<(usize, usize)> = vec![];
        for (start, end) in places {
            match found.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => found.push((start, end)),
            }
        }
        let mut out = Vec::with_capacity(bytes.len());
        let mut kept = 0;
        for &(start, end) in &found {
            out.extend_from_slice(&bytes[kept..start]);
            out.extend_from_slice(MARK.as_bytes());
            kept = end;
        }
        out.extend_from_slice(&bytes[kept..]);
        Cleaned {
            // A place starts and ends between letters, so this loses nothing.
            text: String::from_utf8_lossy(&out).into_owned(),
            removed: found.len(),
        }
    }
}

impl Needle {
    /// The place of the value if it begins at `start`. `at` and `next` are scratch space.
    fn place(
        &self,
        text: &[u8],
        start: usize,
        at: &mut Vec<usize>,
        next: &mut Vec<usize>,
    ) -> Option<(usize, usize)> {
        // Every position that the letters so far can reach, each once. Following each way
        // by itself would take too long where many ways meet, as with many backslashes.
        at.clear();
        at.push(start);
        let mut bytes = 0;
        let mut cut = false;
        for (done, &c) in self.chars.iter().enumerate() {
            // How many bytes of the value the letters so far hold.
            let held = if self.base64.is_some() {
                done * 6 / 8
            } else {
                bytes
            };
            bytes += c.len_utf8();
            if self.base64.is_some() && done > 0 {
                // Encoded text is often broken into lines.
                for i in 0..at.len() {
                    for plus in [false, true] {
                        let after = line_break(text, at[i], plus, next);
                        if after > at[i] {
                            at.push(after);
                        }
                    }
                }
                at.sort_unstable();
                at.dedup();
            }
            next.clear();
            for &from in at.iter() {
                forms(text, from, c, next);
                if self.base64.is_some() {
                    // The second alphabet, for URLs and file names.
                    match c {
                        '+' => forms(text, from, '-', next),
                        '/' => forms(text, from, '_', next),
                        _ => {}
                    }
                }
            }
            next.sort_unstable();
            next.dedup();
            if next.is_empty() {
                // The end of the text may have cut the value off, also inside a letter
                // that is written with several signs. Which letter that was is not asked:
                // enough of the value stands there, and the text ends soon after.
                if held >= MIN_BYTES && at.iter().any(|&from| text.len() - from < NEAR_END) {
                    cut = true;
                    break;
                }
                return None;
            }
            std::mem::swap(at, next);
        }
        let end = if cut { text.len() } else { *at.last()? };
        let Some((before, after)) = self.base64 else {
            return Some((start, end));
        };
        // A shared letter and the padding may be written in any form, like the letters
        // between them.
        let start = if before {
            // A line break before the place is looked at first: its last sign may itself
            // look like a letter.
            let behind = [true, false].into_iter().find_map(|plus| {
                let line = line_break_before(text, start, plus, next);
                match letter_before(text, line, next) {
                    len if len > 0 && line < start => Some(line - len),
                    _ => None,
                }
            });
            behind.unwrap_or_else(|| start - letter_before(text, start, next))
        } else {
            start
        };
        let mut end = end;
        if after && !cut {
            // The shared letter stands directly behind the place, or behind a line break
            // and its indent. A plus sign there is tried as an indent first (`far`) and
            // as the letter itself second (`near`).
            let far = line_break(text, end, true, next);
            let near = line_break(text, end, false, next);
            // The end of the text cut the shared letter off inside its own form.
            let cut_at = |at: usize| {
                text.len() - at < NEAR_END && matches!(text[at..], [b'%' | b'\\' | b'&', ..])
            };
            let letter = [end, far]
                .into_iter()
                .map(|at| (at, one_of(text, at, LETTERS, next)))
                .find(|(at, behind)| behind > at);
            end = match letter {
                Some((_, behind)) => behind,
                None if cut_at(far) => text.len(),
                None => match one_of(text, near, LETTERS, next) {
                    behind if behind > near => behind,
                    _ if cut_at(end) || cut_at(near) => text.len(),
                    _ => end,
                },
            };
            // Padding follows only a letter that was not filled.
            for _ in 0..2 {
                end = one_of(text, end, b"=", next);
            }
        }
        Some((start, end))
    }
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// The letters of both Base64 alphabets.
const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/-_";

/// The position after a line break that begins at `at`, and after the spaces and tabs
/// that indent the next line, each in any form. `at` itself if there is none.
///
/// A plus sign is a letter of Base64, and in a form of a web page it is a space. With
/// `plus` it counts as an indent, and only behind a break written with a percent sign,
/// since only such a text can be a form.
fn line_break(text: &[u8], at: usize, plus: bool, ends: &mut Vec<usize>) -> usize {
    ends.clear();
    forms(text, at, '\n', ends);
    let Some(mut end) = ends.iter().copied().max() else {
        return at;
    };
    let plus = plus && text[at] == b'%';
    while plus || text.get(end) != Some(&b'+') {
        match one_of(text, end, b" \t", ends) {
            same if same == end => break,
            further => end = further,
        }
    }
    end
}

/// Where the line break begins that ends at `end`, together with its indent. `end` itself
/// if there is none. `plus` as in `line_break`.
fn line_break_before(text: &[u8], end: usize, plus: bool, ends: &mut Vec<usize>) -> usize {
    let mut line = end;
    while line > 0 && (plus || text[line - 1] != b'+') {
        match one_before(text, line, b" \t", 11, ends) {
            0 => break,
            len => line -= len,
        }
    }
    // A carriage return and a line feed, each in its longest form, take 22 bytes.
    match one_before(text, line, b"\n", 22, ends) {
        0 => end,
        len if plus && text[line - len] != b'%' => end,
        len => line - len,
    }
}

/// How many bytes one of `letters` takes that ends at `end`, in its longest form of at most
/// `longest` bytes. Zero if there is none.
fn one_before(
    text: &[u8],
    end: usize,
    letters: &[u8],
    longest: usize,
    ends: &mut Vec<usize>,
) -> usize {
    (1..=longest.min(end))
        .rev()
        .find(|&len| {
            ends.clear();
            for &letter in letters {
                forms(text, end - len, letter.into(), ends);
            }
            ends.contains(&end)
        })
        .unwrap_or(0)
}

/// Where one of `letters` ends if it begins at `at` in any form, the longest one. `at`
/// itself if there is none.
fn one_of(text: &[u8], at: usize, letters: &[u8], ends: &mut Vec<usize>) -> usize {
    ends.clear();
    for &letter in letters {
        forms(text, at, letter.into(), ends);
    }
    ends.iter().copied().max().unwrap_or(at)
}

/// How many bytes the Base64 letter takes that ends at `end`, in its longest form. Zero if
/// there is none.
fn letter_before(text: &[u8], end: usize, ends: &mut Vec<usize>) -> usize {
    // No form of one ASCII letter is longer than a numbered entity of eleven bytes.
    one_before(text, end, LETTERS, 11, ends)
}

/// Base64 in the standard alphabet, without padding.
fn base64(data: &[u8]) -> Vec<char> {
    let mut letters = vec![];
    for group in data.chunks(3) {
        let bits = group.iter().enumerate().fold(0u32, |bits, (i, &byte)| {
            bits | u32::from(byte) << (16 - 8 * i)
        });
        for i in 0..=group.len() {
            letters.push(char::from(ALPHABET[(bits >> (18 - 6 * i)) as usize & 63]));
        }
    }
    letters
}

/// Every position at which one letter of a value can end if it begins at `at`: as written,
/// as in a URL or a form, or as in a JSON string. An encoder may encode any letter, so each
/// letter is tried in each form.
fn forms(text: &[u8], at: usize, c: char, ends: &mut Vec<usize>) {
    form(text, at, c, ends);
    if c == '\n' {
        // A line break may be written with a carriage return before it, each in any form.
        let mut returns = vec![];
        form(text, at, '\r', &mut returns);
        for after in returns {
            form(text, after, '\n', ends);
        }
    }
}

fn form(text: &[u8], at: usize, c: char, ends: &mut Vec<usize>) {
    let rest = &text[at..];
    let mut buf = [0u8; 4];
    let plain = c.encode_utf8(&mut buf).as_bytes();
    if rest.starts_with(plain) {
        ends.push(at + plain.len());
    }
    // URL: every byte of the letter as a percent sign and two hex digits.
    let mut end = 0;
    if plain.iter().all(|&byte| {
        let ok =
            rest.get(end) == Some(&b'%') && hex(rest.get(end + 1..end + 3)) == Some(byte.into());
        end += 3;
        ok
    }) {
        ends.push(at + end);
    }
    if c == ' ' && rest.first() == Some(&b'+') {
        ends.push(at + 1);
    }
    // JSON: a short escape, or each UTF-16 unit as \u and four hex digits.
    let short = match c {
        '\u{8}' => Some(b'b'),
        '\u{c}' => Some(b'f'),
        '\n' => Some(b'n'),
        '\r' => Some(b'r'),
        '\t' => Some(b't'),
        // Not JSON: Rust, Python, Go and C write these in an error.
        '\0' => Some(b'0'),
        '\u{7}' => Some(b'a'),
        '\u{b}' => Some(b'v'),
        _ => None,
    };
    if short.is_some_and(|s| rest.starts_with(&[b'\\', s])) {
        ends.push(at + 2);
    }
    // A backslash before a sign: JSON, an error message, a pattern or a shell.
    if (c.is_ascii_punctuation() || c == ' ') && rest.starts_with(&[b'\\', c as u8]) {
        ends.push(at + 2);
    }
    let code = u32::from(c);
    if rest.starts_with(br"\x") && code < 256 && hex(rest.get(2..4)) == Some(code) {
        ends.push(at + 4);
    }
    let mut end = 0;
    if plain.iter().all(|&byte| {
        let ok = rest.get(end..end + 2) == Some(br"\x")
            && hex(rest.get(end + 2..end + 4)) == Some(byte.into());
        end += 4;
        ok
    }) {
        ends.push(at + end);
    }
    if rest.starts_with(br"\U") && hex(rest.get(2..10)) == Some(code) {
        ends.push(at + 10);
    }
    if rest.starts_with(br"\u{")
        && let Some(close) = rest.iter().take(10).position(|&b| b == b'}')
        && close > 3
        && hex(rest.get(3..close)) == Some(code)
    {
        ends.push(at + close + 1);
    }
    // HTML and XML, as in a report of tests.
    let entity: &[u8] = match c {
        '&' => b"&amp;",
        '<' => b"&lt;",
        '>' => b"&gt;",
        '"' => b"&quot;",
        '\'' => b"&apos;",
        _ => b"&#",
    };
    if entity.len() > 2 && rest.starts_with(entity) {
        ends.push(at + entity.len());
    }
    if rest.starts_with(b"&#")
        && let Some(close) = rest.iter().take(11).position(|&b| b == b';')
    {
        let number = match &rest[2..close] {
            [] | [b'x' | b'X'] => None,
            [b'x' | b'X', digits @ ..] => hex(Some(digits)),
            digits => digits
                .iter()
                .try_fold(0u32, |n, &d| Some(n * 10 + char::from(d).to_digit(10)?)),
        };
        if number == Some(code) {
            ends.push(at + close + 1);
        }
    }
    let mut end = 0;
    if c.encode_utf16(&mut [0u16; 2]).iter().all(|&unit| {
        let ok = rest.get(end..end + 2) == Some(br"\u")
            && hex(rest.get(end + 2..end + 6)) == Some(unit.into());
        end += 6;
        ok
    }) {
        ends.push(at + end);
    }
}

/// The number that hex digits spell, in upper or lower case.
fn hex(digits: Option<&[u8]>) -> Option<u32> {
    digits?
        .iter()
        .try_fold(0, |n, &d| Some(n * 16 + char::from(d).to_digit(16)?))
}
