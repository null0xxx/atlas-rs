//! The account of model calls, checked against an independent model of
//! `docs/models/Calls.tla` and against planted faults.
//!
//! Each test states what a pass shows and what it does not show. Every order
//! of a small scripted set of events is tried on both the account and the
//! model; the model is written from the TLA+ model and the milestone 1
//! specification, not from `src/calls.rs`. A refusal changes neither side, and
//! every accepted step must leave the same observable account on both sides.
use atlas_kernel::calls::{
    Account, CallId, DutyId, Event, Receipt, ReceiptId, ReceiptKind, Refusal, Tokens,
};
use std::collections::{BTreeMap, BTreeSet};

fn duty(n: u32) -> DutyId {
    DutyId(n)
}
fn call(duty: DutyId, index: u32) -> CallId {
    CallId(duty, index)
}
fn rid(n: u32) -> ReceiptId {
    ReceiptId(n)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Planted {
    None,
    SecondAnswerCounts,
    DamagedCounts,
    GivenUpCounts,
    LateAnswerCounts,
    LateHighDropped,
    LimitNotCheckedAgain,
    SendChecksOnlyTotal,
    ReplacementNotCountedFromRecord,
    SavedReplyOverlooked,
    SiblingOverlooked,
    ReplacedIsFree,
    ConflictTakesLower,
    ConflictTakesMaxOnly,
    StepsCountsAllFailed,
    RefusalStaysCharged,
    StoredRepliesFilteredToUsable,
    SameIdConflictDropped,
    SettleBlockedOverAnySaved,
}

#[derive(Clone, Debug)]
struct ModelCall {
    duty: DutyId,
    sent: bool,
    over: bool,
    receipts: BTreeMap<ReceiptId, Receipt>,
}

/// A direct transcription of the variables of `docs/models/Calls.tla`, with
/// the receipt store treated as durable at `Save`. It deliberately keeps its
/// own state and formulas instead of calling into `src/calls.rs`.
#[derive(Clone, Debug)]
struct Model {
    duties: BTreeSet<DutyId>,
    replacements: u32,
    reserve: Tokens,
    limit: Tokens,
    calls: BTreeMap<CallId, ModelCall>,
    current: BTreeMap<DutyId, CallId>,
    counts: BTreeMap<DutyId, BTreeSet<(CallId, ReceiptId)>>,
    given: BTreeSet<DutyId>,
    ended: bool,
    ready: BTreeSet<CallId>,
    saved: BTreeMap<(CallId, ReceiptId), Receipt>,
    high: BTreeSet<(CallId, ReceiptId)>,
    fault: Planted,
}

impl Model {
    fn new(
        duties: impl IntoIterator<Item = DutyId>,
        replacements: u32,
        reserve: Tokens,
        limit: Tokens,
        fault: Planted,
    ) -> Self {
        Self {
            duties: duties.into_iter().collect(),
            replacements,
            reserve,
            limit,
            calls: BTreeMap::new(),
            current: BTreeMap::new(),
            counts: BTreeMap::new(),
            given: BTreeSet::new(),
            ended: false,
            ready: BTreeSet::new(),
            saved: BTreeMap::new(),
            high: BTreeSet::new(),
            fault,
        }
    }

    fn has_count(&self, duty: DutyId) -> bool {
        self.counts
            .get(&duty)
            .is_some_and(|counts| !counts.is_empty())
    }
    fn needed(&self, duty: DutyId) -> bool {
        self.duties.contains(&duty) && !self.given.contains(&duty) && !self.has_count(duty)
    }
    fn pending(&self, duty: DutyId) -> bool {
        let Some(call) = self.current.get(&duty).and_then(|c| self.calls.get(c)) else {
            return false;
        };
        call.receipts.is_empty() && !call.over
    }
    fn replaced(&self) -> u32 {
        (self.calls.len() as u32).saturating_sub(self.current.len() as u32)
    }
    fn steps(&self) -> u32 {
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
        let left = self.replacements.saturating_sub(self.replaced());
        if self.fault == Planted::StepsCountsAllFailed {
            first + failed
        } else {
            first + failed.min(left)
        }
    }
    fn use_of(receipt: &Receipt) -> Tokens {
        if receipt.kind == ReceiptKind::Refused {
            0
        } else {
            receipt.usage
        }
    }
    fn charge(&self, id: CallId) -> Option<Tokens> {
        let call = self.calls.get(&id)?;
        let receipts: Vec<&Receipt> = call.receipts.values().collect();
        if receipts.is_empty() {
            if self.fault == Planted::ReplacedIsFree && self.current.get(&call.duty) != Some(&id) {
                return Some(0);
            }
            return Some(self.reserve);
        }
        if receipts.len() == 1 {
            let receipt = receipts[0];
            if self.fault == Planted::RefusalStaysCharged && Self::use_of(receipt) == 0 {
                return Some(self.reserve);
            }
            return Some(Self::use_of(receipt));
        }
        if receipts.iter().all(|r| r.kind == ReceiptKind::Refused) {
            return Some(0);
        }
        let usages: Vec<Tokens> = receipts.iter().map(|r| Self::use_of(r)).collect();
        if self.fault == Planted::ConflictTakesLower {
            return Some(usages.into_iter().min().unwrap_or(0));
        }
        if self.fault == Planted::ConflictTakesMaxOnly {
            return Some(usages.into_iter().max().unwrap_or(0));
        }
        Some(self.reserve.max(usages.into_iter().max().unwrap_or(0)))
    }
    fn total(&self) -> Tokens {
        self.calls
            .keys()
            .filter_map(|id| self.charge(*id))
            .fold(0, Tokens::saturating_add)
    }
    fn still_covered(&self) -> bool {
        u128::from(self.total()) + u128::from(self.reserve) * u128::from(self.steps())
            <= u128::from(self.limit)
    }
    fn waiting(&self, duty: DutyId) -> bool {
        if !self.needed(duty) {
            return false;
        }
        let Some(call_id) = self.current.get(&duty) else {
            return false;
        };
        let Some(record) = self.calls.get(call_id) else {
            return false;
        };
        self.saved.iter().any(|((call, id), receipt)| {
            call == call_id
                && receipt.kind == ReceiptKind::Answer
                && !record.receipts.contains_key(id)
        })
    }
    fn waiting_any(&self) -> bool {
        self.duties.iter().any(|duty| self.waiting(*duty))
    }
    fn has_unsettled_saved(&self) -> bool {
        self.saved.iter().any(|((call, receipt), _)| {
            self.calls
                .get(call)
                .is_some_and(|record| !record.receipts.contains_key(receipt))
        })
    }
    fn replace_saved_blocked(&self, duty: DutyId) -> bool {
        match self.fault {
            Planted::SavedReplyOverlooked => false,
            Planted::SiblingOverlooked => self.waiting(duty),
            Planted::StoredRepliesFilteredToUsable => self.waiting_any(),
            _ => self.has_unsettled_saved(),
        }
    }
    fn duty_saved_blocked(&self, duty: DutyId) -> bool {
        match self.fault {
            Planted::SavedReplyOverlooked => false,
            Planted::SiblingOverlooked | Planted::StoredRepliesFilteredToUsable => {
                self.waiting(duty)
            }
            _ => self.has_unsettled_saved(),
        }
    }
    fn close_saved_blocked(&self) -> bool {
        match self.fault {
            Planted::SavedReplyOverlooked
            | Planted::SiblingOverlooked
            | Planted::StoredRepliesFilteredToUsable => self.waiting_any(),
            _ => self.has_unsettled_saved(),
        }
    }
    fn give_up_saved_blocked(&self) -> bool {
        match self.fault {
            Planted::SavedReplyOverlooked => false,
            Planted::SiblingOverlooked | Planted::StoredRepliesFilteredToUsable => {
                self.waiting_any()
            }
            _ => self.has_unsettled_saved(),
        }
    }
    fn close_spent(&mut self) {
        if self.replaced() < self.replacements {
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
        self.given.extend(spent);
    }
    fn next_call(&self, duty: DutyId) -> CallId {
        let index = self.calls.keys().filter(|id| id.0 == duty).count() as u32;
        CallId(duty, index)
    }

    fn apply(&mut self, event: Event) -> Result<Option<CallId>, ()> {
        match event {
            Event::Begin(duty) => self.begin(duty).map(Some),
            Event::Send(id) => self.send(id).map(|()| None),
            Event::Save { call, receipt } => self.save(call, receipt).map(|()| None),
            Event::Settle { call, receipt } => self.settle(call, receipt).map(|()| None),
            Event::Expire(id) => self.expire(id).map(|()| None),
            Event::Replace(duty) => self.replace(duty).map(Some),
            Event::GiveUp(duty) => self.give_up(duty).map(|()| None),
            Event::Close => self.close_after_crash().map(|()| None),
        }
    }

    fn begin(&mut self, duty: DutyId) -> Result<CallId, ()> {
        if self.ended
            || !self.duties.contains(&duty)
            || !self.needed(duty)
            || self.current.contains_key(&duty)
        {
            return Err(());
        }
        let mut next = self.clone();
        let id = next.next_call(duty);
        next.calls.insert(
            id,
            ModelCall {
                duty,
                sent: false,
                over: false,
                receipts: BTreeMap::new(),
            },
        );
        next.current.insert(duty, id);
        next.ready.insert(id);
        let before_given = next.given.clone();
        next.close_spent();
        if next.given.len() > before_given.len() && next.give_up_saved_blocked() {
            return Err(());
        }
        if !next.still_covered() {
            return Err(());
        }
        *self = next;
        Ok(id)
    }

    fn replace(&mut self, duty: DutyId) -> Result<CallId, ()> {
        if self.ended
            || !self.duties.contains(&duty)
            || !self.needed(duty)
            || !self.current.contains_key(&duty)
        {
            return Err(());
        }
        if self.fault != Planted::ReplacementNotCountedFromRecord
            && self.replaced() >= self.replacements
        {
            return Err(());
        }
        if self.replace_saved_blocked(duty) {
            return Err(());
        }
        let mut next = self.clone();
        let id = next.next_call(duty);
        next.calls.insert(
            id,
            ModelCall {
                duty,
                sent: false,
                over: false,
                receipts: BTreeMap::new(),
            },
        );
        next.current.insert(duty, id);
        next.ready.insert(id);
        let before_given = next.given.clone();
        next.close_spent();
        if next.given.len() > before_given.len() && next.give_up_saved_blocked() {
            return Err(());
        }
        if !next.still_covered() {
            return Err(());
        }
        *self = next;
        Ok(id)
    }

    fn send(&mut self, id: CallId) -> Result<(), ()> {
        if self.ended {
            return Err(());
        }
        let Some(call) = self.calls.get(&id) else {
            return Err(());
        };
        let duty = call.duty;
        if self.current.get(&duty) != Some(&id)
            || !self.needed(duty)
            || call.over
            || call.sent
            || !self.ready.contains(&id)
        {
            return Err(());
        }
        if self.fault != Planted::LimitNotCheckedAgain {
            let covered = if self.fault == Planted::SendChecksOnlyTotal {
                self.total() <= self.limit
            } else {
                self.still_covered()
            };
            if !covered {
                return Err(());
            }
        }
        self.calls.get_mut(&id).unwrap().sent = true;
        self.ready.remove(&id);
        Ok(())
    }

    fn save(&mut self, id: CallId, receipt: Receipt) -> Result<(), ()> {
        let Some(call) = self.calls.get(&id) else {
            return Err(());
        };
        if !call.sent {
            return Err(());
        }
        if let Some(existing) = self.saved.get(&(id, receipt.id)) {
            if *existing == receipt || self.fault == Planted::SameIdConflictDropped {
                return Ok(());
            }
            return Err(());
        }
        self.saved.insert((id, receipt.id), receipt);
        Ok(())
    }

    fn settle(&mut self, id: CallId, receipt_id: ReceiptId) -> Result<(), ()> {
        let Some(call) = self.calls.get(&id) else {
            return Err(());
        };
        if call.receipts.contains_key(&receipt_id) {
            return Ok(());
        }
        let Some(receipt) = self.saved.get(&(id, receipt_id)).copied() else {
            return Err(());
        };
        let duty = call.duty;
        let waiting_before: BTreeSet<DutyId> = self
            .duties
            .iter()
            .copied()
            .filter(|duty| self.waiting(*duty))
            .collect();
        let mut next = self.clone();
        let usable = receipt.kind == ReceiptKind::Answer || next.fault == Planted::DamagedCounts;
        let may_count = usable
            && (!next.has_count(duty) || next.fault == Planted::SecondAnswerCounts)
            && (!next.given.contains(&duty) || next.fault == Planted::GivenUpCounts)
            && !next.ended
            && (next.current.get(&duty) == Some(&id) || next.fault == Planted::LateAnswerCounts);
        next.calls
            .get_mut(&id)
            .unwrap()
            .receipts
            .insert(receipt_id, receipt);
        if receipt.high_finding && (next.fault != Planted::LateHighDropped || may_count) {
            next.high.insert((id, receipt_id));
        }
        if may_count {
            next.counts
                .entry(duty)
                .or_default()
                .insert((id, receipt_id));
        }
        let before = next.given.clone();
        next.close_spent();
        let closes_waiting = next
            .given
            .difference(&before)
            .any(|duty| waiting_before.contains(duty));
        let blocked = match next.fault {
            Planted::SavedReplyOverlooked => false,
            Planted::SiblingOverlooked | Planted::StoredRepliesFilteredToUsable => {
                next.waiting_any()
            }
            Planted::SettleBlockedOverAnySaved => next.has_unsettled_saved(),
            _ => closes_waiting,
        };
        if next.given.len() > before.len() && blocked {
            return Err(());
        }
        *self = next;
        Ok(())
    }

    fn expire(&mut self, id: CallId) -> Result<(), ()> {
        if self.ended {
            return Err(());
        }
        let Some(call) = self.calls.get(&id) else {
            return Err(());
        };
        let duty = call.duty;
        if self.current.get(&duty) != Some(&id)
            || !self.needed(duty)
            || !self.pending(duty)
            || self.waiting(duty)
        {
            return Err(());
        }
        let mut next = self.clone();
        next.calls.get_mut(&id).unwrap().over = true;
        let before = next.given.clone();
        next.close_spent();
        let blocked = match next.fault {
            Planted::SavedReplyOverlooked => false,
            Planted::SiblingOverlooked | Planted::StoredRepliesFilteredToUsable => {
                next.waiting_any()
            }
            _ => next.has_unsettled_saved(),
        };
        if next.given.len() > before.len() && blocked {
            return Err(());
        }
        *self = next;
        Ok(())
    }

    fn give_up(&mut self, duty: DutyId) -> Result<(), ()> {
        if self.ended
            || !self.duties.contains(&duty)
            || !self.needed(duty)
            || self.duty_saved_blocked(duty)
        {
            return Err(());
        }
        self.given.insert(duty);
        Ok(())
    }

    fn close_after_crash(&mut self) -> Result<(), ()> {
        if self.ended || self.close_saved_blocked() {
            return Err(());
        }
        self.ended = true;
        let needed: Vec<DutyId> = self
            .duties
            .iter()
            .copied()
            .filter(|duty| self.needed(*duty))
            .collect();
        self.given.extend(needed);
        Ok(())
    }

    fn snapshot(&self, duties: &[DutyId]) -> Snapshot {
        let mut current = Vec::new();
        let mut counted = Vec::new();
        let mut given = Vec::new();
        let mut waiting = Vec::new();
        for duty in duties {
            if let Some(id) = self.current.get(duty) {
                current.push((*duty, *id));
            }
            if let Some(pairs) = self.counts.get(duty) {
                for (id, receipt) in pairs {
                    counted.push((*duty, *id, *receipt));
                }
            }
            if self.given.contains(duty) {
                given.push(*duty);
            }
            if self.waiting(*duty) {
                waiting.push(*duty);
            }
        }
        let calls = self
            .calls
            .iter()
            .map(|(id, call)| CallSnap {
                call: *id,
                sent: call.sent,
                over: call.over,
                charge: self.charge(*id),
                receipts: call
                    .receipts
                    .iter()
                    .map(|(id, r)| (*id, r.kind, r.usage, r.high_finding))
                    .collect(),
            })
            .collect();
        Snapshot {
            calls,
            current,
            counted,
            given,
            waiting,
            high: self.high.iter().copied().collect(),
            total: self.total(),
            steps: self.steps(),
            replaced: self.replaced(),
            still_covered: self.still_covered(),
            ended: self.ended,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct CallSnap {
    call: CallId,
    sent: bool,
    over: bool,
    charge: Option<Tokens>,
    receipts: Vec<(ReceiptId, ReceiptKind, Tokens, bool)>,
}

#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    calls: Vec<CallSnap>,
    current: Vec<(DutyId, CallId)>,
    counted: Vec<(DutyId, CallId, ReceiptId)>,
    given: Vec<DutyId>,
    waiting: Vec<DutyId>,
    high: Vec<(CallId, ReceiptId)>,
    total: Tokens,
    steps: u32,
    replaced: u32,
    still_covered: bool,
    ended: bool,
}

fn snapshot_account(account: &Account, duties: &[DutyId]) -> Snapshot {
    let mut current = Vec::new();
    let mut counted = Vec::new();
    let mut given = Vec::new();
    let mut waiting = Vec::new();
    for duty in duties {
        if let Some(id) = account.current_call(*duty) {
            current.push((*duty, id));
        }
        if let Some((id, receipt)) = account.counted_answer(*duty) {
            counted.push((*duty, id, receipt));
        }
        if account.given_up(*duty) {
            given.push(*duty);
        }
        if account.waiting_usable(*duty) {
            waiting.push(*duty);
        }
    }
    let calls = account
        .call_ids()
        .into_iter()
        .map(|id| CallSnap {
            call: id,
            sent: account.is_sent(id),
            over: account.is_over(id),
            charge: account.charge(id),
            receipts: account
                .receipts(id)
                .into_iter()
                .map(|r| (r.id, r.kind, r.usage, r.high_finding))
                .collect(),
        })
        .collect();
    Snapshot {
        calls,
        current,
        counted,
        given,
        waiting,
        high: account.high_findings(),
        total: account.total(),
        steps: account.steps(),
        replaced: account.replaced(),
        still_covered: account.still_covered(),
        ended: account.ended(),
    }
}

fn check_invariants(account: &Account, duties: &[DutyId]) {
    let mut expected_high = Vec::new();
    for id in account.call_ids() {
        let receipts = account.receipts(id);
        for receipt in &receipts {
            if receipt.high_finding {
                expected_high.push((id, receipt.id));
            }
        }
        let expected_charge = if receipts.is_empty() {
            account.reserve()
        } else if receipts.iter().all(|r| r.kind == ReceiptKind::Refused) {
            0
        } else if receipts.len() == 1 {
            if receipts[0].kind == ReceiptKind::Refused {
                0
            } else {
                receipts[0].usage
            }
        } else {
            let max = receipts
                .iter()
                .map(|r| {
                    if r.kind == ReceiptKind::Refused {
                        0
                    } else {
                        r.usage
                    }
                })
                .max()
                .unwrap_or(0);
            account.reserve().max(max)
        };
        assert_eq!(
            account.charge(id),
            Some(expected_charge),
            "charge of {id:?} follows Calls.tla"
        );
    }
    expected_high.sort();
    assert_eq!(
        account.high_findings(),
        expected_high,
        "every settled High finding is kept, late and damaged included"
    );
    for duty in duties {
        if let Some((id, receipt_id)) = account.counted_answer(*duty) {
            assert!(!account.given_up(*duty));
            assert_eq!(account.current_call(*duty), Some(id));
            let receipt = account
                .receipts(id)
                .into_iter()
                .find(|r| r.id == receipt_id)
                .expect("counted receipt is recorded");
            assert_eq!(receipt.kind, ReceiptKind::Answer);
            assert!((id.0) == *duty);
        }
        if account.given_up(*duty) {
            assert_eq!(account.counted_answer(*duty), None);
        }
        if !account.ended()
            && account.counted_answer(*duty).is_none()
            && !account.given_up(*duty)
            && let Some(id) = account.current_call(*duty)
        {
            let pending = account.receipts(id).is_empty() && !account.is_over(id);
            if !pending && account.replaced() >= account.replacements() {
                panic!("a spent duty stays open: {duty:?}");
            }
        }
    }
    assert!(account.replaced() <= account.replacements());
    assert!(
        account.call_ids().len() <= duties.len() + account.replacements() as usize,
        "calls stay inside duties plus replacements"
    );
    assert_eq!(
        account.still_covered(),
        u128::from(account.total()) + u128::from(account.reserve()) * u128::from(account.steps())
            <= u128::from(account.limit())
    );
}

fn compare_step(account: &mut Account, model: &mut Model, event: Event, duties: &[DutyId]) {
    let before_account = snapshot_account(account, duties);
    let before_model = model.snapshot(duties);
    let account_result = account.apply(event);
    let model_result = model.apply(event);
    assert_eq!(
        account_result.is_ok(),
        model_result.is_ok(),
        "acceptance differs for {event:?}: account={account_result:?} model={model_result:?}"
    );
    match (&account_result, &model_result) {
        (Ok(account_call), Ok(model_call)) => {
            assert_eq!(
                account_call, model_call,
                "returned call differs for {event:?}"
            );
        }
        (Err(_), Err(_)) => {
            assert_eq!(
                snapshot_account(account, duties),
                before_account,
                "a refused event changed the account"
            );
            assert_eq!(
                model.snapshot(duties),
                before_model,
                "a refused event changed the model"
            );
        }
        _ => {}
    }
    assert_eq!(
        snapshot_account(account, duties),
        model.snapshot(duties),
        "account and model differ after {event:?}"
    );
    check_invariants(account, duties);
}

fn new_pair(
    duties: &[DutyId],
    replacements: u32,
    reserve: Tokens,
    limit: Tokens,
) -> (Account, Model) {
    (
        Account::new(duties.iter().copied(), replacements, reserve, limit),
        Model::new(
            duties.iter().copied(),
            replacements,
            reserve,
            limit,
            Planted::None,
        ),
    )
}

fn permutations<T: Copy>(items: &[T]) -> Vec<Vec<T>> {
    if items.is_empty() {
        return vec![Vec::new()];
    }
    let mut result = Vec::new();
    for i in 0..items.len() {
        let mut rest = items.to_vec();
        let fixed = rest.remove(i);
        for mut tail in permutations(&rest) {
            let mut order = vec![fixed];
            order.append(&mut tail);
            result.push(order);
        }
    }
    result
}

fn all_orders_match_model(
    duties: &[DutyId],
    replacements: u32,
    reserve: Tokens,
    limit: Tokens,
    setup: &[Event],
    events: &[Event],
) {
    let orders = permutations(events);
    for order in orders {
        let (mut account, mut model) = new_pair(duties, replacements, reserve, limit);
        for event in setup {
            compare_step(&mut account, &mut model, *event, duties);
        }
        for event in &order {
            compare_step(&mut account, &mut model, *event, duties);
        }
    }
}

/// A pass shows: for two duties, one replacement, a late High finding, a
/// damaged reply, a double receipt and giving up, every one of the 720 orders
/// gives the same acceptance, answer and charge on the account and the model,
/// and no duty has two answers or keeps a spent duty open.
/// It does not show: histories with more duties, more replacements or more
/// faults than these.
/// Planted faults: `planted_faults_are_refused` shows that wrong counting,
/// charging, waiting, replacement and limit rules are noticed.
#[test]
fn every_order_of_replacement_late_damaged_and_answers_matches_the_model() {
    let d1 = duty(1);
    let d2 = duty(2);
    let setup = [
        Event::Begin(d1),
        Event::Begin(d2),
        Event::Send(call(d1, 0)),
        Event::Send(call(d2, 0)),
        Event::Expire(call(d1, 0)),
    ];
    let events = [
        Event::Replace(d1),
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::answer(rid(1), 4).with_high_finding(),
        },
        Event::Settle {
            call: call(d1, 0),
            receipt: rid(1),
        },
        Event::Save {
            call: call(d2, 0),
            receipt: Receipt::damaged(rid(2), 1),
        },
        Event::Settle {
            call: call(d2, 0),
            receipt: rid(2),
        },
        Event::GiveUp(d2),
    ];
    all_orders_match_model(&[d1, d2], 1, 2, 12, &setup, &events);
}

/// A pass shows: every order of saving a sound reply, settling it, ending the
/// attempt, replacing, sending the replacement and closing the run agrees
/// with the model. A usable saved answer is never replaced or closed over,
/// and after the close no new answer counts.
/// It does not show: a history with a failed flush or power loss.
/// Planted faults: `planted_faults_are_refused` shows that overlooking a
/// saved sound answer or counting an answer after the end is noticed.
#[test]
fn every_order_of_sound_reply_replacement_and_close_matches_the_model() {
    let d1 = duty(1);
    let setup = [Event::Begin(d1), Event::Send(call(d1, 0))];
    let events = [
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::answer(rid(1), 2).with_high_finding(),
        },
        Event::Settle {
            call: call(d1, 0),
            receipt: rid(1),
        },
        Event::Expire(call(d1, 0)),
        Event::Replace(d1),
        Event::Send(call(d1, 1)),
        Event::Close,
    ];
    all_orders_match_model(&[d1], 1, 2, 10, &setup, &events);
}

/// A pass shows: every order of a damaged reply and a sound answer to the
/// same call, giving up and closing agrees with the model. A damaged reply
/// never counts, a sound answer may count after it, and nothing counts after
/// the duty is given up or the run is closed.
/// It does not show: two calls that use more than the reservation.
/// Planted faults: `planted_faults_are_refused` shows that counting a damaged
/// reply or counting after giving up is noticed.
#[test]
fn every_order_of_damaged_then_sound_answer_and_giving_up_matches_the_model() {
    let d1 = duty(1);
    let d2 = duty(2);
    let setup = [
        Event::Begin(d1),
        Event::Begin(d2),
        Event::Send(call(d1, 0)),
        Event::Send(call(d2, 0)),
    ];
    let events = [
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::damaged(rid(1), 1).with_high_finding(),
        },
        Event::Settle {
            call: call(d1, 0),
            receipt: rid(1),
        },
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::answer(rid(2), 3),
        },
        Event::Settle {
            call: call(d1, 0),
            receipt: rid(2),
        },
        Event::GiveUp(d1),
        Event::Close,
    ];
    all_orders_match_model(&[d1, d2], 0, 2, 12, &setup, &events);
}

/// A pass shows: every order of saving a damaged reply with a High finding,
/// repeating it identically, attempting a conflicting receipt under the same
/// call and ReceiptId, settling it, replacing, giving up and closing agrees
/// with the model. The identical repeat is kept once, the conflicting receipt
/// is refused with no change while the first is saved or already settled, and
/// the unsettled damaged reply blocks replacing, giving up and closing.
/// It does not show: histories with several duties, several replacements or
/// several conflicting receipts.
/// Planted faults: `StoredRepliesFilteredToUsable` and
/// `SameIdConflictDropped` are refused by the model comparison in
/// `planted_faults_are_refused`.
#[test]
fn every_order_of_stored_replies_conflicts_and_settling_matches_the_model() {
    let d1 = duty(1);
    let setup = [
        Event::Begin(d1),
        Event::Send(call(d1, 0)),
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::damaged(rid(1), 1).with_high_finding(),
        },
    ];
    let events = [
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::damaged(rid(1), 1).with_high_finding(),
        },
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::answer(rid(1), 5).with_high_finding(),
        },
        Event::Settle {
            call: call(d1, 0),
            receipt: rid(1),
        },
        Event::Replace(d1),
        Event::GiveUp(d1),
        Event::Close,
    ];
    all_orders_match_model(&[d1], 1, 2, 12, &setup, &events);
}

/// A pass shows: for two duties with replacements exhausted and a damaged
/// reply saved for each, every order of saving, settling and closing agrees
/// with the model. Settling either damaged reply makes progress and gives its
/// duty up even while the other saved reply remains; closing waits for both.
/// It does not show: a usable saved answer; that is covered by
/// `every_order_of_the_narrow_settle_guard_matches_the_model`.
/// Planted fault: refusing a settle while any other saved reply remains
/// (`SettleBlockedOverAnySaved`) is refused by the model comparison.
#[test]
fn every_order_of_settling_two_duties_with_replacements_exhausted_matches_the_model() {
    let d1 = duty(1);
    let d2 = duty(2);
    let setup = [
        Event::Begin(d1),
        Event::Begin(d2),
        Event::Send(call(d1, 0)),
        Event::Send(call(d2, 0)),
    ];
    let events = [
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::damaged(rid(1), 3).with_high_finding(),
        },
        Event::Save {
            call: call(d2, 0),
            receipt: Receipt::damaged(rid(2), 4).with_high_finding(),
        },
        Event::Settle {
            call: call(d1, 0),
            receipt: rid(1),
        },
        Event::Settle {
            call: call(d2, 0),
            receipt: rid(2),
        },
        Event::Close,
    ];
    all_orders_match_model(&[d1, d2], 0, 2, 20, &setup, &events);
}

/// A pass shows: for one duty with replacements exhausted and two damaged
/// receipts saved on its spent call, every order of saving and settling both
/// agrees with the model. The first settle gives the duty up while the second
/// receipt remains saved, and the second still settles as a late reply with
/// its usage and High finding.
/// It does not show: several duties or replacements; those are covered by the
/// sibling all-order tests.
/// Planted fault: refusing a settle while any other saved reply remains
/// (`SettleBlockedOverAnySaved`) is refused by the model comparison.
#[test]
fn every_order_of_two_damaged_receipts_on_one_spent_call_matches_the_model() {
    let d1 = duty(1);
    let setup = [Event::Begin(d1), Event::Send(call(d1, 0))];
    let events = [
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::damaged(rid(1), 1).with_high_finding(),
        },
        Event::Save {
            call: call(d1, 0),
            receipt: Receipt::damaged(rid(2), 3).with_high_finding(),
        },
        Event::Settle {
            call: call(d1, 0),
            receipt: rid(1),
        },
        Event::Settle {
            call: call(d1, 0),
            receipt: rid(2),
        },
    ];
    all_orders_match_model(&[d1], 0, 2, 20, &setup, &events);
}

/// A pass shows: every order of saving a damaged reply and a usable answer on
/// the current call of a duty with no replacements left, settling them and
/// closing agrees with the model. The narrow settle guard refuses to give the
/// duty up over the saved usable answer, but settling that answer first lets
/// it count and then lets the damaged reply settle late.
/// It does not show: the broader stored-reply refusal for replace, give up,
/// expire and close; those are covered by their own all-order tests.
/// Planted fault: letting a settle abandon a saved usable answer
/// (`SavedReplyOverlooked`) is refused by the model comparison.
#[test]
fn every_order_of_the_narrow_settle_guard_matches_the_model() {
    let d1 = duty(1);
    let d2 = duty(2);
    let setup = [
        Event::Begin(d1),
        Event::Begin(d2),
        Event::Send(call(d1, 0)),
        Event::Send(call(d2, 0)),
        Event::Expire(call(d1, 0)),
        Event::Expire(call(d2, 0)),
        Event::Replace(d1),
        Event::Send(call(d1, 1)),
    ];
    let events = [
        Event::Save {
            call: call(d1, 1),
            receipt: Receipt::damaged(rid(1), 1).with_high_finding(),
        },
        Event::Save {
            call: call(d1, 1),
            receipt: Receipt::answer(rid(2), 2),
        },
        Event::Settle {
            call: call(d1, 1),
            receipt: rid(1),
        },
        Event::Settle {
            call: call(d1, 1),
            receipt: rid(2),
        },
        Event::Close,
    ];
    all_orders_match_model(&[d1, d2], 1, 2, 20, &setup, &events);
}

/// A pass shows: the coder starts only if the limit covers its call and every
/// first call and required replacement still to be paid, and the limit is
/// checked again directly before sending after another reply used more than
/// its reservation.
/// It does not show: that a reply never exceeds its reservation.
/// Planted fault: skipping the rest of the calls admits a call under a limit
/// of 7 and is refused; skipping the check before sending would send the
/// second call and is refused.
#[test]
fn admission_and_sending_check_the_limit_and_the_steps_still_to_pay() {
    let duties = [duty(1), duty(2), duty(3), duty(4)];
    let mut too_small = Account::new(duties, 1, 2, 7);
    assert_eq!(too_small.begin(duty(1)), Err(Refusal::LimitUncovered));
    assert_eq!(too_small.call_ids(), Vec::new());

    let mut account = Account::new(duties, 1, 2, 8);
    assert_eq!(account.begin(duty(1)), Ok(call(duty(1), 0)));
    assert_eq!(account.total(), 2);
    assert_eq!(account.steps(), 3);
    for duty in duties[1..].iter().copied() {
        account.begin(duty).unwrap();
    }
    assert_eq!(account.total(), 8);
    assert!(account.still_covered());

    let d1 = duty(1);
    let d2 = duty(2);
    let mut account = Account::new([d1, d2], 0, 2, 5);
    account.begin(d1).unwrap();
    account.begin(d2).unwrap();
    account.send(call(d1, 0)).unwrap();
    account
        .save_receipt(call(d1, 0), Receipt::answer(rid(1), 4))
        .unwrap();
    account.settle_receipt(call(d1, 0), rid(1)).unwrap();
    assert_eq!(
        account.send(call(d2, 0)),
        Err(Refusal::LimitUncovered),
        "the limit is checked again directly before sending"
    );
    assert!(!account.is_sent(call(d2, 0)));
    assert_eq!(account.send(call(d2, 0)), Err(Refusal::LimitUncovered));
}

/// A pass shows: the check directly before sending refuses a call when the
/// total alone fits the limit but the total plus the reserve for every step
/// still to pay does not. Two duties, one replacement, a reserve of 2 and a
/// limit of 4 begin both calls and settle a damaged reply of usage 1 for the
/// first; its total is 3, its failed duty still needs the one replacement, so
/// the second call is refused although `total <= limit`.
/// It does not show: a receipt that reports more than its reservation.
/// Planted fault: checking only `total <= limit` before sending
/// (`SendChecksOnlyTotal`) would accept the second call and is refused by the
/// model comparison.
#[test]
fn pre_send_limit_recheck_counts_the_reserve_for_failed_steps() {
    let d1 = duty(1);
    let d2 = duty(2);
    let mut account = Account::new([d1, d2], 1, 2, 4);
    account.begin(d1).unwrap();
    account.begin(d2).unwrap();
    account.send(call(d1, 0)).unwrap();
    account
        .save_receipt(call(d1, 0), Receipt::damaged(rid(1), 1))
        .unwrap();
    account.settle_receipt(call(d1, 0), rid(1)).unwrap();
    assert_eq!(account.total(), 3);
    assert!(account.total() <= account.limit());
    assert_eq!(
        account.steps(),
        1,
        "the failed duty still needs a replacement"
    );
    assert!(
        !account.still_covered(),
        "total 3 plus reserve 2 for one step exceeds limit 4"
    );
    assert_eq!(
        account.send(call(d2, 0)),
        Err(Refusal::LimitUncovered),
        "the pre-send check must cover the reserve for the failed duty"
    );
    assert!(!account.is_sent(call(d2, 0)));
    assert_eq!(account.call_ids(), vec![call(d1, 0), call(d2, 0)]);
}

/// A pass shows: replacements are counted from the record, the approved
/// number is never exceeded, and an attempt lost at its deadline with no
/// replacement left gives the duty up in the same state.
/// It does not show: that giving up is only done when it must be; it is also
/// allowed early while no usable answer is saved.
/// Planted fault: a replacement count that forgets a started replacement
/// would start a third call under a limit of one replacement and is refused.
#[test]
fn replacements_come_from_the_record_and_exhaustion_gives_up_the_duty() {
    let d1 = duty(1);
    let mut account = Account::new([d1], 1, 2, 6);
    let first = account.begin(d1).unwrap();
    account.send(first).unwrap();
    account.expire(first).unwrap();
    assert_eq!(account.replaced(), 0);
    assert!(!account.given_up(d1));
    let second = account.replace(d1).unwrap();
    assert_eq!(second, call(d1, 1));
    assert_eq!(account.replaced(), 1);
    assert!(account.is_sent(first));
    assert!(!account.is_sent(second));
    assert_eq!(account.replace(d1), Err(Refusal::ReplacementsExhausted));
    account.send(second).unwrap();
    account.expire(second).unwrap();
    assert!(
        account.given_up(d1),
        "no attempt runs and no replacement is left"
    );
    assert_eq!(account.replace(d1), Err(Refusal::NotNeeded));
    assert_eq!(account.counted_answer(d1), None);
    assert_eq!(account.call_ids().len(), 2);
}

/// A pass shows: with two replacements allowed, one replacement already used
/// and two failed open duties, `replaced()` is counted from the record and
/// `steps()` counts only the one replacement still left. The second
/// replacement is admitted at a limit of 8 (total 6 plus one step of 2),
/// gives up the other failed duty because the last replacement was spent, and
/// a further replacement is refused. At a limit of 7 the same admission is
/// refused with `LimitUncovered` and changes nothing.
/// It does not show: a history with more than two replacements or three duties.
/// Planted fault: counting a step for every failed duty beyond the
/// replacements left (`StepsCountsAllFailed`) is refused by the model
/// comparison.
#[test]
fn two_replacements_count_from_the_record_and_bound_admission() {
    let d1 = duty(1);
    let d2 = duty(2);

    let mut account = Account::new([d1, d2], 2, 2, 8);
    account.begin(d1).unwrap();
    account.begin(d2).unwrap();
    account.send(call(d1, 0)).unwrap();
    account.send(call(d2, 0)).unwrap();
    account.expire(call(d1, 0)).unwrap();
    let second = account.replace(d1).unwrap();
    assert_eq!(second, call(d1, 1));
    assert_eq!(account.replacements(), 2);
    assert_eq!(account.replaced(), 1);
    assert_eq!(account.steps(), 0);
    account.send(second).unwrap();
    account.expire(second).unwrap();
    assert_eq!(account.steps(), 1);
    account.expire(call(d2, 0)).unwrap();
    assert_eq!(
        account.steps(),
        1,
        "two failed duties share the one replacement left"
    );
    assert_eq!(account.replaced(), 1);
    assert_eq!(account.total(), 6);
    assert!(
        account.still_covered(),
        "limit 8 covers total 6 and one step"
    );
    let third = account.replace(d1).unwrap();
    assert_eq!(third, call(d1, 2));
    assert_eq!(account.replaced(), 2);
    assert_eq!(account.steps(), 0);
    assert!(
        account.given_up(d2),
        "the other failed duty is given up when the last replacement is used"
    );
    assert_eq!(account.replace(d1), Err(Refusal::ReplacementsExhausted));

    let mut bound = Account::new([d1, d2], 2, 2, 7);
    bound.begin(d1).unwrap();
    bound.begin(d2).unwrap();
    bound.send(call(d1, 0)).unwrap();
    bound.send(call(d2, 0)).unwrap();
    bound.expire(call(d1, 0)).unwrap();
    let second = bound.replace(d1).unwrap();
    bound.send(second).unwrap();
    bound.expire(second).unwrap();
    bound.expire(call(d2, 0)).unwrap();
    assert_eq!(bound.replaced(), 1);
    assert_eq!(bound.steps(), 1);
    assert_eq!(bound.total(), 6);
    assert!(bound.total() <= bound.limit());
    assert!(
        !bound.still_covered(),
        "total 6 plus one step of 2 exceeds 7"
    );
    assert_eq!(
        bound.replace(d1),
        Err(Refusal::LimitUncovered),
        "the second replacement is admitted only if the limit covers it"
    );
    assert_eq!(bound.replaced(), 1);
    assert_eq!(bound.current_call(d1), Some(second));
    assert!(!bound.given_up(d2));
    assert_eq!(bound.call_ids().len(), 3);
}

/// A pass shows: a damaged reply settles its usage and keeps a readable High
/// finding, never counts as an answer, and does not prevent a sound answer to
/// the same current call from counting. Two receipts for one call keep at
/// least the full reservation and the larger usage, and every High finding is
/// kept.
/// It does not show: what a damaged reply says beyond a readable High finding.
/// Planted fault: counting a damaged reply or taking the lower usage in a
/// conflict is refused by the model comparison.
#[test]
fn damaged_replies_never_count_but_their_usage_and_high_finding_count() {
    let d1 = duty(1);
    let mut account = Account::new([d1], 1, 2, 10);
    let first = account.begin(d1).unwrap();
    account.send(first).unwrap();
    let damaged = Receipt::damaged(rid(1), 2).with_high_finding();
    account.save_receipt(first, damaged).unwrap();
    account.settle_receipt(first, rid(1)).unwrap();
    assert_eq!(account.counted_answer(d1), None);
    assert_eq!(account.charge(first), Some(2));
    assert_eq!(account.high_findings(), vec![(first, rid(1))]);
    assert!(!account.given_up(d1));

    let sound = Receipt::answer(rid(2), 3);
    account.save_receipt(first, sound).unwrap();
    account.settle_receipt(first, rid(2)).unwrap();
    assert_eq!(account.counted_answer(d1), Some((first, rid(2))));
    assert_eq!(account.charge(first), Some(3), "larger of two receipts");

    let mut conflict = Account::new([d1], 0, 2, 20);
    let id = conflict.begin(d1).unwrap();
    conflict.send(id).unwrap();
    for (n, usage, high) in [(1, 5, true), (2, 1, true), (3, 0, false)] {
        let receipt = Receipt::answer(rid(n), usage);
        let receipt = if high {
            receipt.with_high_finding()
        } else {
            receipt
        };
        conflict.save_receipt(id, receipt).unwrap();
        conflict.settle_receipt(id, rid(n)).unwrap();
    }
    assert_eq!(conflict.counted_answer(d1), Some((id, rid(1))));
    assert_eq!(conflict.charge(id), Some(5), "full charge stays");
    assert_eq!(conflict.high_findings(), vec![(id, rid(1)), (id, rid(2))]);
}

/// A pass shows: two conflicting receipts for one call whose usages are below
/// the reservation still charge at least the reservation floor. With a
/// reserve of 2, receipts of usage 1 and 0 charge 1 while there is only one
/// receipt, then 2 once they conflict.
/// It does not show: that a single receipt below the reservation is raised to
/// the reservation; it is charged at exactly its usage.
/// Planted fault: taking only the larger usage in a conflict and forgetting
/// the reservation floor (`ConflictTakesMaxOnly`) is refused by the model
/// comparison.
#[test]
fn conflicting_receipts_below_the_reservation_keep_the_reservation_floor() {
    let d1 = duty(1);
    let mut account = Account::new([d1], 0, 2, 20);
    let id = account.begin(d1).unwrap();
    account.send(id).unwrap();
    account
        .save_receipt(id, Receipt::answer(rid(1), 1))
        .unwrap();
    account.settle_receipt(id, rid(1)).unwrap();
    assert_eq!(account.charge(id), Some(1));
    account
        .save_receipt(id, Receipt::answer(rid(2), 0))
        .unwrap();
    account.settle_receipt(id, rid(2)).unwrap();
    assert_eq!(
        account.charge(id),
        Some(2),
        "a conflict covers at least max(reserve, usages)"
    );
    assert_eq!(account.total(), 2);
    assert!(account.charge(id).unwrap() >= account.reserve());
}

/// A pass shows: a reply that arrives after replacement, giving up or the end
/// never counts as the duty's answer, still settles the call's usage, and
/// keeps a High finding. The same receipt twice is counted once. A second
/// answer for a counted duty never replaces the first.
/// It does not show: whether a late finding changes a verdict; this account
/// only keeps the finding.
/// Planted fault: letting a late or given-up answer count, or dropping a late
/// High finding, is refused by the model comparison.
#[test]
fn late_replies_settle_the_account_and_keep_their_high_finding() {
    let d1 = duty(1);

    let mut replaced = Account::new([d1], 1, 2, 10);
    let old = replaced.begin(d1).unwrap();
    replaced.send(old).unwrap();
    replaced.expire(old).unwrap();
    let new = replaced.replace(d1).unwrap();
    replaced.send(new).unwrap();
    let late = Receipt::answer(rid(1), 4).with_high_finding();
    replaced.save_receipt(old, late).unwrap();
    replaced.save_receipt(old, late).unwrap();
    replaced.settle_receipt(old, rid(1)).unwrap();
    replaced.settle_receipt(old, rid(1)).unwrap();
    assert_eq!(replaced.counted_answer(d1), None);
    assert_eq!(replaced.receipts(old).len(), 1);
    assert_eq!(replaced.charge(old), Some(4));
    assert_eq!(replaced.high_findings(), vec![(old, rid(1))]);
    let current = Receipt::answer(rid(2), 3);
    replaced.save_receipt(new, current).unwrap();
    replaced.settle_receipt(new, rid(2)).unwrap();
    assert_eq!(replaced.counted_answer(d1), Some((new, rid(2))));
    assert_eq!(replaced.total(), 7);

    let mut given = Account::new([d1], 0, 2, 10);
    let first = given.begin(d1).unwrap();
    given.send(first).unwrap();
    given.give_up(d1).unwrap();
    let late = Receipt::answer(rid(1), 3).with_high_finding();
    given.save_receipt(first, late).unwrap();
    given.settle_receipt(first, rid(1)).unwrap();
    assert_eq!(given.counted_answer(d1), None);
    assert_eq!(given.charge(first), Some(3));
    assert_eq!(given.high_findings(), vec![(first, rid(1))]);

    let mut closed = Account::new([d1], 0, 2, 10);
    let first = closed.begin(d1).unwrap();
    closed.send(first).unwrap();
    closed.close_after_crash().unwrap();
    let late = Receipt::answer(rid(1), 3).with_high_finding();
    closed.save_receipt(first, late).unwrap();
    closed.settle_receipt(first, rid(1)).unwrap();
    assert_eq!(closed.counted_answer(d1), None);
    assert!(closed.given_up(d1), "closing gives up every open duty");
    assert_eq!(closed.charge(first), Some(3));
    assert_eq!(closed.high_findings(), vec![(first, rid(1))]);
    assert_eq!(closed.begin(d1), Err(Refusal::Ended));
    assert_eq!(closed.send(first), Err(Refusal::Ended));
    assert_eq!(closed.replace(d1), Err(Refusal::Ended));
    assert_eq!(closed.give_up(d1), Err(Refusal::Ended));
    assert_eq!(closed.close_after_crash(), Err(Refusal::Ended));
}

/// A pass shows: a proof that a call was refused without cost is accepted
/// when it arrives, repeated, and also after giving up; it costs zero and
/// never fulfils a duty.
/// It does not show: that a refused call may be retried without using a
/// replacement; replacing it is a separate decision.
/// Planted fault: charging the reservation for a refused proof is refused by
/// the model comparison.
#[test]
fn a_refused_proof_costs_nothing_and_is_always_accepted() {
    let d1 = duty(1);
    let mut account = Account::new([d1], 1, 2, 10);
    let first = account.begin(d1).unwrap();
    account.send(first).unwrap();
    let proof = Receipt::refused(rid(1));
    account.save_receipt(first, proof).unwrap();
    account.save_receipt(first, proof).unwrap();
    account.settle_receipt(first, rid(1)).unwrap();
    account.settle_receipt(first, rid(1)).unwrap();
    assert_eq!(account.charge(first), Some(0));
    assert_eq!(account.counted_answer(d1), None);
    assert_eq!(account.receipts(first).len(), 1);
    let another = Receipt::refused(rid(2));
    account.save_receipt(first, another).unwrap();
    account.settle_receipt(first, rid(2)).unwrap();
    assert_eq!(account.charge(first), Some(0));
    assert_eq!(account.receipts(first).len(), 2);
    account.give_up(d1).unwrap();
    let late = Receipt::refused(rid(3));
    account.save_receipt(first, late).unwrap();
    account.settle_receipt(first, rid(3)).unwrap();
    assert_eq!(account.counted_answer(d1), None);
    assert_eq!(account.charge(first), Some(0));
}

/// A pass shows: one duty, two replacements, a reserve of 2 and a limit of 6;
/// after the first call expires and is replaced, a late saved answer of usage
/// 5 blocks the second replacement. The record never admits a call at total 6
/// once usage still lies in the store. Settling the saved reply first makes
/// the total 7 and leaves the limit uncovered, so no further call starts and
/// the account never admits another call beyond the limit. The late usage
/// itself may settle above the limit because the reply is truthful.
/// It does not show: what happens when a host lets a reply use more than its
/// reservation; only that no call is admitted once that usage is known or
/// still stored.
/// Planted fault: checking only usable answers of the current call
/// (`StoredRepliesFilteredToUsable`) would accept the replacement at total 6
/// and is refused by the model comparison.
#[test]
fn a_late_saved_reply_blocks_replacement_at_the_limit() {
    let d1 = duty(1);
    let mut account = Account::new([d1], 2, 2, 6);
    let first = account.begin(d1).unwrap();
    account.send(first).unwrap();
    account.expire(first).unwrap();
    let second = account.replace(d1).unwrap();
    assert_eq!(second, call(d1, 1));
    account.send(second).unwrap();
    account
        .save_receipt(first, Receipt::answer(rid(1), 5))
        .unwrap();
    account.expire(second).unwrap();
    assert!(
        account.total() <= account.limit(),
        "no admitted call has pushed the total over the limit"
    );
    let before = account.clone();
    assert_eq!(
        account.replace(d1),
        Err(Refusal::UnsettledUsable),
        "a late saved answer blocks the next replacement"
    );
    assert_eq!(account, before);
    assert_eq!(account.send(call(d1, 2)), Err(Refusal::UnknownCall));
    assert_eq!(account.total(), 4);

    account.settle_receipt(first, rid(1)).unwrap();
    assert_eq!(account.charge(first), Some(5));
    assert_eq!(account.total(), 7);
    assert!(!account.still_covered(), "total 7 is over limit 6");
    let before = account.clone();
    assert_eq!(
        account.replace(d1),
        Err(Refusal::LimitUncovered),
        "a settled late reply first leaves the limit uncovered"
    );
    assert_eq!(account, before);
    assert_eq!(account.call_ids(), vec![first, second]);
}

/// A pass shows: a damaged saved reply with a High finding blocks replacing,
/// giving up and closing over it, even when it belongs to another duty, until
/// it is settled. Settling it keeps its usage and High finding, and only then
/// are replacing, giving up and closing allowed.
/// It does not show: whether a damaged reply can answer; it never can.
/// Planted fault: overlooking a damaged or sibling stored reply
/// (`StoredRepliesFilteredToUsable`, `SiblingOverlooked`) is refused by the
/// model comparison.
#[test]
fn a_saved_damaged_high_finding_blocks_replace_give_up_and_close_until_settled() {
    let d1 = duty(1);
    let d2 = duty(2);
    let mut account = Account::new([d1, d2], 1, 2, 12);
    let first = account.begin(d1).unwrap();
    let damaged_call = account.begin(d2).unwrap();
    account.send(first).unwrap();
    account.send(damaged_call).unwrap();
    account
        .save_receipt(
            damaged_call,
            Receipt::damaged(rid(1), 1).with_high_finding(),
        )
        .unwrap();
    let before = account.clone();
    assert_eq!(account.replace(d1), Err(Refusal::UnsettledUsable));
    assert_eq!(account, before);
    assert_eq!(account.give_up(d1), Err(Refusal::UnsettledUsable));
    assert_eq!(account, before);
    assert_eq!(account.close_after_crash(), Err(Refusal::UnsettledUsable));
    assert_eq!(account, before);
    assert_eq!(account.high_findings(), Vec::new(), "not settled yet");
    assert!(!account.given_up(d1));
    assert!(!account.ended());

    account.settle_receipt(damaged_call, rid(1)).unwrap();
    assert_eq!(account.high_findings(), vec![(damaged_call, rid(1))]);
    assert_eq!(account.charge(damaged_call), Some(1));
    let mut replaced = account.clone();
    assert_eq!(
        replaced.replace(d1),
        Ok(call(d1, 1)),
        "a settled reply no longer blocks"
    );
    let mut given_up = account.clone();
    assert_eq!(given_up.give_up(d1), Ok(()));
    assert!(given_up.given_up(d1));
    account.close_after_crash().unwrap();
    assert!(account.ended());
    assert!(account.given_up(d1));
    assert!(account.given_up(d2));
    assert_eq!(
        account.high_findings(),
        vec![(damaged_call, rid(1))],
        "closing keeps the High finding"
    );
}

/// A pass shows: an expire that would give the duty up is refused while any
/// saved reply is unsettled, with no state change. Expiring without giving up
/// is still allowed, and after the stored reply is settled the expire gives
/// the duty up as before.
/// It does not show: that an expire which leaves a replacement allowed must
/// wait for stored replies; it need not.
/// Planted fault: letting an expire give up over a saved reply
/// (`StoredRepliesFilteredToUsable`) is refused by the model comparison.
#[test]
fn an_expire_that_would_give_up_a_duty_is_refused_over_any_saved_reply() {
    let d1 = duty(1);
    let mut not_giving_up = Account::new([d1], 2, 2, 12);
    let old = not_giving_up.begin(d1).unwrap();
    not_giving_up.send(old).unwrap();
    not_giving_up.expire(old).unwrap();
    let running = not_giving_up.replace(d1).unwrap();
    not_giving_up.send(running).unwrap();
    not_giving_up
        .save_receipt(old, Receipt::answer(rid(9), 2))
        .unwrap();
    not_giving_up.expire(running).unwrap();
    assert!(
        !not_giving_up.given_up(d1),
        "an expire that leaves a replacement does not give up"
    );
    assert!(not_giving_up.is_over(running));

    let mut account = Account::new([d1], 1, 2, 12);
    let first = account.begin(d1).unwrap();
    account.send(first).unwrap();
    account.expire(first).unwrap();
    let second = account.replace(d1).unwrap();
    account.send(second).unwrap();
    account
        .save_receipt(first, Receipt::damaged(rid(1), 1).with_high_finding())
        .unwrap();
    let before = account.clone();
    assert_eq!(
        account.expire(second),
        Err(Refusal::UnsettledUsable),
        "an expire must not give the duty up over a saved reply"
    );
    assert_eq!(account, before);
    assert!(!account.given_up(d1));
    assert!(!account.is_over(second));

    account.settle_receipt(first, rid(1)).unwrap();
    account.expire(second).unwrap();
    assert!(account.given_up(d1));
    assert!(account.is_over(second));
}

/// A pass shows: with replacements exhausted, settlements of saved damaged
/// replies on two duties still make progress. Settling either duty's reply
/// records its usage and High finding and gives that duty up, and the other
/// duty's saved reply remains settleable; settling both never deadlocks.
/// It does not show: that a saved usable answer may be abandoned by a settle;
/// that is covered by `settling_a_damaged_reply_does_not_give_up_over_a_saved_usable_answer`.
/// Planted fault: refusing a settle while any other saved reply remains
/// (`SettleBlockedOverAnySaved`) is refused by the model comparison.
#[test]
fn two_duties_with_no_replacements_settle_both_damaged_replies() {
    let d1 = duty(1);
    let d2 = duty(2);
    let mut account = Account::new([d1, d2], 0, 2, 20);
    let first = account.begin(d1).unwrap();
    let second = account.begin(d2).unwrap();
    account.send(first).unwrap();
    account.send(second).unwrap();
    account
        .save_receipt(first, Receipt::damaged(rid(1), 3).with_high_finding())
        .unwrap();
    account
        .save_receipt(second, Receipt::damaged(rid(2), 4).with_high_finding())
        .unwrap();

    account.settle_receipt(first, rid(1)).unwrap();
    assert_eq!(account.charge(first), Some(3));
    assert_eq!(account.high_findings(), vec![(first, rid(1))]);
    assert!(account.given_up(d1), "the settled spent duty is given up");
    assert!(!account.given_up(d2), "the sibling duty is still pending");

    account.settle_receipt(second, rid(2)).unwrap();
    assert_eq!(account.charge(second), Some(4));
    assert_eq!(
        account.high_findings(),
        vec![(first, rid(1)), (second, rid(2))]
    );
    assert!(account.given_up(d2), "the second spent duty is given up");
    assert_eq!(account.total(), 7);
    account.close_after_crash().unwrap();
    assert!(account.ended(), "the run can still close after settling");
}

/// A pass shows: with replacements exhausted, two non-counting receipts saved
/// on the same spent call both settle. The first settle gives the duty up and
/// the second settles as a late reply, and neither is blocked by the other.
/// It does not show: a saved usable answer that could still count; that is
/// covered by `settling_a_damaged_reply_does_not_give_up_over_a_saved_usable_answer`.
/// Planted fault: refusing a settle while any other saved reply remains
/// (`SettleBlockedOverAnySaved`) is refused by the model comparison.
#[test]
fn two_damaged_receipts_on_one_spent_call_both_settle() {
    let d1 = duty(1);
    let mut account = Account::new([d1], 0, 2, 20);
    let first = account.begin(d1).unwrap();
    account.send(first).unwrap();
    account
        .save_receipt(first, Receipt::damaged(rid(1), 1).with_high_finding())
        .unwrap();
    account
        .save_receipt(first, Receipt::damaged(rid(2), 3).with_high_finding())
        .unwrap();

    account.settle_receipt(first, rid(1)).unwrap();
    assert_eq!(account.charge(first), Some(1));
    assert_eq!(account.high_findings(), vec![(first, rid(1))]);
    assert!(account.given_up(d1), "the spent duty is given up");

    account.settle_receipt(first, rid(2)).unwrap();
    assert_eq!(account.charge(first), Some(3));
    assert_eq!(
        account.high_findings(),
        vec![(first, rid(1)), (first, rid(2))],
        "the late second receipt keeps its High finding"
    );
    assert_eq!(account.receipts(first).len(), 2);
}

/// A pass shows: the settle guard is narrow. Settling a damaged reply that
/// would give a duty up is refused only while a usable answer saved for that
/// same duty could still count; settling that usable answer first counts it,
/// and then the damaged reply settles as a late reply with its usage kept.
/// It does not show: the broader stored-reply refusal for replace, give up,
/// expire and close; those are covered by their own tests.
/// Planted fault: letting a settle abandon a saved usable answer
/// (`SavedReplyOverlooked`) is refused by the model comparison.
#[test]
fn settling_a_damaged_reply_does_not_give_up_over_a_saved_usable_answer() {
    let d1 = duty(1);
    let d2 = duty(2);
    let mut account = Account::new([d1, d2], 1, 2, 20);
    let first = account.begin(d1).unwrap();
    let sibling = account.begin(d2).unwrap();
    account.send(first).unwrap();
    account.send(sibling).unwrap();
    account.expire(first).unwrap();
    account.expire(sibling).unwrap();
    let replacement = account.replace(d1).unwrap();
    assert_eq!(replacement, call(d1, 1));
    account.send(replacement).unwrap();
    assert!(account.given_up(d2), "the expired sibling is spent");
    account
        .save_receipt(replacement, Receipt::damaged(rid(1), 1))
        .unwrap();
    account
        .save_receipt(replacement, Receipt::answer(rid(2), 2))
        .unwrap();
    assert!(account.waiting_usable(d1));
    let before = account.clone();
    assert_eq!(
        account.settle_receipt(replacement, rid(1)),
        Err(Refusal::UnsettledUsable),
        "settling the damaged reply must not give the duty up over its saved answer"
    );
    assert_eq!(account, before);

    account.settle_receipt(replacement, rid(2)).unwrap();
    assert_eq!(account.counted_answer(d1), Some((replacement, rid(2))));
    assert!(!account.given_up(d1));
    account.settle_receipt(replacement, rid(1)).unwrap();
    assert_eq!(account.receipts(replacement).len(), 2);
}

/// A pass shows: saving the same receipt again with the same call and
/// ReceiptId is accepted and kept once, both while it is saved and after it
/// has settled. A different receipt under the same call and ReceiptId is
/// refused with no change when any of kind, usage or High finding differs,
/// both while saved and after it has settled. A different ReceiptId is still
/// accepted.
/// It does not show: whether a receipt id is a content digest; it is not, so
/// equal ids must carry equal content.
/// Planted fault: silently dropping a conflicting same-id receipt
/// (`SameIdConflictDropped`) is refused by the model comparison.
#[test]
fn same_id_receipt_must_match_content_when_saved_or_settled() {
    let d1 = duty(1);
    let mut account = Account::new([d1], 0, 2, 20);
    let id = account.begin(d1).unwrap();
    account.send(id).unwrap();
    let original = Receipt::answer(rid(1), 3);
    let conflicts = [
        Receipt::answer(rid(1), 4),
        Receipt::damaged(rid(1), 3),
        Receipt::answer(rid(1), 3).with_high_finding(),
        Receipt::refused(rid(1)),
    ];
    assert_eq!(account.save_receipt(id, original), Ok(()));
    let before = account.clone();
    for other in conflicts {
        assert_eq!(
            account.save_receipt(id, other),
            Err(Refusal::Conflict),
            "a different saved receipt under the same id is refused: {other:?}"
        );
        assert_eq!(account, before);
    }
    assert_eq!(
        account.save_receipt(id, original),
        Ok(()),
        "the identical saved receipt is kept once"
    );
    assert_eq!(account, before);
    let other_id = Receipt::damaged(rid(2), 1).with_high_finding();
    assert_eq!(
        account.save_receipt(id, other_id),
        Ok(()),
        "a different ReceiptId is still accepted"
    );

    account.settle_receipt(id, rid(1)).unwrap();
    let settled = account.clone();
    assert_eq!(account.receipts(id), vec![original]);
    for other in conflicts {
        assert_eq!(
            account.save_receipt(id, other),
            Err(Refusal::Conflict),
            "a different settled receipt under the same id is refused: {other:?}"
        );
        assert_eq!(account, settled);
    }
    assert_eq!(
        account.save_receipt(id, original),
        Ok(()),
        "the identical settled receipt is kept once"
    );
    assert_eq!(account, settled);
}

/// A pass shows: a usable answer already saved for an open duty blocks
/// replacing any duty, giving up that duty and closing the run until it is
/// settled. Settling it first then lets the record close or proceed.
/// It does not show: damaged or late stored replies; those are covered by
/// `a_saved_damaged_high_finding_blocks_replace_give_up_and_close_until_settled`
/// and the all-order test.
/// Planted fault: overlooking a saved sound answer when replacing, giving up
/// or closing is refused by the model comparison.
#[test]
fn saved_sound_answers_are_settled_before_replacing_giving_up_or_closing() {
    let d1 = duty(1);
    let d2 = duty(2);
    let mut account = Account::new([d1, d2], 1, 2, 12);
    account.begin(d1).unwrap();
    account.begin(d2).unwrap();
    account.send(call(d1, 0)).unwrap();
    account.send(call(d2, 0)).unwrap();
    account
        .save_receipt(call(d1, 0), Receipt::answer(rid(1), 2))
        .unwrap();
    account
        .save_receipt(call(d2, 0), Receipt::answer(rid(2), 2))
        .unwrap();
    assert!(account.waiting_usable(d1));
    assert!(account.waiting_usable(d2));
    assert_eq!(account.replace(d1), Err(Refusal::UnsettledUsable));
    assert_eq!(account.give_up(d1), Err(Refusal::UnsettledUsable));
    assert_eq!(account.close_after_crash(), Err(Refusal::UnsettledUsable));

    account.settle_receipt(call(d1, 0), rid(1)).unwrap();
    assert_eq!(
        account.replace(d1),
        Err(Refusal::NotNeeded),
        "a duty that is answered cannot be replaced"
    );
    assert_eq!(account.replace(d2), Err(Refusal::UnsettledUsable));
    assert_eq!(account.give_up(d2), Err(Refusal::UnsettledUsable));
    assert_eq!(account.close_after_crash(), Err(Refusal::UnsettledUsable));
    account.settle_receipt(call(d2, 0), rid(2)).unwrap();
    account.close_after_crash().unwrap();
    assert!(account.ended());
    assert_eq!(account.counted_answer(d1), Some((call(d1, 0), rid(1))));
    assert_eq!(account.counted_answer(d2), Some((call(d2, 0), rid(2))));
    assert!(!account.given_up(d1));
    assert!(!account.given_up(d2));
}

/// A pass shows: a usable answer saved for one duty blocks replacing another
/// duty, even when the duty being replaced has no saved answer of its own and
/// the replacement would otherwise be allowed. Settling the sibling answer
/// first lets the replacement proceed without giving the sibling up.
/// It does not show: damaged or late stored replies; those are covered by
/// `a_saved_damaged_high_finding_blocks_replace_give_up_and_close_until_settled`.
/// Planted fault: checking only the replaced duty's own saved answer
/// (`SiblingOverlooked`) would replace the other duty and give up the sibling
/// over its saved answer, and is refused by the model comparison.
#[test]
fn a_sibling_usable_answer_blocks_replacing_another_duty() {
    let d1 = duty(1);
    let d2 = duty(2);
    let mut account = Account::new([d1, d2], 1, 2, 12);
    account.begin(d1).unwrap();
    account.begin(d2).unwrap();
    account.send(call(d1, 0)).unwrap();
    account.send(call(d2, 0)).unwrap();
    account.expire(call(d1, 0)).unwrap();
    account.expire(call(d2, 0)).unwrap();
    account
        .save_receipt(call(d2, 0), Receipt::answer(rid(1), 2))
        .unwrap();
    assert!(!account.waiting_usable(d1));
    assert!(account.waiting_usable(d2));
    assert_eq!(
        account.replace(d1),
        Err(Refusal::UnsettledUsable),
        "a sibling's usable saved answer blocks replacing another duty"
    );
    account.settle_receipt(call(d2, 0), rid(1)).unwrap();
    assert_eq!(account.counted_answer(d2), Some((call(d2, 0), rid(1))));
    let replacement = account.replace(d1).unwrap();
    assert_eq!(replacement, call(d1, 1));
    assert_eq!(account.replaced(), 1);
    assert!(!account.given_up(d2));
}

/// A pass shows: a call is sent once, only while it is current for an open
/// duty, only after admission, and only while the limit still covers it. A
/// call that is over, replaced or never sent cannot be sent. Saving requires
/// a sent call and settling requires a saved receipt.
/// It does not show: what a host does after sending; replies are supplied as
/// events here.
/// Planted fault: a second send, a send of a replaced or expired call, or a
/// send without an admitted call is refused.
#[test]
fn sending_is_once_for_the_current_admitted_call_and_refuses_forbidden_paths() {
    let d1 = duty(1);
    let d2 = duty(2);
    let mut account = Account::new([d1, d2], 1, 2, 12);
    assert_eq!(account.send(call(d1, 0)), Err(Refusal::UnknownCall));
    assert_eq!(
        account.save_receipt(call(d1, 0), Receipt::answer(rid(1), 2)),
        Err(Refusal::UnknownCall)
    );
    let first = account.begin(d1).unwrap();
    assert_eq!(account.begin(d1), Err(Refusal::NotNeeded));
    assert_eq!(account.begin(duty(9)), Err(Refusal::UnknownDuty));
    assert_eq!(
        account.save_receipt(first, Receipt::answer(rid(1), 2)),
        Err(Refusal::NotSent)
    );
    assert_eq!(
        account.settle_receipt(first, rid(1)),
        Err(Refusal::NotSaved)
    );
    account.begin(d2).unwrap();
    account.send(first).unwrap();
    assert!(account.is_sent(first));
    assert_eq!(account.send(first), Err(Refusal::AlreadySent));
    account.expire(first).unwrap();
    account.replace(d1).unwrap();
    assert_eq!(account.send(first), Err(Refusal::NotCurrent));
    assert_eq!(account.send(call(d1, 1)), Ok(()));
    assert!(account.is_sent(call(d1, 1)));
    assert_eq!(
        account.save_receipt(call(d1, 1), Receipt::answer(rid(2), 1)),
        Ok(())
    );

    let mut unsent = Account::new([d1], 1, 2, 6);
    let admitted = unsent.begin(d1).unwrap();
    unsent.expire(admitted).unwrap();
    assert_eq!(unsent.send(admitted), Err(Refusal::Over));
    assert!(!unsent.given_up(d1));
}

fn fault_noticed(
    fault: Planted,
    duties: &[DutyId],
    replacements: u32,
    reserve: Tokens,
    limit: Tokens,
    setup: &[Event],
    events: &[Event],
) -> bool {
    let mut account = Account::new(duties.iter().copied(), replacements, reserve, limit);
    let mut model = Model::new(duties.iter().copied(), replacements, reserve, limit, fault);
    for event in setup.iter().chain(events.iter()) {
        let account_result = account.apply(*event);
        let model_result = model.apply(*event);
        if account_result.is_ok() != model_result.is_ok()
            || account_result.ok() != model_result.ok()
            || snapshot_account(&account, duties) != model.snapshot(duties)
        {
            return true;
        }
    }
    false
}

/// A pass shows: each planted fault changes the model's result or the
/// observable account, so the comparison and invariant checks refuse it. This
/// includes a pre-send check that looks only at the total
/// (`SendChecksOnlyTotal`), a replacement that ignores a sibling's usable
/// saved answer (`SiblingOverlooked`, the TLA+ `sibling_overlooked` fault), a
/// conflict charge without the reservation floor
/// (`ConflictTakesMaxOnly`), and steps that count failed duties past the
/// replacements left (`StepsCountsAllFailed`).
/// It also includes stored-reply faults that guard only usable answers of the
/// current call (`StoredRepliesFilteredToUsable`), overlooking damaged, old or
/// sibling replies, blocking every settle while any saved reply remains
/// (`SettleBlockedOverAnySaved`), letting a settle abandon a saved usable
/// answer (`SavedReplyOverlooked`), and silently dropping a conflicting
/// receipt under the same call and ReceiptId (`SameIdConflictDropped`).
/// This is the proof that the checks above can fail, and not merely agree by
/// construction.
/// It does not show: every fault in the full TLA+ table; it covers the faults
/// of the promises this account implements.
#[test]
fn planted_faults_are_refused() {
    let d1 = duty(1);
    let d2 = duty(2);
    let single = vec![d1];
    let pair = vec![d1, d2];
    let begin_send = vec![Event::Begin(d1), Event::Send(call(d1, 0))];
    let replaced_ready = vec![
        Event::Begin(d1),
        Event::Send(call(d1, 0)),
        Event::Expire(call(d1, 0)),
        Event::Replace(d1),
        Event::Send(call(d1, 1)),
    ];
    let cases = vec![
        FaultCase {
            fault: Planted::SecondAnswerCounts,
            duties: single.clone(),
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: begin_send.clone(),
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 2),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(2), 4),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(2),
                },
            ],
        },
        FaultCase {
            fault: Planted::DamagedCounts,
            duties: single.clone(),
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: begin_send.clone(),
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::damaged(rid(1), 2),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
        },
        FaultCase {
            fault: Planted::GivenUpCounts,
            duties: single.clone(),
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: begin_send.clone(),
            events: vec![
                Event::GiveUp(d1),
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 2),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
        },
        FaultCase {
            fault: Planted::LateAnswerCounts,
            duties: single.clone(),
            replacements: 1,
            reserve: 2,
            limit: 20,
            setup: replaced_ready.clone(),
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 2),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
        },
        FaultCase {
            fault: Planted::LateHighDropped,
            duties: single.clone(),
            replacements: 1,
            reserve: 2,
            limit: 20,
            setup: replaced_ready,
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 3).with_high_finding(),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
        },
        FaultCase {
            fault: Planted::LimitNotCheckedAgain,
            duties: pair,
            replacements: 0,
            reserve: 2,
            limit: 5,
            setup: vec![
                Event::Begin(d1),
                Event::Begin(d2),
                Event::Send(call(d1, 0)),
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 4),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
            events: vec![Event::Send(call(d2, 0))],
        },
        FaultCase {
            fault: Planted::ReplacementNotCountedFromRecord,
            duties: single.clone(),
            replacements: 1,
            reserve: 2,
            limit: 20,
            setup: vec![
                Event::Begin(d1),
                Event::Send(call(d1, 0)),
                Event::Expire(call(d1, 0)),
                Event::Replace(d1),
            ],
            events: vec![Event::Replace(d1)],
        },
        FaultCase {
            fault: Planted::SavedReplyOverlooked,
            duties: single.clone(),
            replacements: 1,
            reserve: 2,
            limit: 20,
            setup: begin_send.clone(),
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 2),
                },
                Event::Replace(d1),
            ],
        },
        FaultCase {
            fault: Planted::ReplacedIsFree,
            duties: single.clone(),
            replacements: 1,
            reserve: 2,
            limit: 20,
            setup: vec![
                Event::Begin(d1),
                Event::Send(call(d1, 0)),
                Event::Expire(call(d1, 0)),
                Event::Replace(d1),
            ],
            events: vec![],
        },
        FaultCase {
            fault: Planted::ConflictTakesLower,
            duties: single.clone(),
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: begin_send.clone(),
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 5),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(2), 1),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(2),
                },
            ],
        },
        FaultCase {
            fault: Planted::RefusalStaysCharged,
            duties: single.clone(),
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: begin_send,
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::refused(rid(1)),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
        },
        FaultCase {
            fault: Planted::SendChecksOnlyTotal,
            duties: vec![d1, d2],
            replacements: 1,
            reserve: 2,
            limit: 4,
            setup: vec![
                Event::Begin(d1),
                Event::Begin(d2),
                Event::Send(call(d1, 0)),
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::damaged(rid(1), 1),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
            events: vec![Event::Send(call(d2, 0))],
        },
        FaultCase {
            fault: Planted::SiblingOverlooked,
            duties: vec![d1, d2],
            replacements: 1,
            reserve: 2,
            limit: 12,
            setup: vec![
                Event::Begin(d1),
                Event::Begin(d2),
                Event::Send(call(d1, 0)),
                Event::Send(call(d2, 0)),
                Event::Expire(call(d1, 0)),
                Event::Expire(call(d2, 0)),
                Event::Save {
                    call: call(d2, 0),
                    receipt: Receipt::answer(rid(1), 2),
                },
            ],
            events: vec![Event::Replace(d1)],
        },
        FaultCase {
            fault: Planted::ConflictTakesMaxOnly,
            duties: vec![d1],
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: vec![Event::Begin(d1), Event::Send(call(d1, 0))],
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 1),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(2), 0),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(2),
                },
            ],
        },
        FaultCase {
            fault: Planted::StepsCountsAllFailed,
            duties: vec![d1, d2],
            replacements: 2,
            reserve: 2,
            limit: 8,
            setup: vec![
                Event::Begin(d1),
                Event::Begin(d2),
                Event::Send(call(d1, 0)),
                Event::Send(call(d2, 0)),
                Event::Expire(call(d1, 0)),
                Event::Replace(d1),
                Event::Send(call(d1, 1)),
                Event::Expire(call(d1, 1)),
                Event::Expire(call(d2, 0)),
            ],
            events: vec![Event::Replace(d1)],
        },
        FaultCase {
            fault: Planted::StoredRepliesFilteredToUsable,
            duties: single.clone(),
            replacements: 1,
            reserve: 2,
            limit: 12,
            setup: vec![
                Event::Begin(d1),
                Event::Send(call(d1, 0)),
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::damaged(rid(1), 1).with_high_finding(),
                },
                Event::Expire(call(d1, 0)),
            ],
            events: vec![Event::Close],
        },
        FaultCase {
            fault: Planted::StoredRepliesFilteredToUsable,
            duties: single.clone(),
            replacements: 1,
            reserve: 2,
            limit: 12,
            setup: vec![
                Event::Begin(d1),
                Event::Send(call(d1, 0)),
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::damaged(rid(1), 1).with_high_finding(),
                },
            ],
            events: vec![Event::GiveUp(d1)],
        },
        FaultCase {
            fault: Planted::StoredRepliesFilteredToUsable,
            duties: single.clone(),
            replacements: 2,
            reserve: 2,
            limit: 6,
            setup: vec![
                Event::Begin(d1),
                Event::Send(call(d1, 0)),
                Event::Expire(call(d1, 0)),
                Event::Replace(d1),
                Event::Send(call(d1, 1)),
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 5),
                },
                Event::Expire(call(d1, 1)),
            ],
            events: vec![Event::Replace(d1)],
        },
        FaultCase {
            fault: Planted::StoredRepliesFilteredToUsable,
            duties: single.clone(),
            replacements: 1,
            reserve: 2,
            limit: 12,
            setup: vec![
                Event::Begin(d1),
                Event::Send(call(d1, 0)),
                Event::Expire(call(d1, 0)),
                Event::Replace(d1),
                Event::Send(call(d1, 1)),
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::damaged(rid(1), 1),
                },
            ],
            events: vec![Event::Expire(call(d1, 1))],
        },
        FaultCase {
            fault: Planted::SameIdConflictDropped,
            duties: single.clone(),
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: vec![
                Event::Begin(d1),
                Event::Send(call(d1, 0)),
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 2),
                },
            ],
            events: vec![Event::Save {
                call: call(d1, 0),
                receipt: Receipt::answer(rid(1), 5).with_high_finding(),
            }],
        },
        FaultCase {
            fault: Planted::SameIdConflictDropped,
            duties: single.clone(),
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: vec![
                Event::Begin(d1),
                Event::Send(call(d1, 0)),
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::answer(rid(1), 2),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
            events: vec![Event::Save {
                call: call(d1, 0),
                receipt: Receipt::answer(rid(1), 5).with_high_finding(),
            }],
        },
        FaultCase {
            fault: Planted::SettleBlockedOverAnySaved,
            duties: vec![d1, d2],
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: vec![
                Event::Begin(d1),
                Event::Begin(d2),
                Event::Send(call(d1, 0)),
                Event::Send(call(d2, 0)),
            ],
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::damaged(rid(1), 3).with_high_finding(),
                },
                Event::Save {
                    call: call(d2, 0),
                    receipt: Receipt::damaged(rid(2), 4).with_high_finding(),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
        },
        FaultCase {
            fault: Planted::SettleBlockedOverAnySaved,
            duties: single.clone(),
            replacements: 0,
            reserve: 2,
            limit: 20,
            setup: vec![Event::Begin(d1), Event::Send(call(d1, 0))],
            events: vec![
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::damaged(rid(1), 1).with_high_finding(),
                },
                Event::Save {
                    call: call(d1, 0),
                    receipt: Receipt::damaged(rid(2), 3).with_high_finding(),
                },
                Event::Settle {
                    call: call(d1, 0),
                    receipt: rid(1),
                },
            ],
        },
        FaultCase {
            fault: Planted::SavedReplyOverlooked,
            duties: vec![d1, d2],
            replacements: 1,
            reserve: 2,
            limit: 20,
            setup: vec![
                Event::Begin(d1),
                Event::Begin(d2),
                Event::Send(call(d1, 0)),
                Event::Send(call(d2, 0)),
                Event::Expire(call(d1, 0)),
                Event::Expire(call(d2, 0)),
                Event::Replace(d1),
                Event::Send(call(d1, 1)),
                Event::Save {
                    call: call(d1, 1),
                    receipt: Receipt::damaged(rid(1), 1).with_high_finding(),
                },
                Event::Save {
                    call: call(d1, 1),
                    receipt: Receipt::answer(rid(2), 2),
                },
            ],
            events: vec![Event::Settle {
                call: call(d1, 1),
                receipt: rid(1),
            }],
        },
    ];
    for case in cases {
        assert!(
            fault_noticed(
                case.fault,
                &case.duties,
                case.replacements,
                case.reserve,
                case.limit,
                &case.setup,
                &case.events
            ),
            "planted fault {:?} was not refused",
            case.fault
        );
    }
}

struct FaultCase {
    fault: Planted,
    duties: Vec<DutyId>,
    replacements: u32,
    reserve: Tokens,
    limit: Tokens,
    setup: Vec<Event>,
    events: Vec<Event>,
}
