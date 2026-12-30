//! Everything the store writes goes through here, and so does the patch of a review, so that
//! a test can cut the power. See ADR 0005.
use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

/// Only what was flushed is certain to survive a power cut.
/// No operation has a default, so the test version cannot miss a new one.
pub(super) trait Disk: Send + Sync {
    /// Makes a new folder that only its owner can enter.
    fn make_dir(&self, dir: &Path) -> io::Result<()>;
    /// Writes a new private file next to the place where it will be needed.
    fn write(&self, dir: &Path, bytes: &[u8]) -> io::Result<NamedTempFile>;
    /// Gives the file its final name and replaces what had this name before, in one step.
    fn replace(&self, file: NamedTempFile, name: &Path) -> io::Result<()>;
    /// Makes the content of a file, or the names in a folder, survive a power cut.
    fn flush(&self, file: &File) -> io::Result<()>;
}
/// The real disk.
pub(super) struct Linux;
impl Disk for Linux {
    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        fs::DirBuilder::new().mode(0o700).create(dir)
    }
    fn write(&self, dir: &Path, bytes: &[u8]) -> io::Result<NamedTempFile> {
        let mut file = NamedTempFile::new_in(dir)?;
        file.write_all(bytes)?;
        Ok(file)
    }
    fn replace(&self, file: NamedTempFile, name: &Path) -> io::Result<()> {
        file.persist(name).map(drop).map_err(|e| e.error)
    }
    fn flush(&self, file: &File) -> io::Result<()> {
        file.sync_all()
    }
}
/// The folder around a path that may be a bare name.
pub(super) fn parent(path: &Path) -> io::Result<&Path> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    Ok(if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    })
}
/// Makes a private folder whose name survives a power cut.
pub(super) fn private_dir(disk: &dyn Disk, dir: &Path) -> io::Result<()> {
    let parent = File::open(parent(dir)?)?;
    disk.make_dir(dir)?;
    disk.flush(&parent)
}
/// A file whose content and name survive a power cut. Only [`save`] makes one, so code that
/// takes a `Saved` cannot run before the last flush.
pub struct Saved(PathBuf);
impl Saved {
    pub fn path(&self) -> &Path {
        &self.0
    }
}
/// Saves a whole file in an open folder. A power cut leaves the file before or this one.
pub(super) fn save(
    disk: &dyn Disk,
    dir: &Path,
    open: &File,
    name: &str,
    bytes: &[u8],
) -> io::Result<Saved> {
    // Only the names directly in this folder are flushed.
    if Path::new(name).file_name() != Some(name.as_ref()) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let path = dir.join(name);
    let staged = disk.write(dir, bytes)?;
    disk.flush(staged.as_file())?;
    disk.replace(staged, &path)?;
    disk.flush(open)?;
    Ok(Saved(path))
}
/// Makes a private folder with one file in it. Both survive a power cut.
pub(super) fn session(disk: &dyn Disk, dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    private_dir(disk, dir)?;
    save(disk, dir, &File::open(dir)?, name, bytes).map(drop)
}
