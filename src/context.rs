//! One job, one frozen public source projection. No agent-writable memory.
use crate::{Id, agents::Role};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::File,
    io::Write,
    os::unix::fs::FileExt,
    path::Path,
};

pub mod secrets;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub file: String,
    pub start: usize,
    pub end: usize,
    pub hash: Id,
    pub roles: BTreeSet<Role>,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic: Option<crate::semantic::Focus>,
    pub spans: Vec<Span>,
    pub queries: BTreeMap<Role, String>,
    pub cache_bytes: usize,
    pub extra_per_call: usize,
    pub extra_total: usize,
}
#[derive(Debug, Serialize, PartialEq)]
pub struct Decision {
    pub file: String,
    pub start: usize,
    pub end: usize,
    pub hash: Id,
    pub score: usize,
    pub reason: &'static str,
}
#[derive(Debug, Default, Serialize)]
pub struct Stats {
    pub hits: usize,
    pub misses: usize,
    pub evictions: usize,
    pub peak_payload: usize,
    pub stored_bytes: usize,
    pub extra_bytes: usize,
}
pub struct Packet {
    pub prompt: String,
    pub decisions: Vec<Decision>,
}
pub struct Memory<'a> {
    scope: Id,
    policy: &'a Policy,
    store: Option<File>,
    offsets: Vec<u64>,
    cache: VecDeque<(Id, Box<str>)>,
    resident: usize,
    stats: Stats,
}
fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|x| x.len() > 1)
        .map(str::to_lowercase)
        .collect()
}
fn check(ok: bool, msg: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(msg.to_owned()) }
}
impl<'a> Memory<'a> {
    /// Offline packet inspection. No transport or evidence authority.
    pub fn preview(project: &Path, policy: &'a Policy) -> Result<Self, String> {
        let copy = crate::execution::snapshot::take(project).map_err(|e| e.to_string())?;
        Self::for_tree(copy.dir.path(), copy.tree, copy.tree, policy)
    }
    pub fn inspect(&mut self, role: Role, prefix: &str, data: Value) -> Result<Packet, String> {
        self.pack(self.scope, role, prefix, data, 32768)
    }
    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    /// Called on the host's private snapshot, before adding hidden tests.
    #[cfg(test)]
    pub(crate) fn open(root: &Path, scope: Id, p: &'a Policy) -> Result<Self, String> {
        Self::for_tree(root, scope, scope, p)
    }
    pub(crate) fn for_tree(
        root: &Path,
        scope: Id,
        tree: Id,
        p: &'a Policy,
    ) -> Result<Self, String> {
        check(
            p.semantic.as_ref().is_none_or(|s| s.valid(tree)),
            "invalid or stale semantic context",
        )?;
        check(
            scope.0 != [0; 32]
                && p.spans.len() <= 128
                && p.cache_bytes <= 262144
                && p.extra_per_call <= 16384
                && p.extra_total <= 262144
                && p.queries.values().all(|q| q.len() <= 1024),
            "invalid memory policy",
        )?;
        let mut offsets = vec![];
        let mut stats = Stats::default();
        let mut store = None;
        let mut seen = BTreeSet::new();
        for s in &p.spans {
            check(
                !s.roles.is_empty()
                    && s.roles.iter().all(|r| p.queries.contains_key(r))
                    && s.file.ends_with(".py")
                    && s.file.len() <= 120
                    && s.file
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.".contains(&b))
                    && s.end > s.start
                    && s.end - s.start <= 8192
                    && s.end <= 1048576
                    && seen.insert((&s.file, s.start, s.end)),
                "invalid public span",
            )?;
            let dir = root.join("scripts");
            let path = dir.join(&s.file);
            check(
                dir.symlink_metadata().is_ok_and(|m| m.is_dir())
                    && path
                        .symlink_metadata()
                        .is_ok_and(|m| m.is_file() && m.len() <= 1048576),
                "source denied",
            )?;
            let mut bytes = vec![0; s.end - s.start];
            File::open(path)
                .and_then(|f| f.read_exact_at(&mut bytes, s.start as u64))
                .map_err(|_| "source range")?;
            check(
                Id::digest(&bytes) == s.hash && std::str::from_utf8(&bytes).is_ok(),
                "stale or invalid span",
            )?;
            offsets.push(stats.stored_bytes as u64);
            stats.stored_bytes += bytes.len();
            if store.is_none() {
                store = Some(tempfile::tempfile().map_err(|_| "context storage")?);
            }
            store
                .as_mut()
                .unwrap()
                .write_all(&bytes)
                .map_err(|_| "context storage")?;
        }
        Ok(Self {
            scope,
            policy: p,
            store,
            offsets,
            cache: VecDeque::new(),
            resident: 0,
            stats,
        })
    }
    pub(crate) fn into_stats(self) -> Stats {
        self.stats
    }
    fn load(&mut self, i: usize) -> Result<String, String> {
        let s = &self.policy.spans[i];
        let text = if let Some(pos) = self.cache.iter().position(|(h, _)| *h == s.hash) {
            let entry = self.cache.remove(pos).unwrap();
            let text = entry.1.to_string();
            self.cache.push_back(entry);
            self.stats.hits += 1;
            text
        } else {
            let mut bytes = vec![0; s.end - s.start];
            self.store
                .as_ref()
                .ok_or("missing memory")?
                .read_exact_at(&mut bytes, self.offsets[i])
                .map_err(|_| "context read")?;
            let text = String::from_utf8(bytes).map_err(|_| "context encoding")?;
            self.stats.misses += 1;
            if text.len() <= self.policy.cache_bytes {
                while self.resident + text.len() > self.policy.cache_bytes {
                    self.resident -= self.cache.pop_front().unwrap().1.len();
                    self.stats.evictions += 1;
                }
                self.resident += text.len();
                self.stats.peak_payload = self.stats.peak_payload.max(self.resident);
                self.cache.push_back((s.hash, text.as_str().into()));
            }
            text
        };
        check(Id::digest(text.as_bytes()) == s.hash, "corrupt context")?;
        Ok(text)
    }
    pub(crate) fn pack(
        &mut self,
        scope: Id,
        role: Role,
        prefix: &str,
        mut data: Value,
        limit: usize,
    ) -> Result<Packet, String> {
        check(scope == self.scope, "wrong context scope")?;
        check(
            data.is_object()
                && data.get("public_source").is_none()
                && data.get("semantic_context").is_none(),
            "invalid envelope",
        )?;
        let mut prompt = format!("{prefix}{data}");
        let base = prompt.len();
        check(base <= limit, "dispatch budget exhausted")?;
        let cap = limit.min(
            base + self
                .policy
                .extra_per_call
                .min(self.policy.extra_total - self.stats.extra_bytes),
        );
        if let Some(focus) = &self.policy.semantic {
            let overhead =
                r#""semantic_context":"#.len() + usize::from(!data.as_object().unwrap().is_empty());
            data["semantic_context"] = focus.packet(role, cap.saturating_sub(base + overhead))?;
            prompt = format!("{prefix}{data}");
            check(prompt.len() <= cap, "semantic context budget exhausted")?;
        }
        let mut decisions = vec![];
        let Some(query) = self.policy.queries.get(&role) else {
            self.stats.extra_bytes += prompt.len() - base;
            return Ok(Packet { prompt, decisions });
        };
        let terms = words(query);
        let mut ranked = vec![];
        for (i, s) in self.policy.spans.iter().enumerate() {
            if !s.roles.contains(&role) {
                continue;
            }
            let score = terms.intersection(&words(&self.load(i)?)).count();
            ranked.push((std::cmp::Reverse(score), &s.file, s.start, s.end, i));
        }
        ranked.sort();
        let mut included = BTreeSet::new();
        data["public_source"] = json!([]);
        for (std::cmp::Reverse(score), _, _, _, i) in ranked {
            let s = &self.policy.spans[i];
            let reason = if score == 0 {
                "no_match"
            } else if included.contains(&s.hash) {
                "duplicate"
            } else {
                let text = self.load(i)?;
                data["public_source"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"file":s.file,"start":s.start,"text":text}));
                let next = format!("{prefix}{data}");
                if next.len() <= cap {
                    prompt = next;
                    included.insert(s.hash);
                    "included"
                } else {
                    data["public_source"].as_array_mut().unwrap().pop();
                    "budget"
                }
            };
            decisions.push(Decision {
                file: s.file.clone(),
                start: s.start,
                end: s.end,
                hash: s.hash,
                score,
                reason,
            });
        }
        self.stats.extra_bytes += prompt.len() - base;
        Ok(Packet { prompt, decisions })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Role::*;
    fn sample() -> (tempfile::TempDir, Policy, Id) {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join("scripts")).unwrap();
        let mut p = Policy {
            cache_bytes: 10,
            extra_per_call: 512,
            extra_total: 4096,
            ..Default::default()
        };
        p.queries.insert(CorrectnessCritic, "alpha".into());
        for (file, src) in [
            ("z.py", "alpha \n\""),
            ("a.py", "alpha ღ"),
            ("x.py", "alpha ღ"),
            ("w.py", "beta"),
        ] {
            std::fs::write(tmp.path().join("scripts").join(file), src).unwrap();
            p.spans.push(Span {
                file: file.into(),
                start: 0,
                end: src.len(),
                hash: Id::digest(src.as_bytes()),
                roles: [CorrectnessCritic].into(),
            });
        }
        (tmp, p, Id::digest(b"task"))
    }
    #[test]
    fn survives_eviction_and_order_changes() {
        let (dir, mut p, id) = sample();
        let mut m = Memory::open(dir.path(), id, &p).unwrap();
        let pack = |m: &mut Memory| {
            m.inspect(CorrectnessCritic, "", json!({"required":"pin"}))
                .unwrap()
        };
        let a = pack(&mut m);
        assert_eq!(a.prompt, pack(&mut m).prompt);
        assert!(m.stats.evictions > 0 && m.stats.peak_payload <= 10);
        assert_eq!(
            a.decisions.iter().map(|x| x.reason).collect::<Vec<_>>(),
            ["included", "duplicate", "included", "no_match"]
        );
        drop(m);
        p.spans.reverse();
        p.cache_bytes = 0;
        let mut m = Memory::open(dir.path(), id, &p).unwrap();
        let b = pack(&mut m);
        assert_eq!(a.decisions, b.decisions);
        assert_eq!(a.prompt, b.prompt);
        assert_eq!(m.stats.peak_payload, 0);
    }
    #[test]
    fn exact_serialized_budget_and_no_pin_loss() {
        let (dir, mut p, id) = sample();
        let data = json!({"pin":"\n\\\"ღ"});
        let n = data.to_string().len() + 2;
        let mut m = Memory::open(dir.path(), id, &p).unwrap();
        assert!(
            m.pack(id, CorrectnessCritic, "xx", data.clone(), n - 1)
                .is_err()
        );
        let exact = m
            .pack(id, CorrectnessCritic, "xx", data.clone(), n)
            .unwrap();
        assert_eq!(exact.prompt, format!("xx{data}"));
        assert!(exact.decisions.iter().any(|x| x.reason == "budget"));
        let a = m.inspect(CorrectnessCritic, "", data.clone()).unwrap();
        let cost = a.prompt.len() - data.to_string().len();
        drop(m);
        p.extra_total = cost;
        let mut m = Memory::open(dir.path(), id, &p).unwrap();
        assert_eq!(
            m.inspect(CorrectnessCritic, "", data.clone())
                .unwrap()
                .prompt,
            a.prompt
        );
        assert_eq!(
            m.inspect(CorrectnessCritic, "", data.clone())
                .unwrap()
                .prompt,
            data.to_string()
        );
        assert_eq!(m.stats.extra_bytes, cost);
    }
    #[test]
    fn role_scope_and_corruption() {
        let (dir, mut p, id) = sample();
        p.queries.insert(EliteCoder, "alpha".into());
        let mut m = Memory::open(dir.path(), id, &p).unwrap();
        let none = m.inspect(EliteCoder, "", json!({})).unwrap();
        assert_eq!(none.prompt, "{}");
        assert!(none.decisions.is_empty());
        assert_eq!(m.stats.misses, 0);
        assert!(
            m.pack(Id::digest(b"other"), CorrectnessCritic, "", json!({}), 999)
                .is_err()
        );
        m.store.as_ref().unwrap().write_at(b"!", 0).unwrap();
        assert!(m.inspect(CorrectnessCritic, "", json!({})).is_err());
    }
    #[test]
    fn source_validation_and_frozen_copy() {
        let (dir, mut p, id) = sample();
        let mut m = Memory::open(dir.path(), id, &p).unwrap();
        std::fs::write(dir.path().join("scripts/z.py"), "other!!!").unwrap();
        assert!(Memory::open(dir.path(), id, &p).is_err());
        assert!(
            !m.inspect(CorrectnessCritic, "", json!({}))
                .unwrap()
                .prompt
                .contains("other")
        );
        p.spans[0].file = "../tests/test.py".into();
        assert!(Memory::open(dir.path(), id, &p).is_err());
    }
    #[test]
    fn compact_only_removes_transport_metadata() {
        let mut data = json!({"goal":"preimage","changes":[{"original":"old","replacement":"new","preimage":[9]}],"prerequisites":[{"file":"a","preimage":[7]}],"context":{"preimage":"literal"}});
        crate::agents::compact_data(&mut data);
        assert_eq!(
            data,
            json!({"goal":"preimage","changes":[{"original":"old","replacement":"new"}],"prerequisites":[{"file":"a"}],"context":{"preimage":"literal"}})
        );
    }
}

#[test]
fn largest_catalog_stays_bounded() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("scripts")).unwrap();
    let mut blob = String::new();
    let mut p = Policy {
        cache_bytes: 16384,
        extra_per_call: 9000,
        extra_total: 9000,
        ..Default::default()
    };
    let role = Role::SecurityCritic;
    p.queries.insert(role, "resource".into());
    for i in 0..128 {
        let part = format!("{:<8192}", format!("resource {i}"));
        let start = blob.len();
        blob.push_str(&part);
        p.spans.push(Span {
            file: "a.py".into(),
            start,
            end: blob.len(),
            hash: Id::digest(part.as_bytes()),
            roles: [role].into(),
        });
    }
    std::fs::write(dir.path().join("scripts/a.py"), blob).unwrap();
    let mut m = Memory::open(dir.path(), Id::digest(b"run"), &p).unwrap();
    let packet = m.inspect(role, "", json!({})).unwrap();
    assert_eq!(packet.decisions.len(), 128);
    assert_eq!(
        packet
            .decisions
            .iter()
            .filter(|d| d.reason == "included")
            .count(),
        1
    );
    assert_eq!(m.stats.stored_bytes, 1048576);
    assert_eq!(m.stats.peak_payload, 16384);
    assert!(m.stats.evictions > 0);
    assert!(packet.prompt.len() <= 9002);
}
