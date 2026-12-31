use crate::Id;
use rustix::fs::{CWD, Dir, Mode, OFlags, ResolveFlags, openat2};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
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
const RANDOM_LEN: usize = 6;
const PREFIX: &str = "atlas-rs-snapshot";
/// A copy named NAME belongs to Atlas only if NAME.record lies next to it.
const RECORD: &str = ".record";
/// Every copy lies here, next to its record. Only the owner can open the folder.
pub(crate) fn folder_of_copies() -> PathBuf {
    let uid = rustix::process::getuid().as_raw();
    format!("/tmp/atlas-rs-copies-{uid}").into()
}
/// Open a directory of this user without following a link.
fn open_own(path: &Path) -> io::Result<File> {
    let dir = File::from(rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    if dir.metadata()?.uid() != rustix::process::getuid().as_raw() {
        return Err(io::Error::other("directory of another user"));
    }
    Ok(dir)
}
/// Open the folder of the copies. A folder that others can open is refused, never repaired.
fn open_folder(base: &Path) -> io::Result<File> {
    open_own(base)
        .ok()
        .filter(|f| f.metadata().is_ok_and(|m| m.mode() & 0o777 == 0o700))
        .ok_or_else(|| io::Error::other(format!("{} is not a private folder", base.display())))
}
/// The folder is held only for moments. A process that keeps it must not hang this one.
fn wait_for(folder: &File) -> io::Result<()> {
    for _ in 0..200 {
        match folder.try_lock() {
            Err(fs::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
            other => return Ok(other?),
        }
    }
    Err(io::Error::other("the folder of the copies stays locked"))
}
/// Copies deleted by one clean-up. Each holds an open file until it is gone, so the rest
/// waits for the next clean-up.
const BATCH: usize = 64;
/// A private copy. The lock marks it as in use until its process exits.
pub struct Private {
    path: PathBuf,
    record: PathBuf,
    _lock: File,
}
// Called under the folder lock. A kill after publishing the record must
// never turn an older, unrecorded sibling into an abandoned Atlas copy.
fn reserve_record(record: &Path) -> io::Result<File> {
    match fs::symlink_metadata(record.with_extension("")) {
        Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => File::create_new(record),
        Err(e) => Err(e),
    }
}

impl Private {
    /// Write the record, then create the empty copy. The folder stays locked meanwhile, so
    /// a clean-up never meets a copy that is recorded but not locked yet.
    fn create(base: &Path) -> io::Result<Self> {
        match fs::DirBuilder::new().mode(0o700).create(base) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
            _ => {}
        }
        let folder = open_folder(base)?;
        wait_for(&folder)?;
        // Until the copy exists, an error takes the record back.
        let record = tempfile::Builder::new()
            .rand_bytes(RANDOM_LEN)
            .prefix(PREFIX)
            .suffix(RECORD)
            .make_in(base, reserve_record)?
            .into_temp_path();
        let path = record.with_extension("");
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let record = record.keep().map_err(|e| e.error)?;
        let lock = open_own(&path)?;
        lock.try_lock().map_err(|_| err())?;
        Ok(Self {
            path,
            record,
            _lock: lock,
        })
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
}
impl Drop for Private {
    fn drop(&mut self) {
        let _ = discard(&self.path, &self.record);
    }
}
/// The record goes last, so a copy that is only partly deleted still counts as ours.
fn discard(copy: &Path, record: &Path) -> io::Result<()> {
    fs::remove_dir_all(copy)?;
    fs::remove_file(record)
}
/// Remove recorded copies abandoned by a killed process. Skip anything locked, recent or
/// without a record. Cleanup is best effort. The folder is locked only while the copies are
/// chosen, so taking a copy never waits for a deletion.
pub(crate) fn sweep(base: &Path, age: Duration) -> usize {
    abandoned(base, age)
        .unwrap_or_default()
        .into_iter()
        .filter(|(copy, record, _lock)| discard(copy, record).is_ok())
        .count()
}
/// Each abandoned copy with its record and its lock, which keeps other clean-ups away.
fn abandoned(base: &Path, age: Duration) -> io::Result<Vec<(PathBuf, PathBuf, File)>> {
    let folder = open_folder(base)?;
    folder.try_lock()?;
    let mut found = vec![];
    let mut orphans = 0;
    for item in fs::read_dir(base)?.flatten() {
        if found.len() + orphans == BATCH {
            break;
        }
        let name = item.file_name();
        let Some(name) = name.to_str().and_then(|n| n.strip_suffix(RECORD)) else {
            continue;
        };
        if !name.strip_prefix(PREFIX).is_some_and(|id| {
            id.len() == RANDOM_LEN && id.bytes().all(|c| c.is_ascii_alphanumeric())
        }) || !item.metadata().is_ok_and(|m| {
            m.is_file()
                && m.len() == 0
                && m.nlink() == 1
                && m.uid() == rustix::process::getuid().as_raw()
        }) {
            continue;
        }
        let copy = base.join(name);
        match open_own(&copy) {
            Ok(lock) => {
                let old = lock.metadata().is_ok_and(|m| {
                    m.modified()
                        .is_ok_and(|t| t.elapsed().is_ok_and(|e| e >= age))
                });
                if old && lock.try_lock().is_ok() {
                    found.push((copy, item.path(), lock));
                }
            }
            // The process died between the record and the copy, or between the two deletions.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                orphans += 1;
                let _ = fs::remove_file(item.path());
            }
            Err(_) => {}
        }
    }
    Ok(found)
}
pub(crate) struct Snapshot {
    pub dir: Private,
    pub tree: Id,
}
struct CopyState {
    remaining: u64,
    entries: usize,
    hash: Sha256,
    links: Vec<(PathBuf, String)>,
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
    take_in(&folder_of_copies(), path)
}
fn take_in(base: &Path, path: &Path) -> io::Result<Snapshot> {
    let source = File::from(openat2(
        CWD,
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?);
    let dir = Private::create(base)?;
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
        dir,
        tree: Id(state.hash.finalize().into()),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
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
    fn private_folder() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
        dir
    }
    fn left(base: &Path) -> usize {
        fs::read_dir(base).unwrap().count()
    }
    #[test]
    fn a_copy_is_recorded_in_a_folder_that_only_the_owner_can_open() {
        let project = tempfile::tempdir().unwrap();
        let outer = private_folder();
        let base = outer.path().join("copies");
        let s = take_in(&base, project.path()).unwrap();
        assert_eq!(fs::metadata(&base).unwrap().mode() & 0o777, 0o700);
        let mut names: Vec<_> = fs::read_dir(&base)
            .unwrap()
            .map(|i| i.unwrap().path())
            .collect();
        names.sort();
        let copy = s.dir.path().to_owned();
        let record = PathBuf::from(format!("{}.record", copy.display()));
        assert_eq!(names, [copy, record]);
        drop(s);
        assert_eq!(left(&base), 0);
    }
    // Only a regular file establishes ownership. Even a zero removal count
    // could hide a deleted copy if removing its bogus record failed afterwards.
    #[test]
    fn a_directory_is_not_a_record() {
        let base = private_folder();
        let copy = base.path().join("atlas-rs-snapshotothers");
        let record = copy.with_extension("record");
        for path in [&copy, &record] {
            fs::create_dir(path).unwrap();
            fs::write(path.join("keep"), b"untouched").unwrap();
        }
        // A second suffix must not make the record directory a copy either.
        fs::write(
            base.path().join("atlas-rs-snapshotothers.record.record"),
            "",
        )
        .unwrap();
        assert_eq!(sweep(base.path(), Duration::ZERO), 0);
        for path in [&copy, &record] {
            assert_eq!(fs::read(path.join("keep")).unwrap(), b"untouched");
        }
    }

    // Observe both creates at the filesystem boundary. The final directory
    // listing alone cannot tell which name became visible first.
    #[test]
    fn the_record_appears_before_the_copy() {
        use rustix::fs::inotify;
        use std::mem::MaybeUninit;

        let base = private_folder();
        let project = tempfile::tempdir().unwrap();
        let watch = inotify::init(inotify::CreateFlags::NONBLOCK).unwrap();
        inotify::add_watch(&watch, base.path(), inotify::WatchFlags::CREATE).unwrap();
        let snapshot = take_in(base.path(), project.path()).unwrap();
        let copy = snapshot.dir.path();
        let mut buffer = [MaybeUninit::uninit(); 1024];
        let mut events = inotify::Reader::new(watch, &mut buffer);
        for expected in [copy.with_extension("record"), copy.to_owned()] {
            let event = events.next().unwrap();
            assert_eq!(
                event.file_name().unwrap().to_bytes(),
                expected.file_name().unwrap().as_encoded_bytes()
            );
        }
    }

    #[test]
    fn an_unrelated_sidecar_is_not_a_record() {
        let base = private_folder();
        let copy = base.path().join("atlas-rs-snapshotABC123");
        let record = copy.with_extension("record");
        fs::create_dir(&copy).unwrap();
        fs::write(&record, b"notes").unwrap();
        assert_eq!(sweep(base.path(), Duration::ZERO), 0);
        assert!(copy.is_dir());
        assert_eq!(fs::read(record).unwrap(), b"notes");
    }

    #[test]
    fn a_collision_never_publishes_a_record_for_an_existing_copy() {
        let base = private_folder();
        let copy = base.path().join("atlas-rs-snapshotABC123");
        fs::create_dir(&copy).unwrap();
        let record = copy.with_extension("record");
        assert_eq!(
            reserve_record(&record).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert!(!record.exists());
    }

    #[test]
    fn an_open_or_linked_folder_is_refused_and_left_alone() {
        let project = tempfile::tempdir().unwrap();
        let base = private_folder();
        let outer = private_folder();
        let link = outer.path().join("link");
        std::os::unix::fs::symlink(base.path(), &link).unwrap();
        let refused = take_in(&link, project.path()).err().unwrap();
        assert!(refused.to_string().contains("not a private folder"));
        fs::set_permissions(base.path(), fs::Permissions::from_mode(0o755)).unwrap();
        let refused = take_in(base.path(), project.path()).err().unwrap();
        assert!(refused.to_string().contains("not a private folder"));
        assert_eq!(fs::metadata(base.path()).unwrap().mode() & 0o777, 0o755);
        assert_eq!(left(base.path()), 0);
    }
    #[test]
    fn a_folder_that_stays_locked_stops_the_copy_and_does_not_hang() {
        let project = tempfile::tempdir().unwrap();
        let base = private_folder();
        // Another process may be between this record and its copy.
        let record = base.path().join("atlas-rs-snapshotnew000.record");
        fs::write(&record, "").unwrap();
        let holder = File::open(base.path()).unwrap();
        holder.try_lock().unwrap();
        let refused = take_in(base.path(), project.path()).err().unwrap();
        assert!(refused.to_string().contains("stays locked"));
        assert_eq!(sweep(base.path(), Duration::ZERO), 0);
        assert!(record.exists());
        drop(holder);
        assert!(take_in(base.path(), project.path()).is_ok());
    }
    #[test]
    fn sweep_removes_only_abandoned_copies() {
        let base = private_folder();
        let make = |name: &str| {
            let p = base.path().join(name);
            fs::create_dir(&p).unwrap();
            fs::write(p.join("copy"), "x").unwrap();
            fs::write(base.path().join(format!("{name}.record")), "").unwrap();
            p
        };
        let dead = make("atlas-rs-snapshotdead00");
        let live = make("atlas-rs-snapshotlive00");
        let target = base.path().join("elsewhere");
        fs::create_dir(&target).unwrap();
        let link = base.path().join("atlas-rs-snapshotlink00");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        fs::write(base.path().join("atlas-rs-snapshotlink00.record"), "").unwrap();
        let guard = File::open(&live).unwrap();
        guard.try_lock().unwrap();
        assert_eq!(sweep(base.path(), Duration::from_secs(60)), 0);
        assert!(dead.exists());
        assert_eq!(sweep(base.path(), Duration::ZERO), 1);
        assert!(!dead.exists());
        for kept in [&live, &target, &link] {
            assert!(kept.symlink_metadata().is_ok());
        }
        drop(guard);
        assert_eq!(sweep(base.path(), Duration::ZERO), 1);
    }
    fn leftover(base: &Path, i: usize, files: usize) {
        let copy = base.join(format!("atlas-rs-snapshot{i:06}"));
        fs::create_dir(&copy).unwrap();
        for n in 0..files {
            fs::write(copy.join(n.to_string()), "").unwrap();
        }
        fs::write(base.join(format!("atlas-rs-snapshot{i:06}.record")), "").unwrap();
    }
    #[test]
    fn many_leftovers_go_in_bounded_steps() {
        // Each chosen copy holds an open file, and a process may open only so many.
        let base = private_folder();
        (0..100).for_each(|i| leftover(base.path(), i, 0));
        assert_eq!(sweep(base.path(), Duration::ZERO), 64);
        assert_eq!(sweep(base.path(), Duration::ZERO), 36);
        assert_eq!(left(base.path()), 0);
    }
    // Even if lock acquisition exhausts the file limit, deletion must
    // release locks as it goes so later nested copies can be removed.
    #[test]
    fn cleanup_makes_progress_with_few_descriptors() {
        const CHILD: &str = "ATLAS_LOW_FD_TEST";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", r#"ulimit -n 64 && exec "$1" --exact "$2""#, "sh"])
                .arg(std::env::current_exe().unwrap())
                .arg("execution::snapshot::tests::cleanup_makes_progress_with_few_descriptors")
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
            return;
        }
        let base = private_folder();
        for i in 0..70 {
            leftover(base.path(), i, 0);
            fs::create_dir_all(base.path().join(format!("atlas-rs-snapshot{i:06}/a/b/c/d")))
                .unwrap();
        }
        while left(base.path()) > 0 {
            assert!(sweep(base.path(), Duration::ZERO) > 0);
        }
    }
    #[test]
    fn abandoned_records_also_obey_the_batch_limit() {
        // A concurrent spawn can inherit the first sweep's folder lock until exec.
        // Run both sweeps in one process with no other tests spawning children.
        const CHILD: &str = "ATLAS_ORPHAN_BATCH_TEST";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "execution::snapshot::tests::abandoned_records_also_obey_the_batch_limit",
                ])
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
            return;
        }
        let base = private_folder();
        for i in 0..100 {
            fs::write(
                base.path().join(format!("atlas-rs-snapshot{i:06}.record")),
                "",
            )
            .unwrap();
        }
        assert_eq!(sweep(base.path(), Duration::ZERO), 0);
        assert_eq!(left(base.path()), 36);
        assert_eq!(sweep(base.path(), Duration::ZERO), 0);
        assert_eq!(left(base.path()), 0);
    }
    #[test]
    fn a_copy_can_be_taken_while_leftovers_are_deleted() {
        let base = private_folder();
        let folder = File::open(base.path()).unwrap();
        // The moment may be missed on a busy machine, but never seen if the lock is kept.
        let seen = (0..20).any(|_| {
            (0..40).for_each(|i| leftover(base.path(), i, 100));
            std::thread::scope(|s| {
                let sweeper = s.spawn(|| sweep(base.path(), Duration::ZERO));
                let mut free = false;
                while !sweeper.is_finished() {
                    if (1..80).contains(&left(base.path())) && folder.try_lock().is_ok() {
                        free |= left(base.path()) > 0;
                        folder.unlock().unwrap();
                    }
                }
                assert_eq!(sweeper.join().unwrap(), 40);
                free
            })
        });
        assert!(seen);
    }
    #[test]
    fn a_record_without_its_copy_is_cleared() {
        let base = private_folder();
        fs::write(base.path().join("atlas-rs-snapshotgone00.record"), "").unwrap();
        assert_eq!(sweep(base.path(), Duration::ZERO), 0);
        assert_eq!(left(base.path()), 0);
    }
    #[test]
    fn a_copy_left_by_a_killed_process_is_removed() {
        const HOLD: &str = "ATLAS_TEST_HOLD_COPY";
        if let Some(base) = std::env::var_os(HOLD) {
            // This is the child process below. It holds a copy until it is killed.
            let base = PathBuf::from(base);
            let _copy = take_in(&base.join("copies"), &base.join("project")).unwrap();
            fs::write(base.join("ready"), "").unwrap();
            std::thread::sleep(Duration::from_secs(60));
            return;
        }
        let outer = private_folder();
        fs::create_dir(outer.path().join("project")).unwrap();
        fs::write(outer.path().join("project/a"), "x").unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "execution::snapshot::tests::a_copy_left_by_a_killed_process_is_removed",
            ])
            .env(HOLD, outer.path())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        for _ in 0..1000 {
            if outer.path().join("ready").exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let ready = outer.path().join("ready").exists();
        let base = outer.path().join("copies");
        let while_alive = sweep(&base, Duration::ZERO);
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(ready);
        assert_eq!(while_alive, 0);
        assert_eq!(left(&base), 2);
        assert_eq!(sweep(&base, Duration::ZERO), 1);
        assert_eq!(left(&base), 0);
    }
    #[test]
    fn sweep_keeps_a_foreign_folder_with_a_similar_name() {
        let base = private_folder();
        let foreign = base.path().join("atlas-rs-snapshot-notes");
        fs::create_dir(&foreign).unwrap();
        fs::write(foreign.join("work"), "x").unwrap();
        fs::write(foreign.with_extension("record"), "").unwrap();
        assert_eq!(sweep(base.path(), Duration::ZERO), 0);
        assert!(foreign.join("work").exists());
    }
    #[test]
    fn a_folder_named_like_a_record_records_nothing() {
        let base = private_folder();
        let kept = base.path().join("atlas-rs-snapshotkept");
        fs::create_dir(&kept).unwrap();
        fs::write(kept.join("work"), "x").unwrap();
        fs::create_dir(base.path().join("atlas-rs-snapshotkept.record")).unwrap();
        assert_eq!(sweep(base.path(), Duration::ZERO), 0);
        assert!(kept.join("work").exists());
        assert_eq!(left(base.path()), 2);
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
