//! Cuts the power at every step of saving. Data that was written but not flushed may then be
//! gone, which no test that kills a process can show. Real files lie below, so the ordinary
//! `Store::open` with all its checks reads what is left.
use super::*;
use crate::{
    agents::{Reply, Role},
    router::{Host, Usage},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    ops::Range,
    os::unix::fs::OpenOptionsExt,
    sync::{Arc, Mutex},
};
use tempfile::{NamedTempFile, TempDir};

/// What can lie on the disk when the computer starts again.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    File(Vec<u8>),
    Dir(BTreeMap<OsString, Node>),
}
type Names = BTreeMap<OsString, u64>;
/// One change of the names in a folder. Files and folders are known by their inode.
#[derive(Clone, Debug)]
enum Change {
    Add(OsString, u64),
    Rename(OsString, OsString, u64),
}
impl Change {
    fn apply(&self, names: &mut Names) {
        match self {
            Change::Add(name, inode) => names.insert(name.clone(), *inode),
            Change::Rename(from, to, inode) => {
                names.remove(from);
                names.insert(to.clone(), *inode)
            }
        };
    }
}
enum Inode {
    File {
        /// Keeps the number from being given to a new file while an old name still means it.
        _open: File,
        bytes: Vec<u8>,
        flushed: bool,
    },
    Dir {
        flushed: Names,
        pending: Vec<Change>,
        /// A flush failed. Until the next change Linux may report success and save nothing.
        given_up: bool,
    },
}
/// Everything that must still be true if the power is cut at this moment.
struct Moment {
    left: BTreeSet<Node>,
    /// The newest state that the store reported to its caller.
    told: Option<u64>,
    sent: Vec<(Id, String)>,
    /// The largest number of answers that were handed on.
    answers: usize,
    /// The session was reported as created.
    session: bool,
}
#[derive(Default)]
struct Model {
    root: u64,
    inodes: BTreeMap<u64, Inode>,
    told: Option<u64>,
    sent: Vec<(Id, String)>,
    answers: usize,
    session: bool,
    /// The step at which the frozen context was saved.
    pinned: Option<usize>,
    /// The last steps of opening the store.
    opened: Vec<usize>,
    moments: Vec<Moment>,
    steps: usize,
    /// Steps at which a flush had something to save, and whether it was a folder.
    useful: Vec<(usize, bool)>,
    /// These steps report an error. A kill directly before the first leaves the same disk.
    fails: Range<usize>,
    /// This flush reports success and does nothing.
    forgets: Option<usize>,
}
impl Model {
    /// All folders that can be left. Unflushed changes survive in any combination.
    fn left(&self, inode: u64) -> BTreeSet<Node> {
        match &self.inodes[&inode] {
            Inode::File { bytes, flushed, .. } if *flushed => [Node::File(bytes.clone())].into(),
            Inode::File { bytes, .. } => [
                bytes.clone(),
                vec![],
                bytes[..bytes.len() / 2].to_vec(),
                vec![0; bytes.len()],
            ]
            .map(Node::File)
            .into(),
            Inode::Dir {
                flushed, pending, ..
            } => {
                let mut all = BTreeSet::new();
                for kept in 0..1usize << pending.len() {
                    let mut names = flushed.clone();
                    for (i, change) in pending.iter().enumerate() {
                        if kept & (1 << i) != 0 {
                            change.apply(&mut names);
                        }
                    }
                    let mut folders = vec![BTreeMap::new()];
                    for (name, inode) in names {
                        folders = self
                            .left(inode)
                            .into_iter()
                            .flat_map(|node| {
                                folders.iter().cloned().map({
                                    let name = name.clone();
                                    move |mut f| {
                                        f.insert(name.clone(), node.clone());
                                        f
                                    }
                                })
                            })
                            .collect();
                    }
                    all.extend(folders.into_iter().map(Node::Dir));
                }
                all
            }
        }
    }
    fn moment(&mut self) {
        let left = self.left(self.root);
        self.moments.push(Moment {
            left,
            told: self.told,
            sent: self.sent.clone(),
            answers: self.answers,
            session: self.session,
        });
    }
    fn step(&mut self) -> std::io::Result<()> {
        self.steps += 1;
        if self.fails.contains(&self.steps) {
            return Err(std::io::ErrorKind::StorageFull.into());
        }
        Ok(())
    }
    fn change(&mut self, dir: &Path, change: Change) {
        let Some(Inode::Dir {
            pending, given_up, ..
        }) = self.inodes.get_mut(&inode(dir))
        else {
            panic!("the store wrote into an unknown folder")
        };
        *given_up = false;
        pending.push(change);
        // Every combination is tried, so without this a forgotten flush would never end.
        assert!(pending.len() <= 12, "the names in a folder stay unflushed");
        self.moment();
    }
}
fn inode(path: &Path) -> u64 {
    path.metadata().unwrap().ino()
}
fn name(path: &Path) -> OsString {
    path.file_name().unwrap().to_owned()
}
/// A disk that remembers what was flushed.
#[derive(Clone)]
struct Power(Arc<Mutex<Model>>);
impl Power {
    fn new(root: &Path) -> Self {
        let root = inode(root);
        Self(Arc::new(Mutex::new(Model {
            root,
            inodes: [(root, empty())].into(),
            ..Model::default()
        })))
    }
    fn on<T>(&self, f: impl FnOnce(&mut Model) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }
    /// The store reported this state to its caller.
    fn told(&self, store: &Store) {
        let status = store.status();
        if let Some(generation) = status["generation"].as_u64() {
            self.on(|m| {
                m.told = Some(generation);
                m.moment();
            });
        }
    }
}
fn empty() -> Inode {
    Inode::Dir {
        flushed: BTreeMap::new(),
        pending: vec![],
        given_up: false,
    }
}
impl Disk for Power {
    fn make_dir(&self, dir: &Path) -> std::io::Result<()> {
        self.on(|m| {
            m.step()?;
            Linux.make_dir(dir)?;
            m.inodes.insert(inode(dir), empty());
            m.change(dir.parent().unwrap(), Change::Add(name(dir), inode(dir)));
            Ok(())
        })
    }
    fn write(&self, dir: &Path, bytes: &[u8]) -> std::io::Result<NamedTempFile> {
        self.on(|m| {
            m.step()?;
            let file = Linux.write(dir, bytes)?;
            let id = inode(file.path());
            let bytes = fs::read(file.path())?;
            m.inodes.insert(
                id,
                Inode::File {
                    _open: file.reopen()?,
                    bytes,
                    flushed: false,
                },
            );
            m.change(dir, Change::Add(name(file.path()), id));
            Ok(file)
        })
    }
    fn replace(&self, file: NamedTempFile, to: &Path) -> std::io::Result<()> {
        self.on(|m| {
            m.step()?;
            let (from, id) = (name(file.path()), inode(file.path()));
            Linux.replace(file, to)?;
            m.change(to.parent().unwrap(), Change::Rename(from, name(to), id));
            Ok(())
        })
    }
    fn flush(&self, file: &File) -> std::io::Result<()> {
        self.on(|m| {
            let id = file.metadata()?.ino();
            if let Err(e) = m.step() {
                if let Some(Inode::Dir { given_up, .. }) = m.inodes.get_mut(&id) {
                    *given_up = true;
                }
                return Err(e);
            }
            let step = m.steps;
            let forgets = m.forgets == Some(step);
            let (useful, folder) = match m.inodes.get_mut(&id).unwrap() {
                Inode::File { flushed, .. } => {
                    let useful = !*flushed;
                    *flushed |= !forgets;
                    (useful, false)
                }
                Inode::Dir {
                    flushed,
                    pending,
                    given_up,
                } => {
                    let useful = !pending.is_empty();
                    if !forgets && !*given_up {
                        for change in pending.drain(..) {
                            change.apply(flushed);
                        }
                    }
                    (useful, true)
                }
            };
            if useful {
                m.useful.push((step, folder));
            }
            m.moment();
            Ok(())
        })
    }
}

const REQUEST: &[u8] = b"the frozen request";
/// A provider that never answers the first request with the text "second".
struct Provider(Power);
impl Backend for Provider {
    fn call(&mut self, t: &Ticket, id: Id, prompt: &str) -> Result<Answer, Failure> {
        let known = self.0.on(|m| {
            let known = m.sent.iter().any(|(_, p)| p == prompt);
            m.sent.push((id, prompt.into()));
            m.moment();
            known
        });
        if prompt == "second" && !known {
            return Err("lost".to_string().into());
        }
        Ok(answer(t, id))
    }
}
fn answer(t: &Ticket, request: Id) -> Answer {
    Answer {
        host: t.host,
        model: t.model.clone(),
        usage: Some(Usage {
            input: 1,
            cache_read: 2,
            cache_write: 3,
            output: 4,
        }),
        reply: Reply {
            request,
            session: Id::digest(&request.0),
            provider: "test".into(),
            body: "{}".into(),
        },
    }
}
/// What a person and Atlas do with one record, from the first command to the result. After an
/// error the next command opens the record again, as after a kill.
struct Life<'a> {
    disk: Power,
    root: &'a Path,
    project: &'a Path,
}
impl Life<'_> {
    fn state(&self) -> PathBuf {
        self.root.join("session/state")
    }
    fn begin(&self) -> Result<(), String> {
        let session = self.root.join("session");
        disk::session(&self.disk, &session, "request.json", REQUEST).map_err(io)?;
        self.disk.on(|m| {
            m.session = true;
            m.moment();
        });
        let disk = Box::new(self.disk.clone());
        let run = Id::digest(b"run");
        let store = Store::create_on(disk, &self.state(), self.project, "owner", run)?;
        self.disk.told(&store);
        Ok(())
    }
    /// One command. Returns whether the run is finished.
    fn command(&self) -> Result<bool, String> {
        let mut store = Store::open_on(Box::new(self.disk.clone()), &self.state(), "owner")?;
        self.disk.on(|m| m.opened.push(m.steps));
        self.disk.told(&store);
        let status = store.status();
        let done = match status["phase"].as_str().unwrap() {
            "finished" => return Ok(true),
            "uncertain" => {
                let before = self.disk.on(|m| m.sent.len());
                assert!(self.work(&mut store).is_err());
                assert_eq!(self.disk.on(|m| m.sent.len()), before);
                let open = &status["pending"][0];
                let request = serde_json::from_value(open["request"].clone()).unwrap();
                let ticket: Ticket = serde_json::from_value(open["ticket"].clone()).unwrap();
                if status["confirmed_no_charge"] == 0 {
                    store.quota_refusal(QuotaProof {
                        request,
                        host: ticket.host,
                        model: ticket.model,
                        executed: false,
                        charged_tokens: 0,
                        evidence: Id::digest(b"evidence"),
                    })
                } else {
                    store.reconcile(answer(&ticket, request))
                }
            }
            "open" | "paused" => self.work(&mut store),
            other => panic!("unexpected phase {other}"),
        };
        self.disk.told(&store);
        done.map(|()| false)
    }
    fn work(&self, store: &mut Store) -> Result<(), String> {
        let ticket = Ticket {
            role: Role::ContextScout,
            host: Host::Claude,
            model: "m".into(),
            family: "f".into(),
            tokens: 100,
        };
        let run = Id::digest(b"run");
        let work = ["first", "second"].map(|p| (&ticket, Id::digest(p.as_bytes()), p));
        let mut backend = store.attach(Provider(self.disk.clone()), self.project, run, 12)?;
        backend.pin(run)?;
        self.disk.on(|m| m.pinned.get_or_insert(m.steps).to_owned());
        backend.reserve(0, &work)?;
        let replies = backend.batch(0, &work);
        self.disk.on(|m| {
            m.answers = m.answers.max(replies.iter().flatten().count());
            m.moment();
        });
        if replies.iter().any(Result::is_err) {
            return Ok(());
        }
        let calls: Vec<_> = replies
            .iter()
            .flatten()
            .zip(["first", "second"])
            .map(|(a, prompt)| {
                json!({"session":a.reply.session,"prompt_hash":Id::digest(prompt.as_bytes()),"response":Id::digest(a.reply.body.as_bytes())})
            })
            .collect();
        store.finish(json!({"result":{"calls":calls}}))
    }
    fn to_the_end(&self) -> Result<(), String> {
        let mut last = Ok(false);
        for _ in 0..12 {
            last = self.command();
            if last == Ok(true) {
                return Ok(());
            }
        }
        Err(format!("the run does not end: {last:?}"))
    }
}
/// Writes one possible remainder into a new folder.
fn restore(node: &Node, path: &Path) {
    match node {
        Node::File(bytes) => fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, bytes))
            .unwrap(),
        Node::Dir(names) => {
            Linux.make_dir(path).unwrap();
            for (name, node) in names {
                restore(node, &path.join(name));
            }
        }
    }
}
/// Starts the computer again after a cut at every moment, with everything that could be left.
/// With a project the run also goes on from there to its end.
fn survives(moments: &[Moment], project: Option<&Path>) -> Result<usize, String> {
    let mut seen = BTreeSet::new();
    let mut continued = BTreeSet::new();
    for moment in moments {
        let calls: BTreeSet<_> = moment.sent.iter().map(|(id, _)| id.0).collect();
        if calls.len() != moment.sent.len() {
            return Err("a call was sent twice".into());
        }
        for node in &moment.left {
            let promised = (
                moment.told,
                moment.sent.len(),
                moment.answers,
                moment.session,
            );
            if !seen.insert((node, promised)) {
                continue;
            }
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("root");
            restore(node, &root);
            let request = fs::read(root.join("session/request.json"));
            if moment.session && request.ok().as_deref() != Some(REQUEST) {
                return Err("the request is lost".into());
            }
            let store = match Store::open(&root.join("session/state"), "owner") {
                Ok(store) => store,
                Err(_) if moment.told.is_none() && moment.sent.is_empty() => continue,
                Err(e) => return Err(format!("the record is lost: {e}")),
            };
            let status = store.status();
            let head = store.head();
            drop(store);
            if status["generation"].as_u64() < moment.told {
                return Err("a reported state was taken back".into());
            }
            if status["answered"].as_u64().unwrap() < moment.answers as u64 {
                return Err("an answer is lost".into());
            }
            let known = status["answered"].as_u64().unwrap()
                + status["pending"].as_array().unwrap().len() as u64
                + status["confirmed_no_charge"].as_u64().unwrap();
            if known < moment.sent.len() as u64 {
                return Err("a sent call is missing".into());
            }
            let Some(project) = project else { continue };
            if !continued.insert((head.0, moment.sent.len())) {
                continue;
            }
            let disk = Power::new(&root);
            disk.on(|m| {
                m.sent = moment.sent.clone();
                for path in ["session", "session/state"] {
                    m.inodes.insert(inode(&root.join(path)), empty());
                }
            });
            Life {
                disk: disk.clone(),
                root: &root,
                project,
            }
            .to_the_end()?;
            let sent = disk.on(|m| m.sent.clone());
            let different: BTreeSet<_> = sent.iter().map(|(id, _)| id.0).collect();
            if different.len() != sent.len() {
                return Err("a call was sent twice".into());
            }
        }
    }
    Ok(seen.len())
}
const NEVER: Range<usize> = 0..0;
/// Lives through one run with some failing steps and at most one forgotten flush.
fn live(fails: Range<usize>, forgets: Option<usize>) -> (Model, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let (root, project) = (dir.path().join("root"), dir.path().join("project"));
    fs::create_dir(&root).unwrap();
    fs::create_dir(&project).unwrap();
    let disk = Power::new(&root);
    disk.on(|m| {
        m.fails = fails;
        m.forgets = forgets;
        m.moment();
    });
    let life = Life {
        disk: disk.clone(),
        root: &root,
        project: &project,
    };
    // A failed start can leave a record too. The next command finds it.
    if life.begin().is_ok() || life.state().join("checkpoint.json").exists() {
        life.to_the_end().unwrap();
    }
    drop(life);
    let model = disk.on(std::mem::take);
    (model, dir)
}

type Case = (Range<usize>, Option<usize>);
/// Runs the cases on four threads. They are slow, because every command hashes the program.
fn each(cases: Vec<Case>, check: impl Fn(Model, &Path) + Sync) {
    std::thread::scope(|s| {
        for part in 0..4 {
            let (cases, check) = (&cases, &check);
            s.spawn(move || {
                for (fails, forgets) in cases.iter().skip(part).step_by(4) {
                    let (model, dir) = live(fails.clone(), *forgets);
                    check(model, &dir.path().join("project"));
                }
            });
        }
    });
}

#[test]
fn a_run_survives_a_power_cut_at_every_step() {
    let (model, dir) = live(NEVER, None);
    let project = dir.path().join("project");
    assert_eq!(model.sent.len(), 3);
    assert!(survives(&model.moments, Some(&project)).unwrap() > 30);
}
#[test]
fn a_run_survives_a_kill_and_a_later_power_cut() {
    let steps = live(NEVER, None).0.steps;
    // With two failing steps the flush of the next command can fail as well.
    let cases = (1..=steps).flat_map(|n| [(n..n + 1, None), (n..n + 2, None)]);
    each(cases.collect(), |model, project| {
        let project = (model.fails.len() == 1).then_some(project);
        survives(&model.moments, project)
            .unwrap_or_else(|e| panic!("steps {:?} fail: {e}", model.fails));
    });
}
#[test]
fn no_flush_can_be_forgotten() {
    let whole = live(NEVER, None).0;
    // Two folders and nine saved files, and one more file for each of the four openings, with
    // two flushes for each file.
    assert_eq!(whole.useful.len(), 28);
    let mut cases: Vec<_> = whole
        .useful
        .iter()
        .map(|&(n, _)| (NEVER, Some(n)))
        .collect();
    // A command that is killed before it flushed the folder leaves this to the next one, whose
    // opening ends four steps later. An opening itself only repeats what is there already. The
    // first three prepare the folders. There is no record yet, so no next command either.
    let folders = whole
        .useful
        .iter()
        .filter(|(n, folder)| *folder && !whole.opened.contains(n))
        .skip(3);
    cases.extend(folders.map(|&(n, _)| (n..n + 1, Some(n + 4))));
    assert_eq!(cases.len(), 36);
    let unnoticed = Mutex::new(vec![]);
    each(cases, |model, _| {
        if survives(&model.moments, None).is_ok() {
            unnoticed.lock().unwrap().push((model.fails, model.forgets));
        }
    });
    // Nothing is said or sent between saving the frozen context and the reservation, whose
    // flush covers both. An opening saves the same record again, so after a command that
    // ended well it does not matter which of the two files stays.
    let mut harmless: Vec<_> = whole.opened.into_iter().chain(whole.pinned).collect();
    harmless.sort();
    let mut unnoticed = unnoticed.into_inner().unwrap();
    unnoticed.sort_by_key(|(_, forgets)| *forgets);
    let harmless: Vec<_> = harmless.into_iter().map(|n| (NEVER, Some(n))).collect();
    assert_eq!(unnoticed, harmless);
}
#[test]
fn the_real_disk_really_flushes() {
    // Linux cannot flush what lies in /proc. Only a flush that reaches it can report this.
    for path in ["/proc/self/status", "/proc/self"] {
        assert!(Linux.flush(&File::open(path).unwrap()).is_err(), "{path}");
    }
    let dir = tempfile::tempdir().unwrap();
    Linux.flush(&File::open(dir.path()).unwrap()).unwrap();
}
#[test]
fn a_damaged_record_is_never_read_as_another_one() {
    let (_, dir) = live(NEVER, None);
    let state = dir.path().join("root/session/state");
    let file = state.join("checkpoint.json");
    let whole = fs::read(&file).unwrap();
    let truth = Store::open(&state, "owner").unwrap().status();
    let read = |bytes: &[u8]| {
        fs::write(&file, bytes).unwrap();
        Store::open(&state, "owner").map(|s| s.status())
    };
    for end in 0..whole.len() {
        assert!(read(&whole[..end]).is_err(), "cut short at {end}");
    }
    for at in 0..whole.len() {
        for bit in 0..8 {
            let mut bytes = whole.clone();
            bytes[at] ^= 1 << bit;
            // A changed blank or the like may still say exactly the same.
            if let Ok(status) = read(&bytes) {
                assert_eq!(status, truth, "bit {bit} of byte {at}");
            }
        }
    }
    assert!(read(&vec![0; whole.len()]).is_err());
    fs::remove_file(&file).unwrap();
    assert!(Store::open(&state, "owner").is_err());
    // The same place never starts again with an empty record.
    let project = dir.path().join("project");
    assert!(Store::create(&state, &project, "owner", Id::digest(b"run")).is_err());
}

/// Saves a patch twice, as two reviews do, and repeats a save that failed. Then cuts the power
/// at every step. Describes the first case in which a promised patch is missing or damaged.
/// `told` is the number of the last save that was reported as done.
fn broken_patch(fails: Range<usize>, forgets: Option<usize>) -> Option<String> {
    const PATCHES: [&[u8]; 2] = [b"the earlier patch", b"the new and longer patch"];
    let dir = tempfile::tempdir().unwrap();
    let disk = Power::new(dir.path());
    disk.on(|m| {
        m.fails = fails.clone();
        m.forgets = forgets;
        m.moment();
    });
    for (told, bytes) in (1..).zip(PATCHES) {
        let saved = (0..3).find_map(|_| {
            let saved = save_file_on(&disk, dir.path(), "candidate.patch", bytes);
            // Without a power cut the earlier patch is still there too.
            let now = fs::read(dir.path().join("candidate.patch")).ok();
            assert!(told == 1 || PATCHES.iter().any(|p| now.as_deref() == Some(*p)));
            saved.ok()
        });
        let saved = saved.unwrap();
        assert_eq!(fs::read(saved.path()).unwrap(), bytes);
        disk.on(|m| {
            m.told = Some(told);
            m.moment();
        });
    }
    let model = disk.on(std::mem::take);
    assert!(fails.is_empty() || model.steps > 8, "no step failed");
    let whole = PATCHES.map(|p| Some(Node::File(p.to_vec())));
    for moment in &model.moments {
        let allowed = match moment.told {
            None => vec![None, whole[0].clone()],
            Some(1) => whole.to_vec(),
            _ => vec![whole[1].clone()],
        };
        for node in &moment.left {
            let Node::Dir(names) = node else {
                panic!("the session is a folder")
            };
            let left = names.get(std::ffi::OsStr::new("candidate.patch")).cloned();
            if !allowed.contains(&left) {
                return Some(format!("after review {:?}: {left:?}", moment.told));
            }
        }
    }
    None
}
#[test]
fn a_patch_survives_a_power_cut() {
    assert_eq!(broken_patch(NEVER, None), None);
    // Each of the eight steps fails once, and each pair of neighbours. The review reports it
    // and is repeated.
    for fails in (1..=8).flat_map(|n| [n..n + 1, n..n + 2]) {
        assert_eq!(broken_patch(fails.clone(), None), None, "{fails:?} fail");
    }
}
#[test]
fn no_flush_of_a_patch_can_be_forgotten() {
    for flush in [2, 4, 6, 8] {
        assert!(broken_patch(NEVER, Some(flush)).is_some(), "flush {flush}");
    }
}
#[test]
fn a_file_is_only_saved_directly_in_the_flushed_folder() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    let elsewhere = dir.path().join("sub/x");
    for name in ["sub/x", elsewhere.to_str().unwrap(), "../x", "..", "x/", ""] {
        assert!(save_file(dir.path(), name, b"").is_err(), "{name:?}");
    }
    assert!(!elsewhere.exists());
    save_file(dir.path(), "x", b"").unwrap();
}
