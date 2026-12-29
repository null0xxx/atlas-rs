//! Bounded fork/join for trusted adapters. Workers only return proposals.
use crate::{
    Id, execution,
    router::{Answer, Backend, Invocation, Ticket},
};
use std::{fs::File, thread};
pub const WORKER_MIB: u64 = 1024;
pub const KEEP_FREE_MIB: u64 = 3072;
pub const MAX_WIDTH: usize = 3;
pub fn width(ready: usize, available_mib: u64) -> usize {
    ready
        .min(MAX_WIDTH)
        .min((available_mib.saturating_sub(KEEP_FREE_MIB) / WORKER_MIB) as usize)
}
pub struct Permit {
    width: usize,
    _lock: Option<File>,
}
impl Permit {
    pub(crate) fn serial() -> Self {
        Self {
            width: 1,
            _lock: None,
        }
    }
    pub fn width(&self) -> usize {
        self.width
    }
}
pub trait Worker: Sync {
    fn run(&self, index: usize, t: &Ticket, id: Id, prompt: &str) -> Result<Answer, String>;
}
pub struct Weave<W>(pub W);
impl<W: Worker> Backend for Weave<W> {
    fn parallel(&self) -> bool {
        true
    }
    fn capacity(&self, ready: usize) -> Result<Permit, String> {
        admit(ready)
    }
    fn call(&mut self, _: &Ticket, _: Id, _: &str) -> Result<Answer, String> {
        Err("use routed Weave batches".into())
    }
    // Save each completed worker before waiting on slower siblings.
    fn deliver(
        &mut self,
        first: usize,
        work: &[Invocation<'_>],
        save: &mut dyn FnMut(Answer) -> Result<(), String>,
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
                match result {
                    Ok(a) => {
                        let result = save(a);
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
    fn batch(&mut self, first: usize, work: &[Invocation<'_>]) -> Vec<Result<Answer, String>> {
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
    let lock = execution::acquire()?;
    let decision = crate::governor::sample(ready)?;
    let n = decision.width;
    if std::env::var_os("ATLAS_RESOURCE_TRACE").is_some() {
        eprintln!(
            "Atlas resources {}",
            serde_json::to_string(&decision).unwrap()
        );
    }
    if n == 0 {
        return Err("insufficient Weave headroom".into());
    }
    Ok(Permit {
        width: n,
        _lock: Some(lock),
    })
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
            (3071, 0),
            (4095, 0),
            (4096, 1),
            (5119, 1),
            (5120, 2),
            (6144, 3),
            (u64::MAX, 3),
        ] {
            assert_eq!(width(6, mib), jobs);
        }
        assert_eq!(width(0, 8192), 0);
        assert_eq!(width(1, 8192), 1);
    }
    struct Concurrent {
        started: Barrier,
        finished: AtomicUsize,
        fail: bool,
    }
    impl Worker for Concurrent {
        fn run(&self, i: usize, t: &Ticket, id: Id, _: &str) -> Result<Answer, String> {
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
