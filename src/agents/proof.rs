//! Prove a finished candidate again. History is replayed, the trees are rebuilt from the
//! given project copy and the suite runs once more. No provider call and no project write.
use super::*;

#[derive(Deserialize)]
struct Checked {
    tree: Id,
    observation: execution::Observation,
}
#[derive(Deserialize)]
struct Card {
    contract: Contract,
    history: Vec<Event>,
    head: Id,
    edits: Vec<Edit>,
    checks: Vec<Checked>,
}
pub struct Finished {
    card: Card,
    candidate: Id,
}
/// How the project relates to the candidate, without its generated regressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Verdict {
    /// Every edited file still holds the original code.
    NotApplied,
    /// Every edited file holds the verified code and nothing else changed.
    Matches,
    /// Some edited files hold the original code and the others the verified code.
    Partial,
    /// Something belongs to neither state, in an edited file or elsewhere.
    Differs,
}
impl Finished {
    /// `result` is the result card of a finished checkpoint.
    pub fn open(run: Id, result: &Value) -> Result<Self, String> {
        let card: Card = serde_json::from_value(result.clone()).map_err(|_| "unreadable result")?;
        require(card.contract.run == run, "result of another run")?;
        let mut k = Kernel::freeze(card.contract).map_err(|_| "invalid history")?;
        for e in &card.history {
            k.apply(*e).map_err(|_| "invalid history")?;
        }
        require(k.head() == card.head, "history differs from its head")?;
        require(k.phase() == Phase::Ready, "the candidate is not Ready")?;
        let candidate = card
            .history
            .iter()
            .rev()
            .find_map(|e| match e.action {
                Action::Submit { tree, .. } => Some(tree),
                _ => None,
            })
            .ok_or("history without a candidate")?;
        Ok(Self { card, candidate })
    }
    pub fn files(&self) -> Vec<String> {
        let mut files: Vec<_> = self
            .card
            .edits
            .iter()
            .map(|e| format!("scripts/{}", e.file))
            .collect();
        files.sort();
        files
    }
    /// Judge a private project copy and take verified code back to the original.
    pub fn rewind(&self, copy: &Path) -> Result<Verdict, String> {
        let (mut old, mut new) = (0, 0);
        for e in &self.card.edits {
            let Ok(text) = file(copy, &e.file) else {
                return Ok(Verdict::Differs);
            };
            let current = Id::digest(text.as_bytes());
            if current == e.preimage {
                old += 1;
                continue;
            }
            match replace(&text, &e.replacement, &e.original, current) {
                Ok(before) if Id::digest(before.as_bytes()) == e.preimage => {
                    fs::write(copy.join("scripts").join(&e.file), before)
                        .map_err(|_| "copy write failure")?;
                    new += 1;
                }
                _ => return Ok(Verdict::Differs),
            }
        }
        // Only a rewound copy can be compared with the frozen source.
        let source = snapshot::take(copy).map_err(|e| e.to_string())?.tree;
        let frozen = self.card.contract.snapshot;
        if environment(source, frozen.policy)? != frozen.environment {
            return Ok(Verdict::Differs);
        }
        Ok(match (old, new) {
            (_, 0) => Verdict::NotApplied,
            (0, _) => Verdict::Matches,
            _ => Verdict::Partial,
        })
    }
    /// Turn an original copy into the candidate and return its number of passing tests.
    pub fn prove(&self, copy: &Path, job: &Job) -> Result<u64, String> {
        let n = job.regions.len();
        let named: BTreeSet<_> = self.card.edits.iter().map(|e| &e.file).collect();
        require(
            self.card.edits.len() == n
                && named.len() == n
                && job.regions.iter().all(|r| named.contains(&r.file)),
            "edits differ from the candidate",
        )?;
        add_regressions(copy, job)?;
        let baseline = unit(copy, &job.suite)?;
        let frozen = self.card.contract.snapshot;
        require(
            baseline.tree() == frozen.baseline,
            "project changed since the run",
        )?;
        require(
            baseline.policy() == frozen.policy,
            "test environment changed since the run",
        )?;
        drop(baseline);
        for e in &self.card.edits {
            let text = replace(
                &file(copy, &e.file)?,
                &e.original,
                &e.replacement,
                e.preimage,
            )?;
            fs::write(copy.join("scripts").join(&e.file), text)
                .map_err(|_| "copy write failure")?;
        }
        let fresh = unit(copy, &job.suite)?.probe()?;
        require(
            fresh.tree == self.candidate,
            "edits differ from the candidate",
        )?;
        // The original suite, one red run per region, then the assembled candidate.
        let recorded = self
            .card
            .checks
            .get(1 + n)
            .ok_or("missing candidate tests")?;
        let (now, then) = (&fresh.observation, &recorded.observation);
        require(
            recorded.tree == self.candidate
                && fresh.group_empty
                && now.reason == Reason::TestSignal
                && now.active == then.active
                && !now.passed_groups.is_empty()
                && now.passed_groups == then.passed_groups,
            "candidate tests differ from the record",
        )?;
        now.active.ok_or_else(|| "missing test count".into())
    }
}
