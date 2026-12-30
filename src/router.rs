//! Explicit registrations only. No discovery, credentials, process spawning or network.
pub mod bridge;
use crate::{
    Id,
    agents::{Reply, Role, Transport},
    commit,
};
use Role::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Host {
    Claude,
    Codex,
    Agy,
    #[serde(rename = "opencode")]
    OpenCode,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Only(Host),
    Shared(BTreeSet<Host>),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub host: Host,
    pub model: String,
    pub family: String,
    pub grants: BTreeSet<Role>,
    pub calls: u8,
    /// Operator preference. Not currency or a model quality assertion.
    pub weight: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repair_once: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replan_slots: Option<u8>,
    pub mode: Mode,
    pub profiles: Vec<Profile>,
    pub max_calls: u8,
    pub max_tokens: u64,
    pub windows: BTreeMap<Role, u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Ticket {
    pub role: Role,
    pub host: Host,
    pub model: String,
    pub family: String,
    pub tokens: u64,
}
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standby: Option<Ticket>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planner_reserve: Option<Ticket>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra_coders: Vec<Ticket>,
    pub binding: Id,
    pub tickets: Vec<Ticket>,
    pub reserved: u64,
    pub review_reserve: u64,
    pub preference_score: u64,
    pub reviewer_shares_coder_family: bool,
    pub distinct_review_families: usize,
}
pub fn roles(n: usize) -> Result<Vec<Role>, String> {
    if !(1..=6).contains(&n) {
        return Err("invalid slot count".into());
    }
    let mut order = vec![ContextScout, Planner];
    order.extend(std::iter::repeat_n(EliteCoder, n));
    order.extend([CorrectnessCritic, CodeQualityCritic, SecurityCritic]);
    if n > 1 {
        order.push(IntegrationCritic);
    }
    Ok(order)
}
fn label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-/:".contains(&b))
}
type Memo = BTreeMap<Vec<u8>, Option<(u64, Vec<usize>)>>;
// At most 12 calls and 8 profiles. Memoize by used capacities so cheaper early
// choices cannot strand a later role that only one model is allowed to serve.
fn assign(
    order: &[Role],
    p: &[Profile],
    used: &mut [u8],
    memo: &mut Memo,
) -> Option<(u64, Vec<usize>)> {
    if order.is_empty() {
        return Some((0, vec![]));
    }
    if let Some(found) = memo.get(used) {
        return found.clone();
    }
    let mut best = None;
    for (i, model) in p.iter().enumerate() {
        if used[i] >= model.calls || !model.grants.contains(&order[0]) {
            continue;
        }
        used[i] += 1;
        if let Some((cost, mut suffix)) = assign(&order[1..], p, used, memo) {
            suffix.insert(0, i);
            let proposal = (cost + u64::from(model.weight), suffix);
            if best.as_ref().is_none_or(|b| &proposal < b) {
                best = Some(proposal)
            }
        }
        used[i] -= 1;
    }
    memo.insert(used.to_vec(), best.clone());
    best
}
impl Policy {
    pub fn plan(&self, n: usize) -> Result<Plan, String> {
        let mut order = roles(n)?;
        let capacity = match self.replan_slots {
            None => usize::from(self.repair_once),
            Some(k) if self.repair_once && n > 1 && (1..=n).contains(&usize::from(k)) => {
                usize::from(k)
            }
            _ => return Err("invalid replan reserve".into()),
        };
        let extras = capacity + usize::from(self.replan_slots.is_some());
        order.splice(
            n + 2..n + 2,
            self.replan_slots
                .map(|_| Planner)
                .into_iter()
                .chain(std::iter::repeat_n(EliteCoder, capacity)),
        );
        if order.len() > 12 {
            return Err("route exceeds durable capacity".into());
        }
        if self.profiles.is_empty() || self.profiles.len() > 8 {
            return Err("need 1..8 explicit profiles".into());
        }
        if order.len() > usize::from(self.max_calls) {
            return Err("mandatory calls unfunded".into());
        }
        let mut sorted = self.clone();
        sorted
            .profiles
            .sort_by(|a, b| (a.host, &a.model).cmp(&(b.host, &b.model)));
        let profiles = &sorted.profiles;
        let allowed = match &self.mode {
            Mode::Only(h) => BTreeSet::from([*h]),
            Mode::Shared(set) if set.len() > 1 => set.clone(),
            _ => return Err("invalid sharing policy".into()),
        };
        let mut keys = BTreeSet::new();
        for p in profiles {
            if !allowed.contains(&p.host)
                || !label(&p.model)
                || !label(&p.family)
                || p.calls == 0
                || p.grants.is_empty()
                || !keys.insert((p.host, &p.model))
            {
                return Err("unauthorized, duplicate or invalid profile".into());
            }
        }
        let mut reserved = 0u64;
        for role in &order {
            let value = self
                .windows
                .get(role)
                .copied()
                .filter(|x| *x > 0)
                .ok_or("missing role budget")?;
            reserved = reserved.checked_add(value).ok_or("budget overflow")?;
        }
        if reserved > self.max_tokens {
            return Err("mandatory token windows unfunded".into());
        }
        let (preference_score, indices) = assign(
            &order,
            profiles,
            &mut vec![0; profiles.len()],
            &mut Memo::new(),
        )
        .ok_or("no complete role assignment")?;
        let mut tickets: Vec<_> = order
            .into_iter()
            .zip(indices)
            .map(|(role, i)| {
                let p = &profiles[i];
                Ticket {
                    role,
                    host: p.host,
                    model: p.model.clone(),
                    family: p.family.clone(),
                    tokens: self.windows[&role],
                }
            })
            .collect();
        let reviewers = &tickets[2 + n + extras..];
        let review_reserve = reviewers.iter().map(|t| t.tokens).sum();
        let families: BTreeSet<_> = reviewers
            .iter()
            .map(|t| t.family.to_ascii_lowercase())
            .collect();
        let reviewer_shares_coder_family = tickets[2..2 + n + extras]
            .iter()
            .any(|t| t.role == EliteCoder && families.contains(&t.family.to_ascii_lowercase()));
        let binding =
            commit(&("atlas-route-v1", sorted, &tickets)).map_err(|_| "route encoding")?;
        let distinct_review_families = families.len();
        let planner_reserve = self.replan_slots.map(|_| tickets.remove(2 + n));
        let extra_coders = if capacity > 1 {
            tickets.drain(3 + n..2 + n + capacity).collect()
        } else {
            vec![]
        };
        let standby = self.repair_once.then(|| tickets.remove(2 + n));
        Ok(Plan {
            standby,
            planner_reserve,
            extra_coders,
            binding,
            tickets,
            reserved,
            review_reserve,
            preference_score,
            reviewer_shares_coder_family,
            distinct_review_families,
        })
    }
}
#[derive(Debug, Serialize, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
}
impl Usage {
    pub fn total(self) -> Option<u64> {
        self.input
            .checked_add(self.cache_read)?
            .checked_add(self.cache_write)?
            .checked_add(self.output)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub host: Host,
    pub model: String,
    pub usage: Option<Usage>,
    pub reply: Reply,
}
/// The longest reply text that can answer a call.
pub const MAX_BODY: usize = 16384;
/// The longest report of one reply that is read, 1 MiB. It is far above
/// `MAX_BODY`, so that a text too long to use still shows its usage.
pub(crate) const MAX_REPORT: usize = 1024 * 1024;
/// A reply that reports its usage but cannot answer the call. Its text is
/// dropped, so nothing can read it as an answer later.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bill {
    pub reason: String,
    /// What the host reported, without the text.
    pub reported: Box<Answer>,
}
/// A reply with an account of its usage, usable as an answer or not.
pub type Receipt = Result<Answer, Bill>;
/// Why a call has no answer.
#[derive(Debug, Clone)]
pub enum Failure {
    /// The usage is unknown, so the full reservation stays charged.
    Lost(String),
    /// The usage is known.
    Unusable(Bill),
}
impl Failure {
    /// Separate what must be saved from a call that left nothing to save.
    pub fn separate(result: Result<Answer, Self>) -> Result<Receipt, String> {
        match result {
            Ok(answer) => Ok(Ok(answer)),
            Err(Self::Unusable(bill)) => Ok(Err(bill)),
            Err(Self::Lost(reason)) => Err(reason),
        }
    }
}
impl From<Bill> for Failure {
    fn from(bill: Bill) -> Self {
        Self::Unusable(bill)
    }
}
impl From<String> for Failure {
    fn from(reason: String) -> Self {
        Self::Lost(reason)
    }
}
impl From<&str> for Failure {
    fn from(reason: &str) -> Self {
        Self::Lost(reason.into())
    }
}
impl Answer {
    /// The only test of whether the text can answer a call at all.
    pub fn usable(self) -> Receipt {
        let text = self.reply.body.trim();
        let inside = text.strip_prefix("```json").unwrap_or(text);
        let reason = if inside.trim_matches('`').trim().is_empty() {
            "empty reply"
        } else if self.reply.body.len() > MAX_BODY {
            "oversized reply"
        } else {
            return Ok(self);
        };
        Err(self.unusable(reason))
    }
    pub fn unusable(mut self, reason: &str) -> Bill {
        self.reply.body = String::new();
        Bill {
            reason: reason.into(),
            reported: Box::new(self),
        }
    }
}
pub type Invocation<'a> = (&'a Ticket, Id, &'a str);
pub trait Backend {
    fn pin(&mut self, _contract: Id) -> Result<(), String> {
        Ok(())
    }
    fn reserve(&mut self, _first: usize, _work: &[Invocation<'_>]) -> Result<(), String> {
        Ok(())
    }
    fn deliver(
        &mut self,
        first: usize,
        work: &[Invocation<'_>],
        save: &mut dyn FnMut(Receipt) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut error = None;
        for answer in self.batch(first, work) {
            if let Err(e) = Failure::separate(answer).and_then(&mut *save) {
                error.get_or_insert(e);
            }
        }
        error.map_or(Ok(()), Err)
    }

    fn parallel(&self) -> bool {
        false
    }
    fn capacity_at(&self, _first: usize, ready: usize) -> Result<crate::weave::Permit, String> {
        self.capacity(ready)
    }
    fn capacity(&self, _ready: usize) -> Result<crate::weave::Permit, String> {
        Ok(crate::weave::Permit::serial())
    }
    fn batch(&mut self, _first: usize, work: &[Invocation<'_>]) -> Vec<Result<Answer, Failure>> {
        work.iter().map(|(t, id, p)| self.call(t, *id, p)).collect()
    }
    fn call(&mut self, ticket: &Ticket, id: Id, prompt: &str) -> Result<Answer, Failure>;
}
#[derive(Debug, Serialize)]
pub struct Attempt {
    pub request: Id,
    pub prompt_hash: Id,
    pub reported_host: Option<Host>,
    pub reported_model: Option<String>,
    pub usage: Option<Usage>,
    pub charged: u64,
    pub status: &'static str,
}
#[derive(Debug, Serialize)]
pub struct Ledger {
    pub plan: Plan,
    pub attempts: Vec<Attempt>,
    pub identity_attested: bool,
}
impl Ledger {
    pub fn unattempted(&self) -> u64 {
        self.plan.tickets[self.attempts.len()..]
            .iter()
            .chain(self.plan.standby.iter())
            .chain(&self.plan.planner_reserve)
            .chain(&self.plan.extra_coders)
            .map(|t| t.tokens)
            .sum()
    }
    pub fn charged(&self) -> u128 {
        self.attempts.iter().map(|a| u128::from(a.charged)).sum()
    }
}
pub struct Router<B> {
    backend: B,
    ledger: Ledger,
    seen: BTreeSet<Id>,
    closed: bool,
}
impl<B: Backend> Router<B> {
    pub fn new(backend: B, policy: &Policy, n: usize) -> Result<Self, String> {
        Ok(Self {
            backend,
            ledger: Ledger {
                plan: policy.plan(n)?,
                attempts: vec![],
                identity_attested: false,
            },
            seen: BTreeSet::new(),
            closed: false,
        })
    }
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }
    pub fn into_parts(self) -> (B, Ledger) {
        (self.backend, self.ledger)
    }
}
impl<B: Backend> Transport for Router<B> {
    fn pin(&mut self, contract: Id) -> Result<(), String> {
        self.backend.pin(contract)
    }
    fn repair_enabled(&self) -> bool {
        self.ledger.plan.standby.is_some()
    }
    fn replan_capacity(&self) -> usize {
        let p = &self.ledger.plan;
        if p.planner_reserve.is_some() && p.standby.is_some() {
            1 + p.extra_coders.len()
        } else {
            0
        }
    }
    fn activate_planner(&mut self) -> Result<(), String> {
        let i = self.ledger.attempts.len();
        if self.closed
            || self.replan_capacity() == 0
            || self.ledger.plan.tickets.get(i).map(|t| t.role) != Some(CorrectnessCritic)
        {
            return Err("wrong planner stage".into());
        }
        let p = &mut self.ledger.plan;
        p.tickets
            .insert(i, p.planner_reserve.take().ok_or("no planner")?);
        Ok(())
    }
    fn activate_branch(&mut self, count: usize) -> Result<(), String> {
        let i = self.ledger.attempts.len();
        let p = &self.ledger.plan;
        if count == 0
            || count > 1 + p.extra_coders.len()
            || i == 0
            || p.tickets[i - 1].role != Planner
            || p.planner_reserve.is_some()
        {
            return Err("invalid branch reserve".into());
        }
        self.activate_repair()?;
        let p = &mut self.ledger.plan;
        p.tickets
            .splice(i + 1..i + 1, p.extra_coders.drain(..count - 1));
        Ok(())
    }
    fn activate_repair(&mut self) -> Result<(), String> {
        let i = self.ledger.attempts.len();
        let plan = &mut self.ledger.plan;
        if self.closed || plan.tickets.get(i).map(|t| t.role) != Some(CorrectnessCritic) {
            return Err("wrong repair stage".into());
        }
        let t = plan.standby.take().ok_or("no repair reserve")?;
        plan.tickets.insert(i, t);
        Ok(())
    }
    fn check_slots(&self, n: usize) -> Result<(), String> {
        if self.closed
            || !self.ledger.attempts.is_empty()
            || !self
                .ledger
                .plan
                .tickets
                .iter()
                .map(|t| t.role)
                .eq(roles(n)?)
        {
            return Err("stale route or wrong task size".into());
        }
        Ok(())
    }
    fn route_binding(&self) -> Option<Id> {
        Some(self.ledger.plan.binding)
    }
    fn parallel(&self) -> bool {
        self.backend.parallel()
    }
    fn ask(&mut self, role: Role, request: Id, prompt: &str) -> Result<Reply, String> {
        Ok(self.batch(&[(role, request, prompt)])?.remove(0))
    }
    fn batch(&mut self, work: &[(Role, Id, &str)]) -> Result<Vec<Reply>, String> {
        if self.closed {
            return Err("route closed".into());
        }
        self.closed = true;
        let start = self.ledger.attempts.len();
        let tickets = self.ledger.plan.tickets.get(start..).ok_or("no tickets")?;
        if work.is_empty() || work.len() > tickets.len() {
            return Err("no ticket".into());
        }
        let mut pending = BTreeSet::new();
        for ((role, id, p), t) in work.iter().zip(tickets) {
            if t.role != *role
                || id.0 == [0; 32]
                || !pending.insert(*id)
                || self.ledger.attempts.iter().any(|a| a.request == *id)
                || p.len() > 32768
            {
                return Err("wrong role, duplicate or invalid request".into());
            }
        }
        let mut replies = Vec::new();
        while replies.len() < work.len() {
            let begin = replies.len();
            let permit = self
                .backend
                .capacity_at(start + begin, work.len() - begin)?;
            let n = permit.width();
            if n == 0 || n > work.len() - begin {
                return Err("bad admission".into());
            }
            let planned: Vec<_> = (begin..begin + n)
                .map(|i| (&tickets[i], work[i].1, work[i].2))
                .collect();
            self.backend.reserve(start + begin, &planned)?;
            let mut batch = Vec::new();
            for i in begin..begin + n {
                let t = &tickets[i];
                let (_, request, prompt) = work[i];
                self.ledger.attempts.push(Attempt {
                    request,
                    prompt_hash: Id::digest(prompt.as_bytes()),
                    reported_host: None,
                    reported_model: None,
                    charged: t.tokens,
                    usage: None,
                    status: "transport_failed",
                });
                batch.push((t, request, prompt));
            }
            let answers = self.backend.batch(start + begin, &batch);
            if answers.len() != n {
                return Err("incomplete transport batch".into());
            }
            let mut error = None;
            for (j, result) in answers.into_iter().enumerate() {
                let (ticket, id, _) = batch[j];
                let attempt = &mut self.ledger.attempts[start + begin + j];
                match Self::settle(&mut self.seen, ticket, id, attempt, result) {
                    Ok(reply) => replies.push(reply),
                    Err(reason) => {
                        error.get_or_insert(reason);
                    }
                }
            }
            drop(permit);
            if let Some(reason) = error {
                return Err(reason);
            }
        }
        self.closed = false;
        Ok(replies)
    }
}
impl<B: Backend> Router<B> {
    fn settle(
        seen: &mut BTreeSet<Id>,
        t: &Ticket,
        request: Id,
        a: &mut Attempt,
        result: Result<Answer, Failure>,
    ) -> Result<Reply, String> {
        let (mut answer, unusable) = match Failure::separate(result)?.and_then(Answer::usable) {
            Ok(answer) => (answer, None),
            Err(bill) => (*bill.reported, Some(bill.reason)),
        };
        a.reported_host = Some(answer.host);
        a.reported_model = (answer.reply.provider != "requested_only")
            .then(|| answer.model.chars().take(96).collect());
        a.usage = answer.usage;
        a.status = "usage_missing_or_invalid";
        let used = answer
            .usage
            .and_then(Usage::total)
            .filter(|v| *v > 0)
            .ok_or(a.status)?;
        if used > t.tokens {
            a.charged = used;
            a.status = "overrun";
            return Err(a.status.into());
        }
        if t.host != answer.host
            || t.model != answer.model
            || answer.reply.request != request
            || answer.reply.session.0 == [0; 32]
            || !seen.insert(answer.reply.session)
        {
            a.status = "identity_mismatch";
            return Err(a.status.into());
        }
        a.charged = used;
        if let Some(reason) = unusable {
            a.status = "unusable";
            return Err(reason);
        }
        answer.reply.provider = format!("{:?}", t.host);
        a.status = "reported";
        Ok(answer.reply)
    }
}
