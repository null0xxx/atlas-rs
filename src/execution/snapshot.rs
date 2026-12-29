use crate::Id;
use rustix::fs::{CWD, Dir, Mode, OFlags, ResolveFlags, openat2};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    time::Duration,
};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 12000;
const SKIP: [&str; 7] = [
    ".git",
    ".atlas",
    ".lenrek",
    "target",
    "__pycache__",
    ".venv",
    "node_modules",
];
/// Earlier versions used a six-character random suffix, so their copies never match.
const PREFIX: &str = "atlas-rs-snapshot";
/// A private copy. The lock marks it as in use until its process exits.
pub struct Private {
    dir: tempfile::TempDir,
    _lock: File,
}
impl Private {
    pub fn path(&self) -> &Path {
        self.dir.path()
    }
}
/// Remove copies abandoned by a killed process. Skip anything locked, recent or
/// not created by this scheme. Cleanup is best effort and never blocks a run.
pub(crate) fn sweep(base: &Path, age: Duration) -> usize {
    let mut removed = 0;
    let Ok(items) = fs::read_dir(base) else {
        return 0;
    };
    for item in items.flatten() {
        if !item.file_name().to_string_lossy().starts_with(PREFIX) {
            continue;
        }
        let path = item.path();
        let Ok(lock) = rustix::fs::open(
            &path,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        ) else {
            continue;
        };
        let lock = File::from(lock);
        let abandoned = lock.metadata().is_ok_and(|m| {
            m.uid() == rustix::process::getuid().as_raw()
                && m.modified()
                    .is_ok_and(|t| t.elapsed().is_ok_and(|e| e >= age))
        }) && lock.try_lock().is_ok();
        if abandoned && fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}
pub(crate) struct Snapshot {
    pub dir: Private,
    pub tree: Id,
}
struct CopyState {
    remaining: u64,
    entries: usize,
    hash: Sha256,
    links: Vec<(std::path::PathBuf, String)>,
}
fn err() -> io::Error {
    io::Error::other("unsupported, unstable or oversized source")
}
fn stamp(m: &fs::Metadata) -> (u64, u64, u64, i64, i64) {
    (m.dev(), m.ino(), m.len(), m.ctime(), m.ctime_nsec())
}
impl CopyState {
    fn copy(&mut self, src: File, dst: &Path, depth: usize) -> io::Result<()> {
        let before = src.metadata()?;
        if !before.is_dir() || depth > 40 {
            return Err(err());
        }
        let mut names = Vec::new();
        for item in Dir::read_from(&src)? {
            let item = item?;
            let name = item.file_name().to_str().map_err(|_| err())?;
            if name == "." || name == ".." || SKIP.contains(&name) {
                continue;
            }
            if self.entries == 0 || name.starts_with(".env") || name.chars().any(char::is_control) {
                return Err(err());
            }
            self.entries -= 1;
            names.push(name.to_owned());
        }
        names.sort();
        for name in names {
            let dest = dst.join(&name);
            self.hash.update((name.len() as u64).to_be_bytes());
            self.hash.update(name.as_bytes());
            let mut f = match openat2(
                &src,
                name.as_str(),
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
                ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
            ) {
                Ok(fd) => File::from(fd),
                Err(rustix::io::Errno::LOOP) => {
                    let target = rustix::fs::readlinkat(&src, name.as_str(), Vec::new())?
                        .into_string()
                        .map_err(|_| err())?;
                    if Path::new(&target).is_absolute() || target.len() > 1024 {
                        return Err(err());
                    }
                    self.hash.update(b"L");
                    self.hash.update((target.len() as u64).to_be_bytes());
                    self.hash.update(target.as_bytes());
                    self.links.push((dest, target));
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            let meta = f.metadata()?;
            if meta.is_dir() {
                self.hash.update(b"D");
                fs::create_dir(&dest)?;
                self.copy(f, &dest, depth + 1)?;
                self.hash.update(b"E");
            } else {
                if !meta.is_file() || meta.nlink() != 1 || meta.len() > self.remaining {
                    return Err(err());
                }
                self.hash.update(b"F");
                self.hash.update(meta.len().to_be_bytes());
                let mut out = File::create_new(dest)?;
                let mut left = meta.len();
                let mut buf = [0u8; 8192];
                loop {
                    let n = f.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    left = left.checked_sub(n as u64).ok_or_else(err)?;
                    out.write_all(&buf[..n])?;
                    self.hash.update(&buf[..n]);
                }
                if left != 0 || stamp(&meta) != stamp(&f.metadata()?) {
                    return Err(err());
                }
                self.remaining -= meta.len()
            }
        }
        if stamp(&before) != stamp(&src.metadata()?) {
            return Err(err());
        }
        Ok(())
    }
}
pub(crate) fn take(path: &Path) -> io::Result<Snapshot> {
    let source = File::from(openat2(
        CWD,
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?);
    let dir = tempfile::Builder::new()
        .prefix(PREFIX)
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in("/tmp")?;
    let lock = File::open(dir.path())?;
    lock.try_lock().map_err(|_| err())?;
    if dir.path().starts_with(path.canonicalize()?) {
        return Err(err());
    }
    let mut state = CopyState {
        remaining: MAX_BYTES,
        entries: MAX_ENTRIES,
        hash: Sha256::new(),
        links: vec![],
    };
    state.hash.update(b"atlas-regular-snapshot/v1\0");
    state.copy(source, dir.path(), 0)?;
    // Resolve against the completed private copy only, never against the source.
    let root = File::open(dir.path())?;
    for (dest, target) in state.links {
        let rel = dest
            .parent()
            .ok_or_else(err)?
            .strip_prefix(dir.path())
            .map_err(|_| err())?
            .join(&target);
        let file = File::from(openat2(
            &root,
            rel,
            OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
        )?);
        if !file.metadata()?.is_file() {
            return Err(err());
        }
        std::os::unix::fs::symlink(target, dest)?;
    }
    Ok(Snapshot {
        dir: Private { dir, _lock: lock },
        tree: Id(state.hash.finalize().into()),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_and_disposable() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a");
        fs::write(&f, "one").unwrap();
        let s = take(d.path()).unwrap();
        assert_eq!(fs::metadata(s.dir.path()).unwrap().mode() & 0o077, 0);
        let same = take(d.path()).unwrap();
        assert_eq!(s.tree, same.tree);
        fs::write(&f, "two").unwrap();
        assert_ne!(s.tree, take(d.path()).unwrap().tree);
        assert_eq!(fs::read(s.dir.path().join("a")).unwrap(), b"one");
        let path = s.dir.path().to_owned();
        drop(s);
        assert!(!path.exists());
    }
    #[test]
    fn sweep_removes_only_abandoned_snapshots() {
        let base = tempfile::tempdir().unwrap();
        let make = |name: &str| {
            let p = base.path().join(name);
            fs::create_dir(&p).unwrap();
            fs::write(p.join("copy"), "x").unwrap();
            p
        };
        let dead = make("atlas-rs-snapshotdead");
        let live = make("atlas-rs-snapshotlive");
        let legacy = make("atlas-rs-legacy");
        let target = make("elsewhere");
        let link = base.path().join("atlas-rs-snapshotlink");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let file = base.path().join("atlas-rs-snapshotfile");
        fs::write(&file, "x").unwrap();
        let guard = File::open(&live).unwrap();
        guard.try_lock().unwrap();
        // A snapshot being created may not hold its lock yet.
        assert_eq!(sweep(base.path(), Duration::from_secs(60)), 0);
        assert!(dead.exists());
        assert_eq!(sweep(base.path(), Duration::ZERO), 1);
        assert!(!dead.exists());
        for kept in [&live, &legacy, &target.join("copy"), &link, &file] {
            assert!(kept.symlink_metadata().is_ok());
        }
        drop(guard);
        assert_eq!(sweep(base.path(), Duration::ZERO), 1);
    }
    #[test]
    fn snapshot_stays_locked_while_in_use() {
        let d = tempfile::tempdir().unwrap();
        let s = take(d.path()).unwrap();
        let name = s.dir.path().file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with(PREFIX));
        assert!(File::open(s.dir.path()).unwrap().try_lock().is_err());
    }
    #[test]
    fn no_aliases_or_oversize() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a");
        let l = d.path().join("b");
        fs::write(&f, "x").unwrap();
        std::os::unix::fs::symlink(&f, &l).unwrap();
        assert!(take(d.path()).is_err());
        fs::remove_file(&l).unwrap();
        fs::hard_link(&f, &l).unwrap();
        assert!(take(d.path()).is_err());
        fs::remove_file(&l).unwrap();
        File::create(f).unwrap().set_len(MAX_BYTES + 1).unwrap();
        assert!(take(d.path()).is_err());
    }
}
