//! Known secret values are removed from a text before it reaches a model (rule 25, R2).
//!
//! Pure code. It takes the values and a text, and gives the text back without them. Which
//! files hold secrets and how a file is split into values is decided elsewhere.
//!
//! This lowers the risk and does not exclude it. See `remove` for what is not found.

/// A shorter value cannot be told from ordinary text, and its Base64 form is only a few
/// letters. The caller must then withhold the whole output.
pub const MIN_BYTES: usize = 6;
/// Stands where a value was. It is not a form of any value, so it never completes one.
pub const MARK: &str = "[removed]";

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
            if value.len() < MIN_BYTES {
                short.push(at);
                continue;
            }
            needles.push(Needle {
                chars: value.chars().collect(),
                base64: None,
            });
            // Inside a longer encoded text the value begins at one of three byte positions,
            // and each gives other letters. Only letters that the value alone fills are
            // searched for. A letter shared with a neighbour is removed with the place.
            for shift in 0..3 {
                let mut data = vec![0; shift];
                data.extend_from_slice(value.as_bytes());
                let letters = base64(&data);
                let filled = data.len() * 8 / 6;
                needles.push(Needle {
                    chars: letters[[0, 2, 3][shift]..filled].to_vec(),
                    base64: Some((shift != 0, filled < letters.len())),
                });
            }
        }
        if short.is_empty() {
            Ok(Self { needles })
        } else {
            Err(TooShort(short))
        }
    }

    /// Replace every place where a value stands by `MARK`: as written, in its JSON, URL and
    /// Base64 forms, and as Python or Rust write a text down in an error.
    ///
    /// Not found: a value split over two texts or wrapped over several lines, as Base64 is
    /// in a PEM file, a value encoded twice, in other upper and lower case, as hex digits,
    /// compressed or encrypted. So pass each text whole, never in pieces.
    pub fn remove(&self, text: &str) -> Cleaned {
        let bytes = text.as_bytes();
        let (mut at, mut next) = (vec![], vec![]);
        let mut places: Vec<(usize, usize)> = vec![];
        for start in 0..bytes.len() {
            for needle in &self.needles {
                places.extend(needle.place(bytes, start, &mut at, &mut next));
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
        for &c in &self.chars {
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
            std::mem::swap(at, next);
            if at.is_empty() {
                return None;
            }
        }
        let end = *at.last()?;
        let Some((before, after)) = self.base64 else {
            return Some((start, end));
        };
        let start = if before {
            start - letter_before(&text[..start])
        } else {
            start
        };
        let mut end = end;
        if after {
            end += letter_after(&text[end..]);
            // Padding follows only a letter that was not filled.
            for _ in 0..2 {
                end += match &text[end..] {
                    [b'=', ..] => 1,
                    [b'%', b'3', b'D' | b'd', ..] => 3,
                    _ => 0,
                };
            }
        }
        Some((start, end))
    }
}

/// How many bytes one Base64 letter takes at the start of `text`, written plainly or as a
/// URL or JSON writes a plus sign or a slash. Zero if there is none.
fn letter_after(text: &[u8]) -> usize {
    match text {
        [b'\\', b'/', ..] => 2,
        [b'%', b'2', b'B' | b'b' | b'F' | b'f', ..] => 3,
        [c, ..] if is_letter(*c) => 1,
        _ => 0,
    }
}

/// The same at the end of `text`.
fn letter_before(text: &[u8]) -> usize {
    match text {
        [.., b'\\', b'/'] => 2,
        [.., b'%', b'2', b'B' | b'b' | b'F' | b'f'] => 3,
        [.., c] if is_letter(*c) => 1,
        _ => 0,
    }
}

fn is_letter(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"+/-_".contains(&c)
}

/// Base64 in the standard alphabet, without padding.
fn base64(data: &[u8]) -> Vec<char> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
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
        '"' => Some(b'"'),
        '\\' => Some(b'\\'),
        '/' => Some(b'/'),
        '\u{8}' => Some(b'b'),
        '\u{c}' => Some(b'f'),
        '\n' => Some(b'n'),
        '\r' => Some(b'r'),
        '\t' => Some(b't'),
        _ => None,
    };
    if short.is_some_and(|s| rest.starts_with(&[b'\\', s])) {
        ends.push(at + 2);
    }
    // An error message often shows a text the way Python or Rust writes it down.
    if c == '\'' && rest.starts_with(br"\'") {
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
    if let Some(close) = rest.iter().take(10).position(|&b| b == b'}')
        && rest.starts_with(br"\u{")
        && close > 3
        && hex(rest.get(3..close)) == Some(code)
    {
        ends.push(at + close + 1);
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
