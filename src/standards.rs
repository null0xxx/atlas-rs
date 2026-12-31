//! The project's own standards for the quality critic, collected without a model.
//!
//! This module is pure and standalone. It takes only a project root, never sees the
//! request, and is not connected to the critic runner yet. Every path is opened
//! relative to the root with `openat2` confined beneath it and without symlinks, and
//! every source is read with the same 32 KiB per-file cap. Each source is returned as
//! data, not instructions.
use rustix::fs::{CWD, Dir, Mode as OpenMode, OFlags, ResolveFlags, openat2};
use serde::Serialize;
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

/// Maximum bytes read from each standards source.
pub const MAX_SOURCE_BYTES: usize = 32 * 1024;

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

fn open_file(dir: &File, relative: &str) -> io::Result<File> {
    Ok(openat2(
        dir,
        relative,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW,
        OpenMode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )?
    .into())
}

fn open_directory(dir: &File, relative: &str) -> io::Result<File> {
    Ok(openat2(
        dir,
        relative,
        OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        OpenMode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )?
    .into())
}

fn read_text(file: File) -> io::Result<String> {
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    let mut bytes = Vec::new();
    let mut limited = file.take(MAX_SOURCE_BYTES as u64 + 1);
    limited.read_to_end(&mut bytes)?;
    let truncated = bytes.len() > MAX_SOURCE_BYTES;
    if truncated {
        bytes.truncate(MAX_SOURCE_BYTES);
    }
    if bytes.contains(&0) {
        return Err(io::Error::other("binary source"));
    }
    match std::str::from_utf8(&bytes) {
        Ok(text) => Ok(text.to_owned()),
        Err(error) if truncated && error.error_len().is_none() => {
            std::str::from_utf8(&bytes[..error.valid_up_to()])
                .map(str::to_owned)
                .map_err(|_| io::Error::other("source encoding"))
        }
        Err(_) => Err(io::Error::other("source encoding")),
    }
}

fn source(root: &File, path: &str) -> Option<Source> {
    let file = open_file(root, path).ok()?;
    let text = read_text(file).ok()?;
    Some(Source {
        path: path.to_owned(),
        text,
    })
}

fn standards_directory_files(root: &File) -> Vec<String> {
    let Ok(dir) = open_directory(root, STANDARDS_DIR) else {
        return Vec::new();
    };
    let Ok(entries) = Dir::read_from(&dir) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            break;
        };
        let Ok(name) = entry.file_name().to_str() else {
            continue;
        };
        if name != "." && name != ".." && name.ends_with(".md") {
            names.push(name.to_owned());
        }
    }
    names.sort();
    names
        .into_iter()
        .map(|name| format!("{STANDARDS_DIR}/{name}"))
        .collect()
}

/// Collect the project's own standards for the quality critic.
///
/// There is no request parameter or field. Fixed candidates and direct regular `*.md`
/// files in [`STANDARDS_DIR`] are returned in deterministic path order, each capped at
/// [`MAX_SOURCE_BYTES`]. Missing, unreadable, non-regular and symlinked entries are
/// skipped; a project without standards still yields [`Mode::BaselineOnly`] with the
/// twelve general smells. An absent or non-directory root is refused.
pub fn collect(root: &Path) -> Result<Context, String> {
    let root = root_directory(root).map_err(|error| error.to_string())?;
    let mut sources = Vec::new();
    for path in FIXED_CANDIDATES {
        if let Some(found) = source(&root, path) {
            sources.push(found);
        }
    }
    for path in standards_directory_files(&root) {
        if let Some(found) = source(&root, &path) {
            sources.push(found);
        }
    }
    sources.sort_by(|a, b| a.path.cmp(&b.path));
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
    })
}
