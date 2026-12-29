//! Compact, advisory metadata. Source excerpts still require separate span grants.
use crate::{Id, agents::Role, context::Policy};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Focus {
    tree: Id,
    packets: BTreeMap<Role, Brief>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Brief {
    target: Target,
    syntax_only: bool,
    partial: bool,
    depth_limited: bool,
    max_depth: usize,
    unresolved_in_scan: usize,
    excluded: usize,
    omitted: usize,
    callers: Vec<Caller>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    path: String,
    name: String,
    line: usize,
    sha256: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Caller {
    path: String,
    name: String,
    site: usize,
    via: String,
    distance: usize,
    test_candidate: bool,
    basis: String,
}
impl Caller {
    fn priority(&self, role: Role) -> (usize, usize) {
        use Role::*;
        let d = self.distance;
        let test = self.test_candidate as usize;
        match role {
            ContextScout => (d, test),
            Planner => (test, 5 - d),
            EliteCoder => (test, d),
            CorrectnessCritic => (d, 1 - test),
            CodeQualityCritic => (usize::from(self.basis != "same_file"), d),
            SecurityCritic => (
                usize::from(self.basis != "import_spelling" || self.test_candidate),
                d,
            ),
            IntegrationCritic => (1 - test, d),
        }
    }
}
impl Focus {
    pub(crate) fn valid(&self, tree: Id) -> bool {
        let Some(first) = self.packets.values().next() else {
            return false;
        };
        self.tree == tree
            && self.packets.len() == 7
            && (1..=4).contains(&first.max_depth)
            && self.packets.values().all(|b| {
                b.syntax_only
                    && b.target == first.target
                    && b.depth_limited == first.depth_limited
                    && b.partial == first.partial
                    && b.max_depth == first.max_depth
                    && b.excluded == first.excluded
                    && b.unresolved_in_scan == first.unresolved_in_scan
                    && b.omitted <= 10000
                    && b.callers.len() <= 256
                    && b.omitted + b.callers.len()
                        == first.omitted.saturating_add(first.callers.len())
                    && b.callers.iter().all(|c| {
                        (1..=b.max_depth).contains(&c.distance)
                            && matches!(c.basis.as_str(), "same_file" | "import_spelling")
                    })
            })
    }
    pub(crate) fn packet(&self, role: Role, available: usize) -> Result<Value, String> {
        let mut brief = self.packets.get(&role).ok_or("missing role")?.clone();
        loop {
            let data = serde_json::to_value(&brief).map_err(|_| "semantic encoding")?;
            if data.to_string().len() <= available {
                return Ok(data);
            }
            brief
                .callers
                .pop()
                .ok_or("mandatory graph context exceeds remaining budget")?;
            brief.omitted += 1;
        }
    }
}
pub fn focus(
    root: &Path,
    cache: &Path,
    path: &str,
    name: &str,
    depth: usize,
    bytes: usize,
) -> Result<Value, String> {
    use Role::*;
    if !(1..=16384).contains(&bytes) {
        return Err("budget 1..16384 bytes".into());
    }
    let (g, stats) = super::graph::build(root, Some(cache), path, name, depth)?;
    let seed = &g.nodes[&g.seed];
    let mut sites = BTreeMap::new();
    for e in &g.edges {
        let from = &g.nodes[&e.caller];
        let to = &g.nodes[&e.callee];
        if from.distance != to.distance + 1 {
            continue;
        }
        // Keep one shortest-path witness per caller in canonical BFS order.
        sites.entry(e.caller).or_insert_with(|| Caller {
            path: from.path.clone(),
            name: from.symbol.name.clone(),
            site: e.line,
            via: format!("{}:{}", to.path, to.symbol.line),
            distance: from.distance,
            test_candidate: from.test_candidate,
            basis: e.basis.clone(),
        });
    }
    let mut packets = BTreeMap::new();
    for role in [
        ContextScout,
        Planner,
        EliteCoder,
        CorrectnessCritic,
        CodeQualityCritic,
        SecurityCritic,
        IntegrationCritic,
    ] {
        let mut ranked: Vec<_> = sites.values().collect();
        ranked.sort_by_key(|c| (c.priority(role), &c.path, c.site, &c.name));
        let mut brief = Brief {
            target: Target {
                path: path.into(),
                name: name.into(),
                line: seed.symbol.line,
                sha256: seed.sha256.clone(),
            },
            syntax_only: true,
            partial: g.scan.partial,
            depth_limited: g.depth_limited,
            max_depth: depth,
            unresolved_in_scan: g.unresolved_calls_in_scan,
            excluded: g.scan.excluded,
            omitted: ranked.len(),
            callers: vec![],
        };
        // Include the comma needed when inserting into a nonempty DATA object.
        let mut used = json!({"semantic_context":brief}).to_string().len() - 1;
        if used > bytes {
            return Err("mandatory graph context exceeds budget".into());
        }
        for c in ranked {
            let cost =
                serde_json::to_vec(c).unwrap().len() + usize::from(!brief.callers.is_empty());
            if used + cost <= bytes {
                used += cost;
                brief.callers.push(c.clone());
                brief.omitted -= 1;
            }
            if bytes - used < 64 {
                break;
            }
        }
        packets.insert(role, brief);
    }
    let semantic = Focus {
        tree: g.tree,
        packets,
    };
    let policy = Policy {
        semantic: Some(semantic),
        extra_per_call: bytes,
        extra_total: bytes * 12,
        ..Default::default()
    };
    Ok(json!({"policy":policy,"cache":stats}))
}
