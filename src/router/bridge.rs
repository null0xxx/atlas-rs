//! A parent host supplies one fresh response per NDJSON request. The parent
//! owns authentication, endpoint isolation, cancellation and stream deadlines.
use super::*;
use std::io::{BufRead, Read, Write};

pub struct Bridge<R, W> {
    pub parallel: bool,
    pub input: R,
    pub output: W,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Received {
    host: Host,
    model: String,
    request: Id,
    session: Id,
    usage: Option<Usage>,
    body: String,
}
impl<R: BufRead, W: Write> Backend for Bridge<R, W> {
    fn call(&mut self, ticket: &Ticket, id: Id, prompt: &str) -> Result<Answer, Failure> {
        let packet = serde_json::json!({"type":"atlas.dispatch.v1","ticket":ticket,"request":id,"prompt":prompt});
        writeln!(self.output, "{packet}")
            .and_then(|_| self.output.flush())
            .map_err(|_| "host write")?;
        Ok(self.receive()?)
    }
    fn parallel(&self) -> bool {
        self.parallel
    }
    fn capacity(&self, n: usize) -> Result<crate::weave::Permit, String> {
        if self.parallel {
            crate::weave::admit(n)
        } else {
            Ok(crate::weave::Permit::serial())
        }
    }
    fn deliver(
        &mut self,
        _first: usize,
        work: &[Invocation<'_>],
        save: &mut dyn FnMut(Receipt) -> Result<(), String>,
    ) -> Result<(), String> {
        if let [(t, id, p)] = work {
            return save(Failure::separate(self.call(t, *id, p))?);
        }
        let mut pending: BTreeSet<_> = work.iter().map(|(_, id, _)| *id).collect();
        let packet = serde_json::json!({"type":"atlas.wave.v1","worker_mib":crate::weave::WORKER_MIB,"items":work.iter().map(|(t,id,p)|serde_json::json!({"ticket":t,"request":id,"prompt":p})).collect::<Vec<_>>()});
        writeln!(self.output, "{packet}")
            .and_then(|_| self.output.flush())
            .map_err(|_| "host write")?;
        let mut rejected = None;
        for _ in work {
            let a = self.receive()?;
            if !pending.remove(&a.reply.request) {
                return Err("invalid or incomplete wave".into());
            }
            if let Err(e) = save(Ok(a)) {
                rejected.get_or_insert(e);
            }
        }
        rejected.map_or(Ok(()), Err)
    }
    fn batch(&mut self, first: usize, work: &[Invocation<'_>]) -> Vec<Result<Answer, Failure>> {
        let mut rows = BTreeMap::new();
        let result = self.deliver(first, work, &mut |receipt| {
            let (id, row) = match receipt {
                Ok(a) => (a.reply.request, Ok(a)),
                Err(b) => (b.reported.reply.request, Err(b.into())),
            };
            rows.insert(id, row);
            Ok(())
        });
        let missing = result.err().unwrap_or_else(|| "missing reply".into());
        work.iter()
            .map(|(_, id, _)| {
                rows.remove(id)
                    .unwrap_or_else(|| Err(missing.clone().into()))
            })
            .collect()
    }
}
impl<R: BufRead, W: Write> Bridge<R, W> {
    pub fn receive(&mut self) -> Result<Answer, String> {
        let mut buf = vec![];
        (&mut self.input)
            .take(MAX_REPORT as u64 + 1)
            .read_until(b'\n', &mut buf)
            .map_err(|_| "host read")?;
        if buf.len() > MAX_REPORT || buf.last() != Some(&b'\n') {
            return Err("incomplete or oversized host response".into());
        }
        let r: Received = serde_json::from_slice(&buf).map_err(|_| "invalid host response")?;
        Ok(Answer {
            host: r.host,
            model: r.model,
            usage: r.usage,
            reply: Reply {
                request: r.request,
                session: r.session,
                provider: String::new(),
                body: r.body,
            },
        })
    }
}
