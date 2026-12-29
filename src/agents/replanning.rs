//! One bounded graph revision. Only the kernel computes the invalidation set.
use super::*;
use remediation::Report;
#[derive(Debug, Serialize)]
pub struct Trace {
    before: Vec<Node>,
    red: Vec<usize>,
    limit: usize,
    accepted: Option<Vec<Node>>,
    rebuild: Vec<usize>,
    retained: Vec<usize>,
    waves: Vec<Vec<usize>>,
}
fn closure(nodes: &[Node], roots: &[usize]) -> BTreeSet<usize> {
    let mut dirty: BTreeSet<_> = roots.iter().copied().collect();
    for node in nodes {
        if node.after.iter().any(|i| dirty.contains(i)) {
            dirty.insert(node.slot);
        }
    }
    dirty
}
fn revision(
    old: &[Node],
    new: &[Node],
    red: &[usize],
    limit: usize,
) -> Result<BTreeSet<usize>, &'static str> {
    validate(new, old.len()).map_err(|_| "invalid_graph")?;
    let required = closure(old, red);
    let mut roots = red.to_vec();
    for node in new {
        let prior = &old
            .iter()
            .find(|n| n.slot == node.slot)
            .ok_or("unknown_slot")?
            .after;
        if !prior.iter().all(|p| node.after.contains(p)) {
            return Err("removed_dependency");
        }
        for p in node.after.iter().filter(|p| !prior.contains(p)) {
            if !required.contains(p) && !required.contains(&node.slot) {
                return Err("unrelated_edge");
            }
            roots.push(node.slot);
        }
    }
    let dirty = closure(new, &roots);
    if dirty.len() > limit {
        return Err("branch_limit");
    }
    Ok(dirty)
}
pub(super) struct Round<'a> {
    pub root: &'a Path,
    pub base: &'a Path,
    pub candidate: Id,
    pub catalogue: &'a [Value],
    pub nodes: &'a mut Vec<Node>,
    pub edits: &'a mut [Edit],
}
impl Round<'_> {
    pub fn execute<T: Transport>(
        &mut self,
        b: &mut Broker<'_, T>,
        log: &mut Report,
    ) -> Result<bool, String> {
        let limit = b.host.replan_capacity();
        let job = b.job;
        if log.reds.is_empty() {
            return Ok(false);
        }
        let mut trace = Trace {
            before: self.nodes.clone(),
            red: log.reds.clone(),
            limit,
            accepted: None,
            rebuild: vec![],
            retained: vec![],
            waves: vec![],
        };
        if closure(self.nodes, &log.reds).len() > limit {
            log.decision = "branch_limit";
            log.replan = Some(trace);
            return Ok(false);
        }
        if job.max_prompt_bytes.saturating_sub(b.used) < 32768 * (limit + 5) {
            log.decision = "review_prompt_reserve";
            log.replan = Some(trace);
            return Ok(false);
        }
        for i in 0..job.regions.len() {
            let red = log.reds.contains(&i);
            let same = log.probe(self.root, self.candidate, i)? == Some(red);
            let first = &log.diagnostics[i].observation;
            let last = &log.diagnostics.last().ok_or("missing probe")?.observation;
            if !same
                || first.active != last.active
                || (red
                    && (first.failure_signature.is_none()
                        || first.failure_signature != last.failure_signature))
            {
                log.decision = "inconclusive";
                log.replan = Some(trace);
                return Ok(false);
            }
        }
        let signatures: Vec<_> = log
            .diagnostics
            .iter()
            .map(|r| (r.observation.failure_signature, r.observation.active))
            .collect();
        let fingerprint = digest(&("atlas-replan-v1", self.candidate, &trace, &signatures))?;
        let data = json!({"goal":job.goal,"slots":self.catalogue,"current":self.nodes,"red":log.reds,"max_rebuild":limit,"evidence":fingerprint});
        b.host.activate_planner()?;
        let plan:Schedule=b.ask(Role::Planner,fingerprint,concat!(
            "Revisit data dependencies after repeat regression failures. Return every slot once in topological order ",
            "as {\"nodes\":[{\"slot\":0,\"after\":[]}]}. Retain all direct edges. Add only required producer to consumer dependencies involving affected work. ",
            "Red slots, new edge targets and all their descendants must fit max_rebuild. Keep the graph if no new dependency is justified."),data)?;
        let dirty = match revision(self.nodes, &plan.nodes, &log.reds, limit) {
            Ok(d) => d,
            Err(reason) => {
                log.decision = reason;
                log.replan = Some(trace);
                return Ok(false);
            }
        };
        trace.rebuild = dirty.iter().copied().collect();
        trace.retained = (0..job.regions.len())
            .filter(|i| !dirty.contains(i))
            .collect();
        trace.waves = waves(&plan.nodes)
            .into_iter()
            .map(|mut w| {
                w.retain(|i| dirty.contains(i));
                w
            })
            .filter(|w| !w.is_empty())
            .collect();
        trace.accepted = Some(plan.nodes.clone());
        let binding = digest(&(fingerprint, &trace))?;
        b.host.activate_branch(dirty.len())?;
        let mut changed = false;
        let mut done = BTreeSet::new();
        // Never expose stale predecessor edits. A stale self proposal is explicitly labelled.
        for wave in &trace.waves {
            let mut inputs = vec![];
            for &i in wave {
                let r = &job.regions[i];
                let node = plan
                    .nodes
                    .iter()
                    .find(|n| n.slot == i)
                    .ok_or("missing node")?;
                let mut deps = vec![];
                for &j in &node.after {
                    require(
                        !dirty.contains(&j) || done.contains(&j),
                        "stale predecessor",
                    )?;
                    deps.push(self.edit(job, j)?);
                }
                let data = json!({"goal":job.goal,"slot":self.catalogue[i],"context":r.context,"old":r.original,
                    "previous":self.edit(job,i)?.replacement,"red":log.reds.contains(&i),"prerequisites":deps,"revision":binding});
                inputs.push(b.prepare(Role::EliteCoder,digest(&(binding,i))?,
                    "Recheck only this function under the revised dependencies. Red means its regression failed. Correct every requirement, retain valid behavior and signature. Return {\"replacement\":\"complete Python function source with newlines\"}. No markdown.",data,inputs.len())?);
            }
            let packets = inputs
                .iter()
                .map(|p| (p.request, p.packet.prompt.as_str()))
                .collect::<Vec<_>>();
            let replies = b.host.coders(&packets)?;
            require(replies.len() == wave.len(), "incomplete revised wave")?;
            let mut pending = vec![];
            for ((&i, input), reply) in wave.iter().zip(inputs).zip(replies) {
                let proposal: Proposal = b.accept(input, reply)?;
                let r = &job.regions[i];
                let old = self.edit(job, i)?;
                let text = replace(
                    &file(self.base, r)?,
                    &r.original,
                    &proposal.replacement,
                    old.preimage,
                )?;
                changed |= old.replacement != proposal.replacement;
                pending.push((i, text, proposal.replacement));
            }
            for (i, text, replacement) in pending {
                let name = &job.regions[i].file;
                fs::write(self.root.join("scripts").join(name), text)
                    .map_err(|_| "branch write failure")?;
                self.edits
                    .iter_mut()
                    .find(|e| &e.file == name)
                    .ok_or("missing branch")?
                    .replacement = replacement;
                done.insert(i);
            }
        }
        log.replan = Some(trace);
        if !changed {
            log.decision = "no_progress";
            return Ok(false);
        }
        *self.nodes = plan.nodes;
        Ok(true)
    }
    fn edit(&self, job: &Job, i: usize) -> Result<&Edit, String> {
        self.edits
            .iter()
            .find(|e| e.file == job.regions[i].file)
            .ok_or_else(|| "missing prerequisite".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn graph(items: &[(usize, &[usize])]) -> Vec<Node> {
        items
            .iter()
            .map(|(slot, after)| Node {
                slot: *slot,
                after: after.to_vec(),
            })
            .collect()
    }
    #[test]
    fn closed_branch_preserves_ancestors_and_siblings() {
        let g = graph(&[(0, &[]), (1, &[0]), (2, &[1]), (3, &[0])]);
        assert_eq!(revision(&g, &g, &[1], 2), Ok(BTreeSet::from([1, 2])));
        assert_eq!(revision(&g, &g, &[1], 1), Err("branch_limit"));
    }
    #[test]
    fn new_consumers_invalidate_their_entire_subtree() {
        let old = graph(&[(0, &[]), (1, &[]), (2, &[1])]);
        let next = graph(&[(0, &[]), (1, &[0]), (2, &[1])]);
        assert_eq!(
            revision(&old, &next, &[0], 3),
            Ok(BTreeSet::from([0, 1, 2]))
        );
        assert_eq!(revision(&old, &next, &[0], 2), Err("branch_limit"));
        assert_eq!(revision(&next, &old, &[0], 3), Err("removed_dependency"));
    }
    #[test]
    fn planner_has_no_scope_or_cycle_authority() {
        let old = graph(&[(0, &[]), (1, &[]), (2, &[])]);
        for bad in [
            graph(&[(0, &[1]), (1, &[0]), (2, &[])]),
            graph(&[(0, &[]), (1, &[0, 0]), (2, &[])]),
            graph(&[(0, &[]), (1, &[]), (3, &[])]),
            graph(&[(0, &[]), (1, &[])]),
            graph(&[(0, &[]), (1, &[]), (2, &[1])]),
        ] {
            assert!(revision(&old, &bad, &[0], 3).is_err())
        }
    }
    #[test]
    fn topological_permutations_have_identical_waves() {
        let a = graph(&[(0, &[]), (1, &[]), (2, &[1, 0])]);
        let b = graph(&[(1, &[]), (0, &[]), (2, &[0, 1])]);
        assert_eq!(waves(&a), waves(&b));
        assert_eq!(revision(&a, &b, &[0], 2), revision(&a, &a, &[0], 2));
    }
}
