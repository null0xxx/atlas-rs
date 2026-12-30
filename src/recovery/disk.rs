//! Everything the store writes goes through here, so that a test can cut the power.
//! The order of the calls belongs to the store. See ADR 0005.
use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::Path,
};
use tempfile::NamedTempFile;

/// Nothing but `flush` survives a power cut for certain.
pub(super) trait Disk: Send + Sync {
    /// Makes a new folder that only its owner can enter.
    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        fs::DirBuilder::new().mode(0o700).create(dir)
    }
    /// Writes a new private file next to the place where it will be needed.
    fn write(&self, dir: &Path, bytes: &[u8]) -> io::Result<NamedTempFile> {
        let mut file = NamedTempFile::new_in(dir)?;
        file.write_all(bytes)?;
        Ok(file)
    }
    /// Gives the file its final name and replaces what had this name before, in one step.
    fn replace(&self, file: NamedTempFile, name: &Path) -> io::Result<()> {
        file.persist(name).map(drop).map_err(|e| e.error)
    }
    /// Makes the content of a file, or the names in a folder, survive a power cut.
    fn flush(&self, file: &File) -> io::Result<()> {
        file.sync_all()
    }
}
/// The real disk.
pub(super) struct Linux;
impl Disk for Linux {}

/// Makes a private folder whose name survives a power cut.
pub(super) fn private_dir(disk: &dyn Disk, dir: &Path) -> io::Result<()> {
    let parent = dir.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let parent = File::open(if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    })?;
    disk.make_dir(dir)?;
    disk.flush(&parent)
}
