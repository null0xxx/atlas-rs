//! Local, owner-scoped recovery. Only a durable reservation may leave the process.
//! The bridge is trusted. A checksum detects damage, not a malicious local writer.
mod disk;
#[cfg(test)]
mod power;
use crate::{
    Id, commit,
    router::{Answer, Backend, Bill, Failure, Invocation, Receipt, Ticket},
    weave::Permit,
};
pub use disk::Saved;
use disk::{Disk, Linux};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};
const MAX: u64 = 2 * 1024 * 1024;
/// One call of a run is sent at most this often. Proofs of non-execution are never limited.
const ATTEMPTS: usize = 4;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuotaProof {
    pub request: Id,
    pub host: crate::router::Host,
    pub model: String,
    pub executed: bool,
    pub charged_tokens: u64,
    pub evidence: Id,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    refusals: Vec<QuotaProof>,
    ticket: Ticket,
    prompt: Id,
    original: Id,
    answer: Option<Answer>,
    /// The call is paid and has no answer. Never set together with `answer`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unusable: Option<Bill>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: u8,
    run: Id,
    owner: Id,
    project: Id,
    nonce: Id,
    contract: Option<Id>,
    generation: u64,
    previous: Option<Id>,
    entries: Vec<Entry>,
    paused: bool,
    terminal: Option<Value>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    head: Id,
    state: State,
}
impl Entry {
    fn refused(&self) -> bool {
        self.refusals
            .last()
            .is_some_and(|f| f.request == self.original)
    }
    /// The last allowed attempt was refused too, so nothing can answer this call any more.
    fn exhausted(&self) -> bool {
        self.refusals.len() >= ATTEMPTS
    }
    /// What the host reported for this call, with or without a usable answer.
    fn reported(&self) -> Option<&Answer> {
        self.answer
            .as_ref()
            .or(self.unusable.as_ref().map(|b| b.reported.as_ref()))
    }
}
pub struct Store {
    disk: Box<dyn Disk>,
    dir: PathBuf,
    lock: Lock,
    frame: Frame,
    poisoned: bool,
}
fn hash(v: &impl Serialize) -> Result<Id, String> {
    commit(v).map_err(|_| "encoding failed".into())
}
fn io(e: std::io::Error) -> String {
    format!("recovery I/O: {}", e.kind())
}
fn check(b: bool, e: &str) -> Result<(), String> {
    if b { Ok(()) } else { Err(e.into()) }
}
fn owner_id(owner: &str) -> Result<Id, String> {
    check(
        !owner.trim().is_empty() && owner.len() <= 256,
        "missing owner",
    )?;
    hash(&owner)
}
fn project_id(project: &Path) -> Result<Id, String> {
    let path = project.canonicalize().map_err(io)?;
    let m = path.metadata().map_err(io)?;
    hash(&(path, m.dev(), m.ino()))
}
/// The open folder of the store. Only one writer has it.
struct Lock(File);
impl Drop for Lock {
    /// Closing alone frees it only after every child that is just being started has closed
    /// its copy.
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}
fn lock(dir: &Path) -> Result<Lock, String> {
    let m = dir.symlink_metadata().map_err(io)?;
    check(
        m.is_dir() && m.uid() == rustix::process::getuid().as_raw() && m.mode() & 0o077 == 0,
        "unsafe recovery directory",
    )?;
    let f = File::open(dir).map_err(io)?;
    f.try_lock().map_err(|_| "recovery busy")?;
    Ok(Lock(f))
}
/// Makes the private folder that will hold a store, with the file that the run depends on.
/// Both survive a power cut, otherwise the record could disappear together with them.
pub fn create_session(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    disk::session(&Linux, dir, name, bytes).map_err(io)
}
/// Saves a private file in an existing folder. What had this name before stays until the new
/// file is complete. After an error either of the two can be there.
pub fn save_file(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<Saved> {
    save_file_on(&Linux, dir, name, bytes)
}
fn save_file_on(disk: &dyn Disk, dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<Saved> {
    disk::save(disk, dir, &File::open(dir)?, name, bytes)
}
impl State {
    fn overrun(&self) -> bool {
        self.entries.iter().any(|e| {
            e.reported()
                .and_then(|a| a.usage)
                .and_then(|u| u.total())
                .is_some_and(|v| v > e.ticket.tokens)
        })
    }
}
impl Store {
    pub fn create(dir: &Path, project: &Path, owner: &str, run: Id) -> Result<Self, String> {
        Self::create_on(Box::new(Linux), dir, project, owner, run)
    }
    fn create_on(
        disk: Box<dyn Disk>,
        dir: &Path,
        project: &Path,
        owner: &str,
        run: Id,
    ) -> Result<Self, String> {
        let owner = owner_id(owner)?;
        check(run.valid(), "missing run identity")?;
        let parent = disk::parent(dir).and_then(Path::canonicalize).map_err(io)?;
        check(
            !parent.starts_with(project.canonicalize().map_err(io)?),
            "store must be outside project",
        )?;
        let project = project_id(project)?;
        let mut nonce = [0; 32];
        File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut nonce))
            .map_err(io)?;
        disk::private_dir(&*disk, dir).map_err(io)?;
        let lock = lock(dir)?;
        let state = State {
            version: 1,
            run,
            owner,
            project,
            nonce: Id(nonce),
            contract: None,
            generation: 0,
            previous: None,
            entries: vec![],
            paused: false,
            terminal: None,
        };
        let mut result = Self {
            disk,
            poisoned: false,
            dir: dir.to_owned(),
            lock,
            frame: Frame {
                state,
                head: Id([0; 32]),
            },
        };
        result.sync()?;
        Ok(result)
    }
    pub fn open(dir: &Path, owner: &str) -> Result<Self, String> {
        Self::open_pinned(dir, owner, None)
    }
    /// Validate an independently stored head under the lock before rewriting the record.
    pub fn open_pinned(dir: &Path, owner: &str, expected: Option<&str>) -> Result<Self, String> {
        let mut store = Self::open_on_pinned(Box::new(Linux), dir, owner, expected)?;
        // A pre-#70 reader accepts only version 1. Publish the new format when an older
        // build has already settled a fourth non-execution proof.
        if store.frame.state.version == 1 && store.frame.state.entries.iter().any(Entry::exhausted)
        {
            store.sync()?;
        }
        Ok(store)
    }
    #[cfg(test)]
    fn open_on(disk: Box<dyn Disk>, dir: &Path, owner: &str) -> Result<Self, String> {
        Self::open_on_pinned(disk, dir, owner, None)
    }
    fn open_on_pinned(
        disk: Box<dyn Disk>,
        dir: &Path,
        owner: &str,
        expected: Option<&str>,
    ) -> Result<Self, String> {
        let lock = lock(dir)?;
        let file = dir.join("checkpoint.json");
        let m = file.symlink_metadata().map_err(io)?;
        check(
            m.is_file()
                && m.nlink() == 1
                && m.len() <= MAX
                && m.mode() & 0o077 == 0
                && m.uid() == rustix::process::getuid().as_raw(),
            "unsafe checkpoint",
        )?;
        let mut bytes = vec![];
        File::open(file)
            .and_then(|f| f.take(MAX + 1).read_to_end(&mut bytes))
            .map_err(io)?;
        check(bytes.len() <= MAX as usize, "oversized checkpoint")?;
        let frame: Frame = serde_json::from_slice(&bytes).map_err(|_| "unreadable checkpoint")?;
        check(
            matches!(frame.state.version, 1 | 2)
                && frame.state.entries.len() <= 12
                && hash(&frame.state)? == frame.head,
            "damaged checkpoint",
        )?;
        check(
            !frame
                .state
                .entries
                .iter()
                .any(|e| e.answer.is_some() && e.unusable.is_some()),
            "contradictory checkpoint",
        )?;
        check(frame.state.owner == owner_id(owner)?, "owner mismatch")?;
        if let Some(pin) = expected {
            let head = frame
                .head
                .0
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            check(pin == head, "checkpoint head mismatch")?;
        }
        // A writer that was killed or could not flush may have left a record that a power cut
        // still takes back. Only saving it anew is certain to help, see ADR 0005.
        disk::save(&*disk, dir, &lock.0, "checkpoint.json", &bytes).map_err(io)?;
        Ok(Self {
            disk,
            poisoned: false,
            dir: dir.to_owned(),
            lock,
            frame,
        })
    }
    fn healthy(&self) -> Result<(), String> {
        check(!self.poisoned, "checkpoint I/O failed, reopen store")
    }
    fn sync(&mut self) -> Result<(), String> {
        self.healthy()?;
        self.poisoned = true;
        let s = &mut self.frame.state;
        // Publish the format fence and the fourth proof in the same durable write.
        if s.entries.iter().any(Entry::exhausted) {
            s.version = 2;
        }
        if s.generation != 0 {
            s.previous = Some(self.frame.head)
        }
        s.generation = s.generation.checked_add(1).ok_or("generation overflow")?;
        self.frame.head = hash(s)?;
        let bytes = serde_json::to_vec(&self.frame).map_err(|_| "encoding failed")?;
        check(bytes.len() <= MAX as usize, "checkpoint too large")?;
        disk::save(
            &*self.disk,
            &self.dir,
            &self.lock.0,
            "checkpoint.json",
            &bytes,
        )
        .map_err(io)?;
        self.poisoned = false;
        Ok(())
    }
    pub fn run(&self) -> Id {
        self.frame.state.run
    }
    pub fn head(&self) -> Id {
        self.frame.head
    }
    pub fn belongs_to(&self, project: &Path) -> Result<bool, String> {
        Ok(self.frame.state.project == project_id(project)?)
    }
    pub fn result(&self) -> Option<&Value> {
        if self.poisoned {
            return None;
        }
        self.frame.state.terminal.as_ref()
    }
    pub fn status(&self) -> Value {
        if self.poisoned {
            return json!({"phase":"reload_required"});
        }
        let s = &self.frame.state;
        let mut charged = 0u128;
        let mut pending = vec![];
        let mut unusable = vec![];
        let mut refused = vec![];
        let mut answered = 0;
        for e in &s.entries {
            if e.exhausted() {
                refused.push(json!({"request":e.original,"prompt_hash":e.prompt,"ticket":e.ticket,"reason":format!("refused {} times without being carried out, no attempt is left",e.refusals.len())}));
            }
            if e.refused() {
                continue;
            }
            if let Some(a) = e.reported() {
                charged += u128::from(a.usage.and_then(|u| u.total()).unwrap_or(e.ticket.tokens));
                if let Some(b) = &e.unusable {
                    unusable.push(json!({"request":e.original,"prompt_hash":e.prompt,"ticket":e.ticket,"usage":a.usage,"reason":b.reason}));
                } else {
                    answered += 1;
                }
            } else {
                pending
                    .push(json!({"request":e.original,"prompt_hash":e.prompt,"ticket":e.ticket}));
                charged += u128::from(e.ticket.tokens);
            }
        }
        let phase = if s.overrun() {
            "overrun"
        } else if s.terminal.is_some() {
            "finished"
        } else if !pending.is_empty() {
            "uncertain"
        } else if !unusable.is_empty() {
            "unusable"
        } else if !refused.is_empty() {
            "refused"
        } else if s.paused {
            "paused"
        } else {
            "open"
        };
        json!({"confirmed_no_charge":s.entries.iter().map(|e|e.refusals.len()).sum::<usize>(),"run":s.run,"phase":phase,"generation":s.generation,"head":self.frame.head,"answered":answered,"pending":pending,"unusable":unusable,"refused":refused,"charged_tokens":charged.to_string()})
    }
    pub fn finish(&mut self, card: Value) -> Result<(), String> {
        self.healthy()?;
        let s = &mut self.frame.state;
        check(
            s.terminal.is_none()
                && !s.overrun()
                && s.contract.is_some()
                && s.entries.iter().all(|e| e.answer.is_some()),
            "cannot finalize",
        )?;
        // A fresh diagnostic path may stop sooner than the original run.
        // Never finalize a shorter replay and silently lose paid attempts.
        let calls = card
            .pointer("/result/calls")
            .and_then(Value::as_array)
            .ok_or("missing final dispatches")?;
        check(
            calls.len() == s.entries.len()
                && calls.iter().zip(&s.entries).all(|(call, e)| {
                    e.answer.as_ref().is_some_and(|a| {
                        call["session"] == json!(a.reply.session)
                            && call["prompt_hash"] == json!(e.prompt)
                            && call["response"] == json!(Id::digest(a.reply.body.as_bytes()))
                    })
                }),
            "replay diverged from recorded dispatches",
        )?;
        s.paused = false;
        s.terminal = Some(card);
        self.sync()
    }
    /// Only the trusted parent can supply a recovered original response.
    /// Unusable content settles the account and leaves the call unanswered.
    pub fn reconcile(&mut self, a: Answer) -> Result<(), String> {
        self.record(a.usable())
    }
    fn record(&mut self, receipt: Receipt) -> Result<(), String> {
        self.healthy()?;
        let a = receipt.as_ref().unwrap_or_else(|b| b.reported.as_ref());
        let s = &mut self.frame.state;
        check(s.terminal.is_none(), "finished")?;
        let key = a.reply.request;
        let entry = s
            .entries
            .iter()
            .find(|e| e.original == key)
            .ok_or("unknown request")?;
        check(
            entry.reported().is_none()
                && !entry.refused()
                && entry.ticket.host == a.host
                && entry.ticket.model == a.model
                && a.reply.session.valid()
                && a.reply.provider.len() <= 64
                && a.usage.and_then(|u| u.total()).is_some_and(|v| v > 0)
                && !s.entries.iter().any(|e| {
                    e.reported()
                        .is_some_and(|r| r.reply.session == a.reply.session)
                }),
            "invalid or duplicate receipt",
        )?;
        let entry = s.entries.iter_mut().find(|e| e.original == key).unwrap();
        match receipt {
            Ok(a) => entry.answer = Some(a),
            Err(b) => entry.unusable = Some(b),
        }
        self.sync()
    }
    /// Trusted parent only. A timeout or an HTTP status by itself is insufficient.
    /// The number of earlier refusals never matters here. It only limits another attempt.
    pub fn quota_refusal(&mut self, proof: QuotaProof) -> Result<(), String> {
        self.healthy()?;
        let s = &mut self.frame.state;
        check(
            s.terminal.is_none()
                && !proof.executed
                && proof.charged_tokens == 0
                && proof.evidence.valid()
                && !s
                    .entries
                    .iter()
                    .any(|e| e.refusals.iter().any(|r| r.evidence == proof.evidence)),
            "invalid quota proof",
        )?;
        let e = s
            .entries
            .iter_mut()
            .find(|e| e.original == proof.request)
            .ok_or("unknown request")?;
        check(
            !e.refused()
                && e.reported().is_none()
                && e.ticket.host == proof.host
                && e.ticket.model == proof.model,
            "wrong or repeated quota refusal",
        )?;
        e.refusals.push(proof);
        s.paused = true;
        self.sync()
    }
    pub fn attach<B: Backend>(
        &mut self,
        inner: B,
        project: &Path,
        run: Id,
        allowance: usize,
    ) -> Result<Durable<'_, B>, String> {
        self.healthy()?;
        let s = &self.frame.state;
        check(
            s.run == run && s.project == project_id(project)?,
            "project or run mismatch",
        )?;
        check(s.terminal.is_none(), "finished run, read result")?;
        check(!s.overrun(), "recorded token overrun, dispatch closed")?;
        check(
            s.entries.iter().all(|e| e.unusable.is_none()),
            "unusable reply, its usage is recorded and this run cannot continue",
        )?;
        check(
            !s.entries.iter().any(Entry::exhausted),
            "no attempt left, a call was refused too often and this run cannot continue",
        )?;
        check(
            s.entries.iter().all(|e| e.answer.is_some() || e.refused()),
            "uncertain request, supply original receipt",
        )?;
        check(allowance <= 12, "allowance exceeds 12")?;

        Ok(Durable {
            store: self,
            inner,
            allowance,

            pinned: false,
            grant: None,
            local: None,
        })
    }
}
pub struct Durable<'a, B> {
    store: &'a mut Store,
    inner: B,
    allowance: usize,

    pinned: bool,
    grant: Option<Id>,
    local: Option<Id>,
}
impl<B> Durable<'_, B> {
    pub fn bind_local(mut self, identity: Id) -> Self {
        self.local = Some(identity);
        self
    }
}
impl<B: Backend> Backend for Durable<'_, B> {
    fn parallel(&self) -> bool {
        self.inner.parallel()
    }
    fn pin(&mut self, contract: Id) -> Result<(), String> {
        self.store.healthy()?;
        let mut binary = File::open("/proc/self/exe").map_err(io)?;
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        std::io::copy(&mut binary, &mut h).map_err(io)?;
        let identity = hash(&(
            contract,
            self.parallel(),
            self.local,
            Id(h.finalize().into()),
        ))?;
        let s = &mut self.store.frame.state;
        if let Some(old) = s.contract {
            check(old == identity, "frozen context changed")?
        } else {
            s.contract = Some(identity);
            self.store.sync()?;
        }
        self.pinned = true;
        Ok(())
    }
    fn capacity_at(&self, first: usize, n: usize) -> Result<Permit, String> {
        // Replaying an answered prefix cannot consume RAM slots or quota.
        // Pass one fresh ticket to reserve at zero allowance to persist the pause.
        if self.allowance == 0
            || self
                .store
                .frame
                .state
                .entries
                .get(first)
                .is_some_and(|e| e.answer.is_some())
        {
            return Ok(Permit::serial());
        }
        self.inner.capacity_at(first, n.min(self.allowance))
    }
    fn reserve(&mut self, first: usize, work: &[Invocation<'_>]) -> Result<(), String> {
        self.store.healthy()?;
        let s = &mut self.store.frame.state;
        check(
            self.pinned
                && !s.overrun()
                && self.grant.is_none()
                && first <= s.entries.len()
                && first + work.len() <= 12,
            "invalid checkpoint cursor",
        )?;
        let mut new = vec![];
        let mut retry = vec![];
        for (i, &(t, id, p)) in work.iter().enumerate() {
            let index = first + i;
            let prompt = Id::digest(p.as_bytes());
            if let Some(e) = s.entries.get(index) {
                check(
                    e.ticket == *t && e.prompt == prompt && (e.answer.is_some() || e.refused()),
                    "replay input mismatch",
                )?;
                if e.refused() {
                    retry.push((
                        index,
                        hash(&(
                            s.nonce,
                            s.run,
                            index,
                            id,
                            prompt,
                            t,
                            e.original,
                            e.refusals.len(),
                        ))?,
                    ));
                }
            } else {
                let original = hash(&(s.nonce, s.run, index, id, prompt, t))?;
                new.push(Entry {
                    refusals: vec![],
                    ticket: t.clone(),
                    prompt,
                    original,
                    answer: None,
                    unusable: None,
                });
            }
        }
        let count = new.len() + retry.len();
        if count > self.allowance {
            if !s.paused {
                s.paused = true;
                self.store.sync()?;
            }
            return Err("local allowance exhausted".into());
        }
        if count > 0 {
            self.allowance -= count;
            for (index, id) in retry {
                s.entries[index].original = id;
            }
            s.paused = false;
            s.entries.extend(new);
            self.store.sync()?;
        }
        self.grant = Some(hash(&(first, work))?);
        Ok(())
    }
    fn batch(&mut self, first: usize, work: &[Invocation<'_>]) -> Vec<Result<Answer, Failure>> {
        if self.store.poisoned
            || !self
                .grant
                .take()
                .is_some_and(|id| hash(&(first, work)) == Ok(id))
        {
            return work
                .iter()
                .map(|_| Err("missing or invalid durable reservation".into()))
                .collect();
        }
        let mut failure = None;
        let mut i = 0;
        while i < work.len() {
            if self.store.frame.state.entries[first + i].answer.is_some() {
                i += 1;
                continue;
            }
            let start = i;
            let mut fresh = vec![];
            while i < work.len() && self.store.frame.state.entries[first + i].answer.is_none() {
                fresh.push((
                    work[i].0,
                    self.store.frame.state.entries[first + i].original,
                    work[i].2,
                ));
                i += 1;
            }
            let store = &mut self.store;
            if let Err(reason) = self.inner.deliver(first + start, &fresh, &mut |receipt| {
                store.record(receipt.and_then(Answer::usable))
            }) {
                if store.poisoned {
                    return work.iter().map(|_| Err(reason.clone().into())).collect();
                }
                failure = Some(reason);
                break;
            }
            // Send nothing more once a call of this batch stays unanswered.
            if self.store.frame.state.entries[first + start..first + i]
                .iter()
                .any(|e| e.answer.is_none())
            {
                break;
            }
        }
        work.iter()
            .enumerate()
            .map(|(i, (_, id, _))| {
                let entry = &self.store.frame.state.entries[first + i];
                if let Some(mut bill) = entry.unusable.clone() {
                    bill.reported.reply.request = *id;
                    return Err(bill.into());
                }
                let mut a = entry
                    .answer
                    .clone()
                    .ok_or_else(|| failure.clone().unwrap_or_else(|| "response missing".into()))?;
                a.reply.request = *id;
                Ok(a)
            })
            .collect()
    }
    fn call(&mut self, _: &Ticket, _: Id, _: &str) -> Result<Answer, Failure> {
        Err("durable reservation required".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };
    #[test]
    fn private_single_writer() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("state");
        let project = root.path().join("src");
        fs::create_dir(&project).unwrap();
        let run = Id::digest(b"run");
        assert!(Store::create(&project.join("unsafe"), &project, "a", run).is_err());
        let s = Store::create(&dir, &project, "a", run).unwrap();
        assert!(Store::open(&dir, "a").is_err());
        drop(s);
        let link = root.path().join("link");
        symlink(&dir, &link).unwrap();
        assert!(Store::open(&link, "a").is_err());
        let file = dir.join("checkpoint.json");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(Store::open(&dir, "a").is_err());
    }

    #[test]
    fn a_closed_store_is_free_although_a_child_still_holds_a_copy() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("state");
        let project = root.path().join("src");
        fs::create_dir(&project).unwrap();
        let s = Store::create(&dir, &project, "a", Id::digest(b"run")).unwrap();
        // A child process holds such a copy between its fork and its exec.
        let _copy = s.lock.0.try_clone().unwrap();
        assert!(Store::open(&dir, "a").is_err());
        drop(s);
        Store::open(&dir, "a").unwrap();
    }

    #[test]
    fn failed_persist_requires_reload() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("state");
        let project = root.path().join("src");
        fs::create_dir(&project).unwrap();
        let mut s = Store::create(&dir, &project, "a", Id::digest(b"run")).unwrap();
        let head = s.head();
        let moved = root.path().join("moved");
        fs::rename(&dir, &moved).unwrap();
        assert!(s.sync().is_err());
        fs::rename(&moved, &dir).unwrap();
        assert!(s.sync().is_err());
        assert_eq!(s.status()["phase"], "reload_required");
        drop(s);
        assert_eq!(Store::open(&dir, "a").unwrap().head(), head);
    }
}
