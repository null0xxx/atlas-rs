---
status: accepted
---
# One command accepts every result

For a run of the conductor the person accepts with `atlas accept <run>`, for a branch, a patch and a protected project alike. It checks the verdict, the project, uncommitted work and protection directly before the change, and then lets Git or LENREK carry it out. Rules 13 to 15 of the [architecture](../superpowers/specs/2026-12-30-atlas-rs-architecture-v2.md) hold the details. The owner chose this on 2026-12-30. It replaces [ADR 0003](0003-hand-over-a-verified-candidate.md) for the conductor. The old driver keeps `review` and `check` until it is removed.

## Considered options

- **One command that checks first, chosen.** It notices that the project changed or became protected after the result was handed over. One way for all cases also removed most special rules.
- **Print the Git command, as in ADR 0003.** Less code. A copied command cannot notice either change, so protection would hold only up to the hand-over.

## Consequences

- Atlas starts a change in the project for the first time, always by an act of the person. Git or LENREK writes it.
- Between the check and the end another program can still change something in a short moment. Milestone 0 measures whether this can be excluded. Until then Atlas says so.
- A Blocked result cannot be accepted this way. The branch or patch stays for the person.
