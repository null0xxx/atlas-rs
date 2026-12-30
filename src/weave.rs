//! Bounded fork/join for trusted adapters. Workers only return proposals.
use crate::{
    Id, execution,
    router::{Answer, Backend, Failure, Invocation, Receipt, Ticket},
};
use std::{fs::File, thread};
pub const WORKER_MIB: u64 = 1024;
pub const KEEP_FREE_MIB: u64 = 3072;
pub const MAX_WIDTH: usize = 3;
pub(crate) fn usable(available_mib: u64) -> u64 {
    available_mib.saturating_sub((available_mib / 4).clamp(512, KEEP_FREE_MIB))
}
pub fn width(ready: usize, available_mib: u64) -> usize {
    ready
        .min(MAX_WIDTH)
        .min((usable(available_mib) / WORKER_MIB) as usize)
}
pub struct Permit {
    width: usize,
    worker_mib: u64,
    _lock: Option<File>,
}
impl Permit {
    pub(crate) fn serial() -> Self {
        Self {
            width: 1,
            worker_mib: 0,
            _lock: None,
        }
    }
    #[cfg(test)]
    pub(crate) fn of(width: usize) -> Self {
        Self {
            width,
            ..Self::serial()
        }
    }
    pub fn width(&self) -> usize {
        self.width
    }
}
pub trait Worker: Sync {
    fn allocate(&self, _mib: u64) {}
    /// Checked under the admission lock, before any call is reserved.
    fn ready(&self) -> Result<(), String> {
        Ok(())
    }
    fn run(&self, index: usize, t: &Ticket, id: Id, prompt: &str) -> Result<Answer, Failure>;
}
pub struct Weave<W>(pub W);
impl<W: Worker> Backend for Weave<W> {
    fn parallel(&self) -> bool {
        true
    }
    fn capacity(&self, ready: usize) -> Result<Permit, String> {
        let permit = admit(ready)?;
        self.0.ready()?;
        self.0.allocate(permit.worker_mib);
        Ok(permit)
    }
    fn call(&mut self, _: &Ticket, _: Id, _: &str) -> Result<Answer, Failure> {
        Err("use routed Weave batches".into())
    }
    // Save each completed worker before waiting on slower siblings.
    fn deliver(
        &mut self,
        first: usize,
        work: &[Invocation<'_>],
        save: &mut dyn FnMut(Receipt) -> Result<(), String>,
    ) -> Result<(), String> {
        let worker = &self.0;
        thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::channel();
            let mut handles = vec![];
            let mut failure = None;
            for (i, &(ticket, id, prompt)) in work.iter().enumerate() {
                let sender = tx.clone();
                match thread::Builder::new().spawn_scoped(scope, move || {
                    let _ = sender.send(worker.run(first + i + 1, ticket, id, prompt));
                }) {
                    Ok(h) => handles.push(h),
                    Err(_) => failure = Some("worker spawn failed".to_string()),
                }
            }
            drop(tx);
            let mut write = Ok(());
            for result in rx {
                match Failure::separate(result) {
                    Ok(receipt) => {
                        let result = save(receipt);
                        if write.is_ok() {
                            write = result;
                        }
                    }
                    Err(e) => failure = Some(e),
                }
            }
            for handle in handles {
                if handle.join().is_err() {
                    failure = Some("worker panic".into());
                }
            }
            write?;
            failure.map_or(Ok(()), Err)
        })
    }
    fn batch(&mut self, first: usize, work: &[Invocation<'_>]) -> Vec<Result<Answer, Failure>> {
        let worker = &self.0;
        thread::scope(|scope| {
            let threads = work
                .iter()
                .enumerate()
                .map(|(i, &(ticket, id, prompt))| {
                    thread::Builder::new()
                        .spawn_scoped(scope, move || worker.run(first + i + 1, ticket, id, prompt))
                })
                .collect::<Vec<_>>();
            threads
                .into_iter()
                .map(|result| match result {
                    Err(_) => Err("thread launch failed".into()),
                    Ok(handle) => handle.join().unwrap_or_else(|_| Err("worker panic".into())),
                })
                .collect()
        })
    }
}
pub(crate) fn admit(ready: usize) -> Result<Permit, String> {
    wait_for_slot(
        || Ok((execution::acquire()?, crate::governor::sample(ready)?)),
        || thread::sleep(std::time::Duration::from_secs(1)),
        60,
    )
}
fn wait_for_slot(
    mut sample: impl FnMut() -> Result<(File, crate::governor::Decision), String>,
    mut wait: impl FnMut(),
    retries: usize,
) -> Result<Permit, String> {
    for attempt in 0..=retries {
        let (lock, decision) = sample()?;
        if std::env::var_os("ATLAS_RESOURCE_TRACE").is_some() {
            eprintln!(
                "Atlas resources {}",
                serde_json::to_string(&decision).unwrap()
            );
        }
        if decision.width > 0 {
            return Ok(Permit {
                width: decision.width,
                worker_mib: decision.worker_mib,
                _lock: Some(lock),
            });
        }
        if attempt == retries || !decision.retryable {
            break;
        }
        drop(lock);
        if attempt == 0 {
            eprintln!("Atlas waiting for memory before reserving calls");
        }
        wait();
    }
    Err("insufficient Weave headroom".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        agents::{Reply, Role},
        router::{Host, Usage},
    };
    use std::sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering},
    };
    #[test]
    fn free_floor_and_width() {
        for (mib, jobs) in [
            (0, 0),
            (1535, 0),
            (1536, 1),
            (2048, 1),
            (2729, 1),
            (2730, 2),
            (4094, 2),
            (4096, 3),
            (u64::MAX, 3),
        ] {
            assert_eq!(width(6, mib), jobs);
        }
        assert_eq!(width(0, 8192), 0);
        assert_eq!(width(1, 8192), 1);
    }
    #[test]
    fn pressure_releases_lock_then_rechecks_before_dispatch() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let mut samples = 0;
        let mut waits = 0;
        let sample = || {
            samples += 1;
            let f = File::open(tmp.path()).unwrap();
            f.try_lock().unwrap();
            Ok((
                f,
                crate::governor::decide(2, 8192, 0, 7168, if samples == 1 { 2500 } else { 0 }),
            ))
        };
        let p = wait_for_slot(
            sample,
            || {
                File::open(tmp.path()).unwrap().try_lock().unwrap();
                waits += 1;
            },
            2,
        )
        .unwrap();
        assert_eq!((samples, waits, p.width(), p.worker_mib), (2, 1, 2, 3072));
        assert!(File::open(tmp.path()).unwrap().try_lock().is_err());
        drop(p);
        for (budget, expected) in [(0, 0), (7168, 2)] {
            let mut n = 0;
            assert!(
                wait_for_slot(
                    || Ok((
                        File::open(tmp.path()).unwrap(),
                        crate::governor::decide(1, 512, 0, budget, 0)
                    )),
                    || n += 1,
                    2
                )
                .is_err()
            );
            assert_eq!(n, expected);
        }
    }
    struct Concurrent {
        started: Barrier,
        finished: AtomicUsize,
        fail: bool,
    }
    impl Worker for Concurrent {
        fn run(&self, i: usize, t: &Ticket, id: Id, _: &str) -> Result<Answer, Failure> {
            self.started.wait();
            if i == 1 && self.fail {
                return Err("simulated failure".into());
            }
            self.finished.fetch_add(1, Ordering::SeqCst);
            Ok(Answer {
                host: t.host,
                model: t.model.clone(),
                usage: Some(Usage {
                    input: 1,
                    output: 1,
                    cache_write: 0,
                    cache_read: 0,
                }),
                reply: Reply {
                    request: id,
                    session: id,
                    provider: "test".into(),
                    body: i.to_string(),
                },
            })
        }
    }
    #[test]
    fn three_workers_join_even_on_error() {
        let t = Ticket {
            role: Role::EliteCoder,
            host: Host::Claude,
            model: "test".into(),
            family: "test".into(),
            tokens: 10,
        };
        let work = [1, 2, 3].map(|x| (&t, Id::digest(&[x]), "p"));
        for fail in [true, false] {
            let mut b = Weave(Concurrent {
                started: Barrier::new(3),
                finished: AtomicUsize::new(0),
                fail,
            });
            let out = b.batch(0, &work);
            assert_eq!(
                b.0.finished.load(Ordering::SeqCst),
                if fail { 2 } else { 3 }
            );
            assert_eq!(out[0].is_err(), fail);
            assert_eq!(out[1].as_ref().unwrap().reply.body, "2");
            assert_eq!(out[2].as_ref().unwrap().reply.body, "3");
        }
    }

    #[test]
    fn durable_wave_retries_only_proven_unexecuted_peer() {
        use crate::recovery::{QuotaProof, Store};
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        std::fs::create_dir(&project).unwrap();
        let dir = temp.path().join("run");
        let run = Id::digest(b"run");
        let t = Ticket {
            role: Role::EliteCoder,
            host: Host::Claude,
            model: "test".into(),
            family: "test".into(),
            tokens: 10,
        };
        let work = [1, 2, 3].map(|x| (&t, Id::digest(&[x]), "p"));
        let workers = |n, fail| {
            Weave(Concurrent {
                started: Barrier::new(n),
                finished: AtomicUsize::new(0),
                fail,
            })
        };
        {
            let mut store = Store::create(&dir, &project, "owner", run).unwrap();
            let mut b = store.attach(workers(3, true), &project, run, 3).unwrap();
            b.pin(run).unwrap();
            b.reserve(0, &work).unwrap();
            let out = b.batch(0, &work);
            assert!(out[0].is_err() && out[1].is_ok() && out[2].is_ok());
            assert!(b.batch(0, &work).iter().all(Result::is_err));
            assert_eq!(store.status()["answered"], 2);
        }
        let mut store = Store::open(&dir, "owner").unwrap();
        let key = serde_json::from_value(store.status()["pending"][0]["request"].clone()).unwrap();
        store
            .quota_refusal(QuotaProof {
                request: key,
                host: t.host,
                model: t.model.clone(),
                executed: false,
                charged_tokens: 0,
                evidence: Id::digest(b"verified"),
            })
            .unwrap();
        let mut b = store.attach(workers(1, false), &project, run, 1).unwrap();
        b.pin(run).unwrap();
        b.reserve(0, &work).unwrap();
        let out = b.batch(0, &work);
        for (i, a) in out.into_iter().enumerate() {
            let reply = a.unwrap().reply;
            assert_eq!(reply.request, work[i].1);
            assert_eq!(reply.body, (i + 1).to_string());
        }
        assert_eq!(store.status()["charged_tokens"], "6");
    }

    #[test]
    fn rejected_save_still_drains_the_wave() {
        let mut b = Weave(Concurrent {
            started: Barrier::new(3),
            finished: AtomicUsize::new(0),
            fail: false,
        });
        let t = Ticket {
            role: Role::EliteCoder,
            host: Host::Claude,
            model: "test".into(),
            family: "test".into(),
            tokens: 10,
        };
        let work = [1, 2, 3].map(|x| (&t, Id::digest(&[x]), "p"));
        let mut count = 0;
        assert!(
            b.deliver(0, &work, &mut |_| {
                count += 1;
                if count == 1 {
                    Err("first".into())
                } else {
                    Ok(())
                }
            })
            .is_err()
        );
        assert_eq!(count, 3);
    }
    #[test]
    fn charged_overrun_is_not_resumable() {
        use crate::recovery::Store;
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        std::fs::create_dir(&project).unwrap();
        let dir = temp.path().join("run");
        let run = Id::digest(b"run");
        let t = Ticket {
            role: Role::EliteCoder,
            host: Host::Claude,
            model: "test".into(),
            family: "test".into(),
            tokens: 1,
        };
        let work = [(&t, run, "p")];
        let worker = || {
            Weave(Concurrent {
                started: Barrier::new(1),
                finished: AtomicUsize::new(0),
                fail: false,
            })
        };
        {
            let mut store = Store::create(&dir, &project, "owner", run).unwrap();
            let mut b = store.attach(worker(), &project, run, 1).unwrap();
            b.pin(run).unwrap();
            b.reserve(0, &work).unwrap();
            assert!(b.batch(0, &work)[0].is_ok());
        }
        let mut store = Store::open(&dir, "owner").unwrap();
        assert_eq!(store.status()["charged_tokens"], "2");
        assert_eq!(store.status()["phase"], "overrun");
        assert!(store.attach(worker(), &project, run, 1).is_err());
    }
}
