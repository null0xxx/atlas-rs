//! Independent critics of one verified candidate.
use super::*;

/// Kernel accounting per open lease. The worker pool enforces the actual limits.
const LEASE_MIB: u64 = 256;

pub(super) struct Candidate<'a> {
    pub catalogue: &'a [Value],
    pub edits: &'a [Edit],
    pub nodes: &'a [Node],
    pub active_tests: u64,
}
impl Candidate<'_> {
    /// Open every lease before preparing any prompt. Requests then depend neither on
    /// the batch width nor on arrival order. Replies are recorded in role order.
    pub fn run<T: Transport>(
        &self,
        b: &mut Broker<'_, T>,
        k: &mut Kernel,
        history: &mut Vec<Event>,
    ) -> Result<Vec<(Role, Vec<Issue>)>, String> {
        let ticket = k.ticket().ok_or("no ticket")?;
        let mut leases = vec![];
        for &(role, axis) in self.reviewers() {
            let check = role.check().unwrap();
            // An open lease is reserved memory that the host sample cannot show yet.
            let held = leases.len() as u64 * LEASE_MIB;
            let cost = Cost {
                available_mib: (b.available)().map(|mib| mib.saturating_sub(held)),
                peak_mib: LEASE_MIB,
                tokens: 1,
            };
            let action = Action::StartCheck {
                ticket,
                check,
                cost,
            };
            leases.push((
                role,
                axis,
                check,
                push(k, history, Actor::Supervisor, action)?,
            ));
        }
        let mut inputs = vec![];
        for &(role, axis, _, lease) in &leases {
            let data = self.packet(b.job, role);
            inputs.push(b.prepare(role, lease, &rule(axis), data, inputs.len())?);
        }
        let replies = b.dispatch(&inputs)?;
        let mut findings = vec![];
        for (((role, _, check, lease), input), reply) in leases.into_iter().zip(inputs).zip(replies)
        {
            let review: Review = b.accept(input, reply)?;
            findings.push((role, self.record(b, k, history, check, lease, review)?));
        }
        Ok(findings)
    }
    /// One region has no seams, so the integration critic joins only for several.
    fn reviewers(&self) -> &'static [(Role, &'static str)] {
        const ALL: [(Role, &str); 4] = [
            (
                Role::CorrectnessCritic,
                "Find specification violations and counterexamples.",
            ),
            (
                Role::CodeQualityCritic,
                "Check maintainability and avoid style-only blocking.",
            ),
            (
                Role::SecurityCritic,
                "Review input handling, resource exhaustion and fail-open behavior.",
            ),
            (
                Role::IntegrationCritic,
                "Check only the seams across slots. Trace how a result moves between functions.",
            ),
        ];
        if self.catalogue.len() > 1 {
            &ALL
        } else {
            &ALL[..3]
        }
    }
    fn packet(&self, job: &Job, role: Role) -> Value {
        let mut data = json!({"goal":job.goal,"slots":self.catalogue,"changes":self.edits,"context":job.regions.iter().map(|r|&r.context).collect::<Vec<_>>()});
        if matches!(role, Role::CorrectnessCritic | Role::IntegrationCritic) {
            data["active_tests"] = json!(self.active_tests)
        }
        if role == Role::IntegrationCritic {
            data["dependencies"] = json!(self.nodes)
        }
        data
    }
    /// Validate one reply and report it. The accepted call must be the latest one.
    fn record<T: Transport>(
        &self,
        b: &Broker<'_, T>,
        k: &mut Kernel,
        history: &mut Vec<Event>,
        check: Check,
        lease: Id,
        reply: Review,
    ) -> Result<Vec<Issue>, String> {
        let n = self.catalogue.len();
        require(
            all(&reply.examined, n)
                && reply.issues.len() <= 16
                && reply.issues.iter().all(|f| {
                    f.slot < n && !f.evidence.trim().is_empty() && f.evidence.len() <= 1024
                }),
            "incomplete review",
        )?;
        let (mut critical, mut high, mut advisory) = (0, 0, 0);
        for issue in &reply.issues {
            match issue.severity {
                Severity::Critical => critical += 1,
                Severity::High => high += 1,
                _ => advisory += 1,
            }
        }
        finish(
            k,
            history,
            check,
            lease,
            Finding::Review {
                critical,
                high,
                advisory,
            },
            digest(&b.calls.last())?,
        )?;
        Ok(reply.issues)
    }
}
fn rule(axis: &str) -> String {
    format!(
        "{axis} Review every slot. Report only concrete defects with evidence and slot number. Critical/High require a material violation. Return {{\"examined\":[0,...],\"issues\":[{{\"slot\":0,\"severity\":\"High\",\"evidence\":\"concrete example\"}}]}}. Severity Critical, High, Medium or Low. Empty issues if none."
    )
}
#[cfg(test)]
mod tests;
