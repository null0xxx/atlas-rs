//! Pure, in-memory C2 and C3 decisions. Nothing here reads files, runs
//! processes, calls models, reads the network or environment, or writes to
//! disk; every input is a value supplied by the caller and the result is
//! deterministic and side-effect free.
//!
//! C2 decides what a written file does to the checks that ran with it.
//! Detecting writes, listing profile caches, approval presentation and
//! runner wiring are outside this module. A replaced part that an existing
//! fixture brings is treated like any other replaced part, and the project's
//! normal test build, with the features it turns on, is not a replaced part.
//! Failures following D8 are outside this pure part.
//!
//! C3 identities use opaque strings. A result is used only within its own
//! run; after a crash the recorded results of the same run, candidate,
//! contract and environment count, and no pass from another run is reused.
//! Failures following D8 are outside this pure part.

use std::collections::BTreeMap;

/// Which side of a run wrote a new file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The original project tree, before the candidate change.
    Original,
    /// The candidate change built by the coder.
    Candidate,
}

/// A file that a command wrote, classified for C2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrittenFile {
    /// A cache or build product that the profile knows and Git does not
    /// track.
    KnownCacheOrBuildProduct,
    /// A file that is handed over, such as a bundle or generated
    /// documentation, with whether the example names it with `read` as
    /// stored data.
    HandedOver {
        /// True when the example names the file with `read` as stored data.
        read_by_example: bool,
    },
    /// Another new file, with the side that wrote it and whether the
    /// approval names it.
    NewFile {
        /// The side of the run on which the new file was written.
        side: Side,
        /// True when the approval names the file as a replaced part.
        named_in_approval: bool,
    },
}

/// What a written file does to the check that ran with it, under C2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteEffect {
    /// The write has no effect on the check.
    None,
    /// A pass does not count, so the check is missing; a failure still
    /// counts; the report names the file.
    PassDoesNotCount,
    /// The write is allowed for the example that reads the file as stored
    /// data.
    AllowedForExample,
    /// The approval names the file as a replaced part; criteria depending on
    /// it are unverified; the report names the file.
    NamedReplacedPart,
    /// The checks that ran with the file are missing; the report names the
    /// file.
    ChecksMissing,
}

impl WriteEffect {
    /// Whether a pass of the check counts.
    pub fn pass_counts(self) -> bool {
        match self {
            Self::None | Self::AllowedForExample | Self::NamedReplacedPart => true,
            Self::PassDoesNotCount | Self::ChecksMissing => false,
        }
    }

    /// Whether a failure of the check counts.
    pub fn failure_counts(self) -> bool {
        match self {
            Self::None
            | Self::PassDoesNotCount
            | Self::AllowedForExample
            | Self::NamedReplacedPart => true,
            Self::ChecksMissing => false,
        }
    }

    /// Whether the check is missing because of the write.
    pub fn check_missing(self) -> bool {
        match self {
            Self::PassDoesNotCount | Self::ChecksMissing => true,
            Self::None | Self::AllowedForExample | Self::NamedReplacedPart => false,
        }
    }

    /// Whether the report names the written file.
    pub fn names_file(self) -> bool {
        match self {
            Self::PassDoesNotCount | Self::NamedReplacedPart | Self::ChecksMissing => true,
            Self::None | Self::AllowedForExample => false,
        }
    }

    /// Whether the written file is a replaced part named in approval.
    pub fn replaced_part(self) -> bool {
        matches!(self, Self::NamedReplacedPart)
    }
}

/// Decides what a written file does to a check under C2. This is a pure,
/// in-memory decision: the caller supplies the classification. A replaced
/// part that an existing fixture brings is treated like any other, and the
/// project's normal test build with its enabled features is not a replaced
/// part. Failures following D8 are outside this pure part.
pub fn decide_write(written: &WrittenFile) -> WriteEffect {
    match written {
        WrittenFile::KnownCacheOrBuildProduct => WriteEffect::None,
        WrittenFile::HandedOver {
            read_by_example: false,
        } => WriteEffect::PassDoesNotCount,
        WrittenFile::HandedOver {
            read_by_example: true,
        } => WriteEffect::AllowedForExample,
        WrittenFile::NewFile {
            side: Side::Original,
            ..
        } => WriteEffect::NamedReplacedPart,
        WrittenFile::NewFile {
            side: Side::Candidate,
            named_in_approval: true,
        } => WriteEffect::NamedReplacedPart,
        WrittenFile::NewFile {
            side: Side::Candidate,
            named_in_approval: false,
        } => WriteEffect::ChecksMissing,
    }
}

/// What a file written only by an example test does to a run passed by E5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExampleWriteEffect {
    /// The write has no effect.
    None,
    /// The run does not count and leaves the criterion unverified, also on
    /// the original, where the run goes on as in E14.
    RunDoesNotCount,
}

/// Decides the effect of a file written only by an example test, seen after
/// approval. The caller states whether the profile knows the file as a
/// cache, build product or temporary file that Git does not track; this
/// function does no profile detection and is pure and in-memory. Any other
/// such file makes a run passed by E5 not count and leaves the criterion
/// unverified, also on the original, where the run goes on as in E14;
/// everything else counts as in E5.
pub fn decide_example_write(known_cache_build_or_temporary: bool) -> ExampleWriteEffect {
    if known_cache_build_or_temporary {
        ExampleWriteEffect::None
    } else {
        ExampleWriteEffect::RunDoesNotCount
    }
}

/// The fixed environment that is part of the identity of every result under
/// C3: locale, time zone and the list of variables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    /// The fixed locale identifier.
    pub locale: String,
    /// The fixed time zone identifier.
    pub time_zone: String,
    /// The fixed variable names and values.
    pub variables: BTreeMap<String, String>,
}

/// The identity of a result under C3, built from opaque string
/// identifiers and an environment. It is a pure, in-memory value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultIdentity {
    /// The opaque identifier of the run.
    pub run: String,
    /// The opaque identifier of the candidate.
    pub candidate: String,
    /// The opaque identifier of the contract.
    pub contract: String,
    /// The fixed environment of the result.
    pub environment: Environment,
}

/// Whether a recorded result may be reused for the current identity under
/// C3. It counts exactly when run, candidate, contract and environment are
/// all equal; environment equality compares locale, time zone, variable
/// names and variable values, independent of map insertion order. A result
/// is used only within its own run; after a crash the recorded results of the
/// same run, candidate, contract and environment count, and no pass from
/// another run is reused. Failures following D8 are outside this pure part.
pub fn result_counts(recorded: &ResultIdentity, current: &ResultIdentity) -> bool {
    recorded == current
}
