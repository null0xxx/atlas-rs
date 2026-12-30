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
/// How the approved files of a project relate to the candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Every file still holds the original code.
    Original,
    /// Every file holds the verified code. Nothing else changed.
    Applied,
    /// Some files hold the original code and some the verified code.
    Partial,
    /// At least one byte belongs to neither.
    Foreign,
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
    /// Classify a private project copy. An applied copy is taken back to the original code.
    pub fn rewind(&self, copy: &Path) -> Result<Place, String> {
        let (mut old, mut new) = (0, vec![]);
        for e in &self.card.edits {
            let Ok(text) = file(copy, &e.file) else {
                return Ok(Place::Foreign);
            };
            if Id::digest(text.as_bytes()) == e.preimage {
                old += 1;
                continue;
            }
            let after = Id::digest(text.as_bytes());
            match replace(&text, &e.replacement, &e.original, after) {
                Ok(before) if Id::digest(before.as_bytes()) == e.preimage => {
                    new.push((&e.file, before))
                }
                _ => return Ok(Place::Foreign),
            }
        }
        if old > 0 && !new.is_empty() {
            return Ok(Place::Partial);
        }
        let place = if old > 0 {
            Place::Original
        } else {
            Place::Applied
        };
        for (name, text) in new {
            fs::write(copy.join("scripts").join(name), text).map_err(|_| "copy write failure")?;
        }
        let source = snapshot::take(copy).map_err(|e| e.to_string())?.tree;
        let frozen = self.card.contract.snapshot;
        Ok(
            if environment(source, frozen.policy)? == frozen.environment {
                place
            } else {
                Place::Foreign
            },
        )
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
