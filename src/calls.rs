//! Pure account of model calls after the approval.
//!
//! Follows `docs/models/Calls.tla`, `docs/models/README.md` and section 4.8
//! (L2 to L6) of the milestone 1 specification: admission before a call,
//! reservation and sending, late, double and damaged replies, replacement,
//! giving up, and closing after a crash. It is pure and is not connected to
//! the running program, `src/recovery.rs` or the disk layer.
//!
//! A reply is passed to [`Account::save_receipt`] only after the store has
//! made it durable; the file layer and its power-loss tests belong to the
//! store. A call's sent mark must be made durable **before** the request is
//! sent; refusing a receipt for a call not marked sent is intentional under
//! that ordering, because a real reply arrives only after the mark is durable.
//! Settling a stored reply then enters the account. Every stored reply, usable
//! or damaged, current or late, of any duty, is settled before a call is
//! replaced, a duty is given up, or the run closes. A receipt that counts
//! for a duty is always a usable answer to that duty's current call, at most
//! one per duty, and never after the duty was given up or the run ended.
//! High findings in late, damaged or conflicting replies are kept. Two
//! receipts under the same call and `ReceiptId` with different content are a
//! conflict and are refused, not silently dropped.
use std::collections::{BTreeMap, BTreeSet};

pub type Tokens = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DutyId(pub u32);

/// One started call: its duty and the order in which calls for that duty began.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CallId(pub DutyId, pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReceiptId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiptKind {
    /// A complete, usable reply.
    Answer,
    /// A reply that reports usage but cannot answer the call.
    Damaged,
    /// A proof that the provider refused the call without cost.
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub id: ReceiptId,
    pub kind: ReceiptKind,
    pub usage: Tokens,
    /// A High or Critical finding that can be read in this reply.
    pub high_finding: bool,
}

impl Receipt {
    pub fn answer(id: ReceiptId, usage: Tokens) -> Self {
        Self {
            id,
            kind: ReceiptKind::Answer,
            usage,
            high_finding: false,
        }
    }

    pub fn damaged(id: ReceiptId, usage: Tokens) -> Self {
        Self {
            id,
            kind: ReceiptKind::Damaged,
            usage,
            high_finding: false,
        }
    }

    /// A refusal proof always costs zero, whatever usage value it carries.
    pub fn refused(id: ReceiptId) -> Self {
        Self {
            id,
            kind: ReceiptKind::Refused,
            usage: 0,
            high_finding: false,
        }
    }

    pub fn with_high_finding(mut self) -> Self {
        self.high_finding = true;
        self
    }

    /// A refusal proof is a call refused without cost, so its usage is zero.
    pub fn effective_usage(&self) -> Tokens {
        if self.kind == ReceiptKind::Refused {
            0
        } else {
            self.usage
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Begin(DutyId),
    Send(CallId),
    Save { call: CallId, receipt: Receipt },
    Settle { call: CallId, receipt: ReceiptId },
    Expire(CallId),
    Replace(DutyId),
    GiveUp(DutyId),
    Close,
}

/// A refused event changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    UnknownDuty,
    UnknownCall,
    Ended,
    NotNeeded,
    NotCurrent,
    NotAdmitted,
    AlreadySent,
    Over,
    NotPending,
    LimitUncovered,
    ReplacementsExhausted,
    UnsettledUsable,
    NotSent,
    NotSaved,
    Conflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Call {
    sent: bool,
    over: bool,
    receipts: BTreeMap<ReceiptId, Receipt>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    duties: BTreeSet<DutyId>,
    replacements_allowed: u32,
    reserve: Tokens,
    limit: Tokens,
    calls: BTreeMap<CallId, Call>,
    current: BTreeMap<DutyId, CallId>,
    /// Calls admitted but not yet sent, the process's `todo`.
    ready: BTreeSet<CallId>,
    counted: BTreeMap<DutyId, (CallId, ReceiptId)>,
    given_up: BTreeSet<DutyId>,
    /// Saved reply files that have not been settled into the record yet.
    saved: BTreeMap<CallId, BTreeMap<ReceiptId, Receipt>>,
    high: BTreeSet<(CallId, ReceiptId)>,
    ended: bool,
}

impl Account {
    pub fn new(
        duties: impl IntoIterator<Item = DutyId>,
        replacements: u32,
        reserve: Tokens,
        limit: Tokens,
    ) -> Self {
        Self {
            duties: duties.into_iter().collect(),
            replacements_allowed: replacements,
            reserve,
            limit,
            calls: BTreeMap::new(),
            current: BTreeMap::new(),
            ready: BTreeSet::new(),
            counted: BTreeMap::new(),
            given_up: BTreeSet::new(),
            saved: BTreeMap::new(),
            high: BTreeSet::new(),
            ended: false,
        }
    }

    pub fn reserve(&self) -> Tokens {
        self.reserve
    }

    pub fn replacements(&self) -> u32 {
        self.replacements_allowed
    }

    pub fn limit(&self) -> Tokens {
        self.limit
    }

    pub fn apply(&mut self, event: Event) -> Result<Option<CallId>, Refusal> {
        match event {
            Event::Begin(duty) => self.begin(duty).map(Some),
            Event::Send(call) => self.send(call).map(|()| None),
            Event::Save { call, receipt } => self.save_receipt(call, receipt).map(|()| None),
            Event::Settle { call, receipt } => self.settle_receipt(call, receipt).map(|()| None),
            Event::Expire(call) => self.expire(call).map(|()| None),
            Event::Replace(duty) => self.replace(duty).map(Some),
            Event::GiveUp(duty) => self.give_up(duty).map(|()| None),
            Event::Close => self.close_after_crash().map(|()| None),
        }
    }

    fn needed(&self, duty: DutyId) -> bool {
        self.duties.contains(&duty)
            && !self.given_up.contains(&duty)
            && !self.counted.contains_key(&duty)
    }

    fn pending(&self, duty: DutyId) -> bool {
        let Some(call) = self.current.get(&duty).and_then(|id| self.calls.get(id)) else {
            return false;
        };
        call.receipts.is_empty() && !call.over
    }

    /// The replacements already started, counted from the record: every
    /// started call except the one current call of each duty that has begun.
    pub fn replaced(&self) -> u32 {
        let started = self.calls.len() as u32;
        let first_calls = self.current.len() as u32;
        started.saturating_sub(first_calls)
    }

    /// Calls still to be paid: each first call of an open duty, plus a
    /// replacement for each failed open duty while replacements are left.
    pub fn steps(&self) -> u32 {
        let first = self
            .duties
            .iter()
            .filter(|duty| self.needed(**duty) && !self.current.contains_key(duty))
            .count() as u32;
        let failed = self
            .duties
            .iter()
            .filter(|duty| {
                self.needed(**duty) && self.current.contains_key(duty) && !self.pending(**duty)
            })
            .count() as u32;
        let left = self.replacements_allowed.saturating_sub(self.replaced());
        first + failed.min(left)
    }

    pub fn total(&self) -> Tokens {
        self.calls
            .keys()
            .filter_map(|call| self.charge(*call))
            .fold(0, Tokens::saturating_add)
    }

    pub fn still_covered(&self) -> bool {
        let total = u128::from(self.total());
        let reserve = u128::from(self.reserve);
        let steps = u128::from(self.steps());
        total + reserve * steps <= u128::from(self.limit)
    }

    /// What a call is charged: its reservation until a receipt arrives, the
    /// receipt's usage once one does, the larger usage and at least the
    /// reservation when two different receipts conflict, and zero when every
    /// receipt proves a refusal without cost.
    pub fn charge(&self, call: CallId) -> Option<Tokens> {
        let record = self.calls.get(&call)?;
        if record.receipts.is_empty() {
            return Some(self.reserve);
        }
        if record
            .receipts
            .values()
            .all(|receipt| receipt.kind == ReceiptKind::Refused)
        {
            return Some(0);
        }
        if record.receipts.len() == 1 {
            return Some(
                record
                    .receipts
                    .values()
                    .next()
                    .expect("one receipt")
                    .effective_usage(),
            );
        }
        let most = record
            .receipts
            .values()
            .map(Receipt::effective_usage)
            .max()
            .expect("at least two receipts");
        Some(self.reserve.max(most))
    }

    pub fn call_ids(&self) -> Vec<CallId> {
        self.calls.keys().copied().collect()
    }

    pub fn receipts(&self, call: CallId) -> Vec<Receipt> {
        self.calls
            .get(&call)
            .map(|call| call.receipts.values().copied().collect())
            .unwrap_or_default()
    }

    pub fn high_findings(&self) -> Vec<(CallId, ReceiptId)> {
        self.high.iter().copied().collect()
    }

    pub fn counted_answer(&self, duty: DutyId) -> Option<(CallId, ReceiptId)> {
        self.counted.get(&duty).copied()
    }

    pub fn given_up(&self, duty: DutyId) -> bool {
        self.given_up.contains(&duty)
    }

    pub fn ended(&self) -> bool {
        self.ended
    }

    pub fn is_sent(&self, call: CallId) -> bool {
        self.calls.get(&call).is_some_and(|call| call.sent)
    }

    pub fn is_over(&self, call: CallId) -> bool {
        self.calls.get(&call).is_some_and(|call| call.over)
    }

    pub fn current_call(&self, duty: DutyId) -> Option<CallId> {
        self.current.get(&duty).copied()
    }

    /// A usable answer to the current call of an open duty lies in the store
    /// and is not yet in the record.
    pub fn waiting_usable(&self, duty: DutyId) -> bool {
        if !self.needed(duty) {
            return false;
        }
        let Some(call) = self.current.get(&duty) else {
            return false;
        };
        self.saved.get(call).is_some_and(|saved| {
            saved
                .values()
                .any(|receipt| receipt.kind == ReceiptKind::Answer)
        })
    }

    /// Any stored reply, usable or damaged, current or late, of any duty, is
    /// still waiting to enter the record.
    fn has_saved(&self) -> bool {
        !self.saved.is_empty()
    }

    /// L5: the record that leaves a duty with no running attempt and no
    /// further allowed replacement also gives that duty up.
    fn close_spent(&mut self) {
        if self.replaced() < self.replacements_allowed {
            return;
        }
        let spent: Vec<DutyId> = self
            .duties
            .iter()
            .copied()
            .filter(|duty| {
                self.needed(*duty) && self.current.contains_key(duty) && !self.pending(*duty)
            })
            .collect();
        self.given_up.extend(spent);
    }

    fn next_call(&self, duty: DutyId) -> CallId {
        let index = self.calls.keys().filter(|call| call.0 == duty).count() as u32;
        CallId(duty, index)
    }

    /// Admits a call, closing duties that the new record leaves spent before
    /// checking whether the limit covers the new record. It does not close a
    /// duty over any unsettled stored reply.
    fn admit(&mut self, duty: DutyId) -> Result<CallId, Refusal> {
        let mut next = self.clone();
        let call = next.next_call(duty);
        next.calls.insert(
            call,
            Call {
                sent: false,
                over: false,
                receipts: BTreeMap::new(),
            },
        );
        if let Some(previous) = next.current.insert(duty, call) {
            next.ready.remove(&previous);
        }
        next.ready.insert(call);
        let before_given = next.given_up.clone();
        next.close_spent();
        if next.given_up.len() > before_given.len() && next.has_saved() {
            return Err(Refusal::UnsettledUsable);
        }
        if !next.still_covered() {
            return Err(Refusal::LimitUncovered);
        }
        *self = next;
        Ok(call)
    }

    /// Reserves the first call for a duty if the limit still covers it and
    /// every first call and required replacement still to be paid.
    pub fn begin(&mut self, duty: DutyId) -> Result<CallId, Refusal> {
        if self.ended {
            return Err(Refusal::Ended);
        }
        if !self.duties.contains(&duty) {
            return Err(Refusal::UnknownDuty);
        }
        if !self.needed(duty) || self.current.contains_key(&duty) {
            return Err(Refusal::NotNeeded);
        }
        self.admit(duty)
    }

    /// Sends an admitted call after checking the limit again directly before
    /// sending. A call is sent at most once, and only while it is current for
    /// an open duty.
    pub fn send(&mut self, call: CallId) -> Result<(), Refusal> {
        if self.ended {
            return Err(Refusal::Ended);
        }
        let Some(record) = self.calls.get(&call) else {
            return Err(Refusal::UnknownCall);
        };
        let duty = call.0;
        if self.current.get(&duty) != Some(&call) {
            return Err(Refusal::NotCurrent);
        }
        if !self.needed(duty) {
            return Err(Refusal::NotNeeded);
        }
        if record.over {
            return Err(Refusal::Over);
        }
        if record.sent {
            return Err(Refusal::AlreadySent);
        }
        if !self.ready.contains(&call) {
            return Err(Refusal::NotAdmitted);
        }
        if !self.still_covered() {
            return Err(Refusal::LimitUncovered);
        }
        self.calls.get_mut(&call).expect("known call").sent = true;
        self.ready.remove(&call);
        Ok(())
    }

    /// Saves a received reply before it enters the record. The caller has
    /// already made the reply file durable. The call's sent mark must have been
    /// made durable before the request was sent, so a receipt for a call that
    /// was never marked sent is refused; that `NotSent` refusal is intentional
    /// under this ordering. The same call and `ReceiptId` with identical
    /// content saved twice is kept once. A different receipt under the same
    /// call and `ReceiptId` is a conflict, refused without change, whether the
    /// first receipt is still saved or already in the record. A different
    /// `ReceiptId` is another receipt and is accepted.
    pub fn save_receipt(&mut self, call: CallId, receipt: Receipt) -> Result<(), Refusal> {
        let Some(record) = self.calls.get(&call) else {
            return Err(Refusal::UnknownCall);
        };
        if !record.sent {
            return Err(Refusal::NotSent);
        }
        if let Some(existing) = record.receipts.get(&receipt.id) {
            return if *existing == receipt {
                Ok(())
            } else {
                Err(Refusal::Conflict)
            };
        }
        if let Some(existing) = self
            .saved
            .get(&call)
            .and_then(|saved| saved.get(&receipt.id))
        {
            return if *existing == receipt {
                Ok(())
            } else {
                Err(Refusal::Conflict)
            };
        }
        self.saved
            .entry(call)
            .or_default()
            .insert(receipt.id, receipt);
        Ok(())
    }

    /// Records a saved receipt. A usable answer counts only for the current
    /// open call of a needed duty and only once. Late, duplicate and damaged
    /// receipts still settle usage and keep High findings. The settle guard is
    /// narrow: a settle is refused only when giving the duty up would abandon
    /// a usable answer that is still saved and could count for that duty, so
    /// settling stored replies always makes progress and never deadlocks.
    pub fn settle_receipt(&mut self, call: CallId, receipt: ReceiptId) -> Result<(), Refusal> {
        let Some(record) = self.calls.get(&call) else {
            return Err(Refusal::UnknownCall);
        };
        if record.receipts.contains_key(&receipt) {
            return Ok(());
        }
        let Some(saved_receipt) = self
            .saved
            .get(&call)
            .and_then(|saved| saved.get(&receipt))
            .copied()
        else {
            return Err(Refusal::NotSaved);
        };
        let waiting_before: BTreeSet<DutyId> = self
            .duties
            .iter()
            .copied()
            .filter(|duty| self.waiting_usable(*duty))
            .collect();
        let mut next = self.clone();
        if let Some(saved) = next.saved.get_mut(&call) {
            saved.remove(&receipt);
            if saved.is_empty() {
                next.saved.remove(&call);
            }
        }
        let duty = call.0;
        next.calls
            .get_mut(&call)
            .expect("known call")
            .receipts
            .insert(receipt, saved_receipt);
        if saved_receipt.high_finding {
            next.high.insert((call, receipt));
        }
        let counts = saved_receipt.kind == ReceiptKind::Answer
            && !next.ended
            && next.needed(duty)
            && next.current.get(&duty) == Some(&call);
        if counts {
            next.counted.insert(duty, (call, receipt));
        }
        let before = next.given_up.clone();
        next.close_spent();
        let closes_waiting = next
            .given_up
            .difference(&before)
            .any(|duty| waiting_before.contains(duty));
        if closes_waiting {
            return Err(Refusal::UnsettledUsable);
        }
        *self = next;
        Ok(())
    }

    /// Ends the attempt at its deadline. The lost call stays charged and may
    /// be replaced while replacements remain.
    pub fn expire(&mut self, call: CallId) -> Result<(), Refusal> {
        if self.ended {
            return Err(Refusal::Ended);
        }
        let Some(_record) = self.calls.get(&call) else {
            return Err(Refusal::UnknownCall);
        };
        let duty = call.0;
        if self.current.get(&duty) != Some(&call) {
            return Err(Refusal::NotCurrent);
        }
        if !self.needed(duty) {
            return Err(Refusal::NotNeeded);
        }
        if !self.pending(duty) {
            return Err(Refusal::NotPending);
        }
        if self.waiting_usable(duty) {
            return Err(Refusal::UnsettledUsable);
        }
        let mut next = self.clone();
        next.calls.get_mut(&call).expect("known call").over = true;
        next.ready.remove(&call);
        let before = next.given_up.clone();
        next.close_spent();
        if next.given_up.len() > before.len() && next.has_saved() {
            return Err(Refusal::UnsettledUsable);
        }
        *self = next;
        Ok(())
    }

    /// Starts a replacement for a duty while the record allows one. Any
    /// stored reply, usable or damaged, current or late, of any duty, must be
    /// settled first.
    pub fn replace(&mut self, duty: DutyId) -> Result<CallId, Refusal> {
        if self.ended {
            return Err(Refusal::Ended);
        }
        if !self.duties.contains(&duty) {
            return Err(Refusal::UnknownDuty);
        }
        if !self.needed(duty) || !self.current.contains_key(&duty) {
            return Err(Refusal::NotNeeded);
        }
        if self.replaced() >= self.replacements_allowed {
            return Err(Refusal::ReplacementsExhausted);
        }
        if self.has_saved() {
            return Err(Refusal::UnsettledUsable);
        }
        self.admit(duty)
    }

    /// Gives up one duty. Nothing counts for it afterwards; a later High
    /// finding still counts. Any stored reply, usable or damaged, current or
    /// late, of any duty, must be settled first.
    pub fn give_up(&mut self, duty: DutyId) -> Result<(), Refusal> {
        if self.ended {
            return Err(Refusal::Ended);
        }
        if !self.duties.contains(&duty) {
            return Err(Refusal::UnknownDuty);
        }
        if !self.needed(duty) {
            return Err(Refusal::NotNeeded);
        }
        if self.has_saved() {
            return Err(Refusal::UnsettledUsable);
        }
        self.given_up.insert(duty);
        Ok(())
    }

    /// Ends the run after a crash or cancellation: every open duty is given up
    /// in the same record, open calls stay charged, and no new work starts.
    /// Any stored reply must be settled first. Late replies may still settle
    /// the account and keep High findings.
    pub fn close_after_crash(&mut self) -> Result<(), Refusal> {
        if self.ended {
            return Err(Refusal::Ended);
        }
        if self.has_saved() {
            return Err(Refusal::UnsettledUsable);
        }
        self.ended = true;
        let needed: Vec<DutyId> = self
            .duties
            .iter()
            .copied()
            .filter(|duty| self.needed(*duty))
            .collect();
        self.given_up.extend(needed);
        self.ready.clear();
        Ok(())
    }
}
