---
status: accepted
---
# Run critics in review waves

Critics run one after another and produced 67% of the output tokens in the [independent job](../independent-live.json). We open every review lease first, send the critics through the existing batch path with at most three workers, and record their reports in a fixed order. This keeps the durable reservation and pool rules as they are and shortens review. The owner chose option B on 2026-12-30. The time saving is still a projection.

## Before the change

- The reducer already accepts several running leases, and a failure stays blocking when a sibling passes later. `concurrent_failure_is_sticky` in `tests/laws.rs` covers this. The one-at-a-time limit was only the loop in `src/agents/mod.rs`.
- `Router::send` already splits work into physical batches, reserves each one durably before launch and saves every reply on arrival. It accepted a single role per call.
- Each lease identity depends on the history before it. The second critic's request therefore depended on the first critic's report.
- After a High finding the remaining critics still run. Concurrency does not change how many calls such a run makes.

## Considered options

The savings are projections from recorded output tokens at the serial seconds per token of each job. They assume that time follows output tokens. The same assumption gave 11 to 15 seconds for parallel coders, where 13.9 were measured. Percentages refer to the mean run with parallel coders.

| Option | Three-file job | Two-file job | Main cost |
| --- | ---: | ---: | --- |
| A. Keep critics serial | 0 | 0 | None |
| B. Waves of at most three | 26 s, 37% | 14 s, 31% | Small driver change |
| C. Refill a slot when a critic ends | 34 s, 48% | 18 s, 40% | New reservation state |
| D. Four workers at once | 38 s, 54% | 20 s, 45% | Changes the pool law |

- **B, chosen.** Four critics run as three and then one. A single-region job has three critics and needs one wave.
- **C.** The pool must be sampled empty under the admission lock, and one grant covers one physical batch. Refilling needs either admission into an occupied pool, or a reservation for a call that has not been launched. After a crash that reservation would look uncertain although nothing was sent. C can follow B later without changing the lease order.
- **D.** The law and the owner's resource policy allow three local CLIs. Four would lower each worker ceiling from about 2,300 to 1,700 MiB, and it would affect coders too. Claude workers peaked near 120 MiB in these runs. The other hosts were not measured.
- **Rejected: one call for several critics.** It removes the independence of the reviews.

## Rules for option B

1. Open all required review leases in role order before preparing any prompt. Request identities then do not depend on the batch width or on which critic answers first, so a resumed run may use another width.
2. Accept replies and record reports in role order, whatever the arrival order. Equal replies and equal memory samples give an equal history head. The history records the samples.
3. No critic sees another critic's reply. Every critic stays mandatory.
4. Count each open lease in the next memory check. The contract defines available memory as what is left after existing reservations.
5. A host without parallel support, or a pool that admits one worker, still runs critics one by one with the same history.

## Consequences

| Event | Serial critics | Option B |
| --- | --- | --- |
| One critic reports High | The others still run, then Blocked | Same result and same calls |
| One reply is malformed | Later critics are not called | Up to three more paid replies, no verdict. This also holds when the pool admits one worker |
| One worker fails or times out | One uncertain call | Siblings are saved, only that call is uncertain |
| Coordinator is killed | One uncertain reservation | Up to three |
| Allowance ends during review | Pause before the next critic | Pause before the next wave |

A checkpoint is bound to the executable, so a run started by an older kernel must be finished by that kernel. This is already true of every release. Token use and cache reads should not change, because critics share only the prefix that the scout has already cached.

## Seams and proof before release

- `Transport::coders` becomes one method for a batch of `(role, request, prompt)`. Coders and critics both use it. The reducer, `Weave`, `Durable` and `Bridge` keep their interfaces.
- **Agent runtime with the mock transport:** replies in every arrival order give one head. A High finding from any position blocks. A missing or malformed review never reaches Ready.
- **Durable store:** kill and resume inside a review wave, with a different width afterwards, repeats no confirmed call.
- **`check_schedule.py` with the stand-in:** peak critic concurrency is three, a serial pool gives the same findings and tree, and an interrupted wave recovers through receipts.
- **Recorded replays:** three check scripts expected single critic packets and were updated. The recorded prompts did not change.
- **Live, after separate approval:** three pairs of the independent job, old kernel against new, both with parallel coders. That is 54 calls.
