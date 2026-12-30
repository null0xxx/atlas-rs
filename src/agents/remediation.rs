//! A slot failure authorizes one experiment, never a diagnosis of root cause.
use super::*;
use execution::Receipt;

#[derive(Serialize, Debug, Default)]
pub struct Report {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replan: Option<replanning::Trace>,
    #[serde(skip)]
    pub(super) reds: Vec<usize>,
    pub decision: &'static str,
    pub slot: Option<usize>,
    pub diagnostics: Vec<Receipt>,
    pub previous: Option<Receipt>,
    pub next: &'static str,
}
impl Report {
    pub(super) fn probe(
        &mut self,
        root: &Path,
        tree: Id,
        i: usize,
    ) -> Result<Option<bool>, String> {
        let r = unit(root, &regression(i))?.probe()?;
        require(r.tree == tree, "diagnostic drift")?;
        let red = match (r.observation.reason, r.finding()) {
            (Reason::TestFailure, Finding::Fail) => Some(true),
            (Reason::TestSignal, Finding::TestRun { .. }) => Some(false),
            _ => None,
        };
        self.diagnostics.push(r);
        Ok(red)
    }
    pub(super) fn localize(
        &mut self,
        root: &Path,
        base: &Path,
        candidate: Id,
        job: &Job,
        nodes: &[Node],
        edits: &[Edit],
    ) -> Result<Option<usize>, String> {
        let mut failures = Vec::new();
        self.decision = "inconclusive";
        for i in 0..job.regions.len() {
            match self.probe(root, candidate, i)? {
                Some(true) => failures.push(i),
                Some(false) => (),
                None => return Ok(None),
            }
        }
        self.reds = failures.clone();
        let &[i] = failures.as_slice() else {
            self.decision = "not_unique";
            return Ok(None);
        };
        if nodes
            .iter()
            .any(|node| node.after.contains(&i) || (node.slot == i && !node.after.is_empty()))
        {
            self.decision = "dependency";
            return Ok(None);
        }
        if self.probe(root, candidate, i)? != Some(true) {
            return Ok(None);
        }
        let isolated = snapshot::take(base).map_err(|e| e.to_string())?;
        let path = isolated.dir.path();
        let region = &job.regions[i];
        let edit = edits
            .iter()
            .find(|e| e.file == region.file)
            .ok_or("missing isolated edit")?;
        let text = replace(
            &file(path, &region.file)?,
            &region.original,
            &edit.replacement,
            edit.preimage,
        )?;
        fs::write(path.join("scripts").join(&region.file), text)
            .map_err(|_| "isolation write failure")?;
        let tree = snapshot::take(path).map_err(|e| e.to_string())?.tree;
        if self.probe(path, tree, i)? != Some(true) {
            return Ok(None);
        }
        Ok(Some(i))
    }
    pub(super) fn request<T: Transport>(
        &mut self,
        broker: &mut Broker<'_, T>,
        ticket: Id,
        candidate: Id,
        i: usize,
        slot: &Value,
        edit: &Edit,
    ) -> Result<Option<Proposal>, String> {
        let job = broker.job;
        let region = &job.regions[i];
        let reviewers = 3 + usize::from(job.regions.len() > 1);
        // Even a maximum-size repair prompt cannot consume the critics' space.
        if job.max_prompt_bytes.saturating_sub(broker.used) < 32768 * (1 + reviewers) {
            self.decision = "review_prompt_reserve";
            return Ok(None);
        }
        let rule = concat!(
            "A frozen regression remained red on the assembled candidate and in isolation. ",
            "Recheck every requirement against the failed implementation. Correct only this function. ",
            "Preserve signature. Return {\"replacement\":\"complete function source with newlines\"}. No markdown."
        );
        let data = json!({"goal":job.goal,"slot":slot,"old":region.original,
                        "context":region.context,"failed":edit.replacement});
        let input = broker.prepare(
            Role::EliteCoder,
            digest(&("repair-v1", ticket, i, candidate))?,
            rule,
            data,
            0,
        )?;
        broker.host.activate_repair()?;
        let reply = broker
            .host
            .ask(Role::EliteCoder, input.request, &input.packet.prompt)?;
        let proposal: Proposal = broker.accept(input, reply)?;
        self.slot = Some(i);
        if proposal.replacement == edit.replacement || proposal.replacement == region.original {
            self.decision = "no_progress";
            return Ok(None);
        }
        Ok(Some(proposal))
    }
    pub(super) fn triage(&mut self, phase: Phase, findings: &[(Role, Vec<Issue>)]) {
        if self.decision.is_empty() {
            self.decision = "no_repair";
        }
        self.next = if phase == Phase::Ready {
            "human_review"
        } else if findings
            .iter()
            .flat_map(|(_, issues)| issues)
            .any(|x| matches!(x.severity, Severity::Critical | Severity::High))
        {
            "human_triage"
        } else if self.decision == "dependency" || self.decision == "not_unique" {
            "planner_review"
        } else if phase == Phase::Suspended || self.decision == "inconclusive" {
            "supervisor_investigation"
        } else {
            "stop"
        };
    }
}
