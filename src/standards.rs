//! The project's own standards for the quality critic, collected without a model.
//!
//! This module is pure and standalone. It takes only a project root, never sees the
//! request, and is not connected to the critic runner yet. Every path is opened
//! relative to the root with `openat2` confined beneath it and without symlinks, and
//! every source is read with the same 32 KiB per-file cap. The total returned text is
//! capped at [`MAX_TOTAL_BYTES`] in deterministic processing order: fixed candidates
//! first, then sorted `docs/standards/*.md` files. Output sources and skipped entries
//! are sorted by their repo-relative path.
//!
//! Loss is reported, never silent. Each source carries [`Source::truncated`], and each
//! refused path appears in [`Context::skipped`] with a stable [`SkipReason`] such as
//! `symlink`, `not_regular_file`, `unreadable`, `invalid_name`, `invalid_utf8`, `binary`,
//! `not_directory` or `total_limit`. A non-UTF-8 `*.md` entry name is reported under a
//! lossy UTF-8 path with `invalid_name` rather than dropped. Missing names are not
//! reported. Each source is returned as data, not instructions.
use rustix::{
    fs::{AtFlags, CWD, Dir, FileType, Mode as OpenMode, OFlags, ResolveFlags, openat2, statat},
    io::Errno,
};
use serde::Serialize;
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

/// Maximum bytes read from each standards source.
pub const MAX_SOURCE_BYTES: usize = 32 * 1024;

/// Maximum total bytes of returned source text across all sources.
pub const MAX_TOTAL_BYTES: usize = 256 * 1024;

/// The fixed v5 standards files, relative to the project root.
pub const FIXED_CANDIDATES: [&str; 7] = [
    "CONTRIBUTING.md",
    "AGENTS.md",
    "CLAUDE.md",
    "CODING_STANDARDS.md",
    "STYLEGUIDE.md",
    "docs/standards.md",
    "docs/coding_standards.md",
];

/// Directory whose direct regular `*.md` files are collected as standards.
pub const STANDARDS_DIR: &str = "docs/standards";
const STANDARDS_PARENT: &str = "docs";
const STANDARDS_NAME: &str = "standards";

/// The precedence statement sent with every quality-critic context.
pub const RULES_WIN: &str = "The project's own rules win over the general smells.";

/// One general code smell and a short fix grounded in its meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Smell {
    pub name: &'static str,
    pub fix: &'static str,
}

/// The twelve general smells of the Fowler baseline.
///
/// The fix wording is ours, grounded in each smell's meaning; it does not claim to be
/// v5's exact text.
pub const SMELLS: [Smell; 12] = [
    Smell {
        name: "Mysterious Name",
        fix: "Rename it so the name says what it does or what it holds; if no honest name exists, reconsider the design.",
    },
    Smell {
        name: "Duplicated Code",
        fix: "Extract the shared part into one place and call it from every copy.",
    },
    Smell {
        name: "Feature Envy",
        fix: "Move the function to the module or type whose data it mostly uses.",
    },
    Smell {
        name: "Data Clumps",
        fix: "Group the values that travel together into one type and pass that whole type.",
    },
    Smell {
        name: "Primitive Obsession",
        fix: "Introduce a small type that carries the value and its rules instead of bare primitives.",
    },
    Smell {
        name: "Repeated Switches",
        fix: "Replace the repeated branching with polymorphism or one shared lookup.",
    },
    Smell {
        name: "Shotgun Surgery",
        fix: "Move one concept's behavior together so one change touches one place.",
    },
    Smell {
        name: "Divergent Change",
        fix: "Split the module so each one changes for one reason.",
    },
    Smell {
        name: "Speculative Generality",
        fix: "Remove the unused abstraction, parameters and hooks until a real need exists.",
    },
    Smell {
        name: "Message Chains",
        fix: "Hide the navigation behind one method on the object the caller already knows.",
    },
    Smell {
        name: "Middle Man",
        fix: "Remove the forwarding method or class, or make it do real work.",
    },
    Smell {
        name: "Refused Bequest",
        fix: "Push the unused inherited behavior down or replace inheritance with composition.",
    },
];

/// One collected standards file, identified by its repo-relative path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Source {
    pub path: String,
    pub text: String,
    /// Whether the source was cut at [`MAX_SOURCE_BYTES`].
    pub truncated: bool,
}

/// Why a standards source was refused or left out of the context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    Symlink,
    NotRegularFile,
    Unreadable,
    /// `docs/standards` exists but is not a directory.
    NotDirectory,
    /// A `docs/standards` entry name is not valid UTF-8; its path is reported lossily.
    InvalidName,
    InvalidUtf8,
    Binary,
    TotalLimit,
}

/// One standards source that was skipped or cut by the total limit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Skipped {
    pub path: String,
    pub reason: SkipReason,
}

/// Whether the critic sees project rules as well as the general smell baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    BaselineOnly,
    RepoPlusBaseline,
}

/// The complete data for the quality critic: no request input and no request field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Context {
    pub mode: Mode,
    pub rules_win: &'static str,
    pub smells: &'static [Smell],
    pub sources: Vec<Source>,
    pub skipped: Vec<Skipped>,
}

fn root_directory(root: &Path) -> io::Result<File> {
    Ok(openat2(
        CWD,
        root,
        OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC,
        OpenMode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?
    .into())
}

fn open_file(dir: &File, relative: &str) -> Result<File, Errno> {
    openat2(
        dir,
        relative,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW,
        OpenMode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )
    .map(Into::into)
}

fn open_directory(dir: &File, relative: &str) -> Result<File, Errno> {
    openat2(
        dir,
        relative,
        OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        OpenMode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )
    .map(Into::into)
}

/// Read at most [`MAX_SOURCE_BYTES`] + 1 bytes from `reader`, rejecting NUL bytes and
/// invalid UTF-8. The NUL scan covers the whole buffer, including the extra byte beyond the
/// cap. Returns the text and whether it was cut at the per-file cap.
fn read_text<R: Read>(reader: R) -> Result<(String, bool), SkipReason> {
    let mut bytes = Vec::new();
    let mut limited = reader.take(MAX_SOURCE_BYTES as u64 + 1);
    limited
        .read_to_end(&mut bytes)
        .map_err(|_| SkipReason::Unreadable)?;
    if bytes.contains(&0) {
        return Err(SkipReason::Binary);
    }
    let truncated = bytes.len() > MAX_SOURCE_BYTES;
    if truncated {
        bytes.truncate(MAX_SOURCE_BYTES);
    }
    match std::str::from_utf8(&bytes) {
        Ok(text) => Ok((text.to_owned(), truncated)),
        Err(error) if truncated && error.error_len().is_none() => {
            let text = std::str::from_utf8(&bytes[..error.valid_up_to()])
                .map(str::to_owned)
                .map_err(|_| SkipReason::InvalidUtf8)?;
            Ok((text, truncated))
        }
        Err(_) => Err(SkipReason::InvalidUtf8),
    }
}

/// Load one source given the remaining total budget: `Ok(None)` means the name does not
/// exist; `Err(reason)` means the name exists but was refused for that reason. This
/// function owns the total-budget decision: a source that would not fit the remaining
/// budget as a whole is refused as `total_limit`. The metadata size check is an early
/// refusal for a source already known to be too large, returning that same reason without
/// reading it; the post-read length check is the final gate. The caller guarantees
/// `remaining > 0`.
fn source(root: &File, path: &str, remaining: usize) -> Result<Option<Source>, SkipReason> {
    debug_assert!(
        remaining > 0,
        "caller checks the budget before opening a source"
    );
    let file = match open_file(root, path) {
        Ok(file) => file,
        Err(Errno::NOENT) | Err(Errno::NOTDIR) => return Ok(None),
        Err(Errno::LOOP) => return Err(SkipReason::Symlink),
        Err(_) => return Err(SkipReason::Unreadable),
    };
    let metadata = file.metadata().map_err(|_| SkipReason::Unreadable)?;
    if !metadata.is_file() {
        return Err(SkipReason::NotRegularFile);
    }
    let size = metadata.len();
    if size > remaining as u64 && size <= MAX_SOURCE_BYTES as u64 {
        return Err(SkipReason::TotalLimit);
    }
    let (text, truncated) = read_text(file)?;
    if text.len() > remaining {
        return Err(SkipReason::TotalLimit);
    }
    Ok(Some(Source {
        path: path.to_owned(),
        text,
        truncated,
    }))
}

/// Map a failure to open [`STANDARDS_DIR`] to its `skipped` reason. An absent directory
/// returns `None`; a symlink loop is a symlink and any other error is unreadable.
fn directory_open_reason(error: Errno) -> Option<SkipReason> {
    match error {
        Errno::NOENT => None,
        Errno::LOOP => Some(SkipReason::Symlink),
        _ => Some(SkipReason::Unreadable),
    }
}

/// List direct `*.md` names in [`STANDARDS_DIR`] in sorted order, recording an existing
/// directory that cannot be opened or listed in `skipped`. An absent directory is not
/// reported.
fn standards_directory_files(root: &File, skipped: &mut Vec<Skipped>) -> Vec<String> {
    let skip = |skipped: &mut Vec<Skipped>, reason| {
        skipped.push(Skipped {
            path: STANDARDS_DIR.to_owned(),
            reason,
        });
    };
    let dir = match open_directory(root, STANDARDS_DIR) {
        Ok(dir) => dir,
        Err(Errno::NOTDIR) => {
            // docs/standards is a non-directory only if its parent exists as a directory;
            // otherwise the path simply does not exist. A symlink final component also
            // lands here because OFlags::DIRECTORY takes precedence.
            let Ok(docs) = open_directory(root, STANDARDS_PARENT) else {
                return Vec::new();
            };
            let reason = match statat(&docs, STANDARDS_NAME, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(stat) if FileType::from_raw_mode(stat.st_mode as _).is_symlink() => {
                    SkipReason::Symlink
                }
                Ok(_) => SkipReason::NotDirectory,
                Err(Errno::NOENT) => return Vec::new(),
                Err(_) => SkipReason::Unreadable,
            };
            skip(skipped, reason);
            return Vec::new();
        }
        Err(error) => {
            if let Some(reason) = directory_open_reason(error) {
                skip(skipped, reason);
            }
            return Vec::new();
        }
    };
    let entries = match Dir::read_from(&dir) {
        Ok(entries) => entries,
        Err(_) => {
            skip(skipped, SkipReason::Unreadable);
            return Vec::new();
        }
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                skip(skipped, SkipReason::Unreadable);
                break;
            }
        };
        let raw = entry.file_name();
        let bytes = raw.to_bytes();
        if bytes != b"." && bytes != b".." && bytes.ends_with(b".md") {
            match raw.to_str() {
                Ok(name) => names.push(name.to_owned()),
                Err(_) => skipped.push(Skipped {
                    path: format!("{STANDARDS_DIR}/{}", String::from_utf8_lossy(bytes)),
                    reason: SkipReason::InvalidName,
                }),
            }
        }
    }
    names.sort();
    names
        .into_iter()
        .map(|name| format!("{STANDARDS_DIR}/{name}"))
        .collect()
}

fn add_source(
    root: &File,
    path: &str,
    total: &mut usize,
    sources: &mut Vec<Source>,
    skipped: &mut Vec<Skipped>,
) {
    if *total >= MAX_TOTAL_BYTES {
        skipped.push(Skipped {
            path: path.to_owned(),
            reason: SkipReason::TotalLimit,
        });
        return;
    }
    let remaining = MAX_TOTAL_BYTES - *total;
    match source(root, path, remaining) {
        Ok(Some(found)) => {
            *total += found.text.len();
            sources.push(found);
        }
        Ok(None) => {}
        Err(reason) => skipped.push(Skipped {
            path: path.to_owned(),
            reason,
        }),
    }
}

/// Collect the project's own standards for the quality critic.
///
/// The caller must pass the original project, not the candidate: otherwise a coder could
/// change AGENTS.md and so change the rules it is judged by.
///
/// There is no request parameter or field. Fixed candidates and direct regular `*.md`
/// files in [`STANDARDS_DIR`] are processed in deterministic order (fixed candidates
/// first, then sorted directory entries) and returned sorted by path. Each source is
/// capped at [`MAX_SOURCE_BYTES`] and marked [`Source::truncated`] when cut; the sum of
/// returned text is capped at [`MAX_TOTAL_BYTES`], with a source that would overflow
/// reported in [`Context::skipped`] as `total_limit`. Symlinked, non-regular,
/// unreadable, binary or invalid UTF-8 sources are reported in `skipped` with their
/// path and reason, as are non-UTF-8 `*.md` entry names under a lossy UTF-8 path with
/// `invalid_name`; missing names are not. A project without collected standards still
/// yields [`Mode::BaselineOnly`] with the twelve general smells. An absent or
/// non-directory root is refused.
pub fn collect(root: &Path) -> Result<Context, String> {
    let root = root_directory(root).map_err(|error| error.to_string())?;
    let mut sources = Vec::new();
    let mut skipped = Vec::new();
    let mut total = 0usize;
    for path in FIXED_CANDIDATES {
        add_source(&root, path, &mut total, &mut sources, &mut skipped);
    }
    for path in standards_directory_files(&root, &mut skipped) {
        add_source(&root, &path, &mut total, &mut sources, &mut skipped);
    }
    sources.sort_by(|a, b| a.path.cmp(&b.path));
    skipped.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.reason.cmp(&b.reason)));
    let mode = if sources.is_empty() {
        Mode::BaselineOnly
    } else {
        Mode::RepoPlusBaseline
    };
    Ok(Context {
        mode,
        rules_win: RULES_WIN,
        smells: &SMELLS,
        sources,
        skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_SOURCE_BYTES, STANDARDS_DIR, STANDARDS_NAME, STANDARDS_PARENT, SkipReason,
        directory_open_reason, read_text,
    };
    use rustix::io::Errno;
    use std::{
        cell::Cell,
        io::{self, Read},
        rc::Rc,
    };

    struct CountingReader {
        data: Vec<u8>,
        pos: usize,
        read: Rc<Cell<usize>>,
    }

    impl Read for CountingReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let remaining = &self.data[self.pos..];
            let count = remaining.len().min(buf.len());
            buf[..count].copy_from_slice(&remaining[..count]);
            self.pos += count;
            self.read.set(self.read.get() + count);
            Ok(count)
        }
    }

    /// Pass shows: read_text reads at most MAX_SOURCE_BYTES + 1 bytes from an oversized
    /// source, marks it truncated, and returns exactly the cap.
    /// Planted fault: an unbounded read_to_end followed by truncation; the counting reader
    /// would observe the whole source read and this test would fail.
    #[test]
    fn read_text_reads_at_most_cap_plus_one_bytes() {
        let count = Rc::new(Cell::new(0));
        let reader = CountingReader {
            data: vec![b'a'; MAX_SOURCE_BYTES + 4096],
            pos: 0,
            read: Rc::clone(&count),
        };
        let (text, truncated) = read_text(reader).unwrap();
        assert!(truncated);
        assert_eq!(text.len(), MAX_SOURCE_BYTES);
        assert_eq!(count.get(), MAX_SOURCE_BYTES + 1);
    }

    /// Pass shows: the public STANDARDS_DIR equals the parent and name constants used to
    /// inspect its NOTDIR branch, so the two cannot name different paths.
    /// Planted fault: changing one constant so the parent/name check inspects a different
    /// directory than the one that is opened and reported.
    #[test]
    fn standards_dir_matches_parent_and_name() {
        assert_eq!(
            STANDARDS_DIR,
            format!("{STANDARDS_PARENT}/{STANDARDS_NAME}")
        );
        assert_eq!(STANDARDS_DIR, "docs/standards");
    }

    /// Pass shows: directory-open errors map to a missing directory for ENOENT, symlink for
    /// a loop, and unreadable for every other failure such as EACCES.
    /// Planted fault: reporting an absent docs/standards as skipped, or mislabelling a
    /// permission failure so the caller cannot tell why the directory was left out.
    #[test]
    fn directory_open_error_maps_to_skip_reason() {
        assert_eq!(directory_open_reason(Errno::NOENT), None);
        assert_eq!(
            directory_open_reason(Errno::LOOP),
            Some(SkipReason::Symlink)
        );
        assert_eq!(
            directory_open_reason(Errno::ACCESS),
            Some(SkipReason::Unreadable)
        );
        assert_eq!(
            directory_open_reason(Errno::IO),
            Some(SkipReason::Unreadable)
        );
    }

    /// Pass shows: an exact-cap source or a shorter source reads only its own bytes and is
    /// not marked truncated.
    /// Planted fault: an off-by-one cap that marks an exact-cap source truncated or reads
    /// past the exact cap.
    #[test]
    fn read_text_reads_exact_and_short_sources_without_truncation() {
        for len in [0usize, 17, MAX_SOURCE_BYTES] {
            let count = Rc::new(Cell::new(0));
            let reader = CountingReader {
                data: vec![b'b'; len],
                pos: 0,
                read: Rc::clone(&count),
            };
            let (text, truncated) = read_text(reader).unwrap();
            assert!(!truncated, "len {len}");
            assert_eq!(text.len(), len);
            assert_eq!(count.get(), len);
        }
    }
}
