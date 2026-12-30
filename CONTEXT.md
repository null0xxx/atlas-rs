# Atlas vocabulary

Atlas organizes code changes, independent review and verification.

## Language

For a run of the conductor, the [words of the architecture](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2.md#3-words) go first. There **Candidate**, **Check**, **Call approval** and **Reservation** mean something else than below, and `atlas accept` replaces **Review** as a command and the check after it. These five entries below describe the old driver until it is removed. All others hold for both.

**Snapshot** is an immutable copy of a particular project state.

**File facts** are definitions and call sites extracted from a single file without consulting other files.

**Caller candidate** is a function with a call site that might refer to the target. The relationship still needs verification.

**Role context** is the information selected for one role. A semantic packet always identifies the target and describes coverage limits.

**Evidence** is a verification result bound to an operation and a project state. A candidate edge alone cannot determine a verdict.

**Review lease** is the kernel's permission for one critic to report once on one candidate.

**Reservation** is the recorded maximum cost of a call, saved before the call is sent. It stays in force until a reply or a proof of non-execution arrives.

**Unusable reply** is a reply that reports its usage but cannot answer the call, because its text is empty, too long or cut off.

**Bill** is what remains of an unusable reply: its usage, its identities and the reason, without the text. It settles the charge of the call and never counts as an answer.

**Physical batch** is the group of calls that is admitted, reserved and launched together.

**Review wave** is a physical batch of critics. Its members never see each other's replies.

**Candidate** is the exact project state that was verified, including the generated regressions.

**Call approval** allows a run to send a set number of requests to a provider. It never allows a change to the project.

**Review**, as a command, proves a finished candidate again and hands it over as a patch. The person applies the patch. It is separate from the review by critics.

**Check** proves that the project holds exactly the verified code after the person applied it. The generated regressions stay outside the project.

**Foundation** is a proved theorem or confirmed law whose assumptions are met here. It limits designs and never chooses one.

**Forced**, **policy** and **assumption** are the three labels of a rule. A forced rule follows from a foundation, a policy is our choice, and an assumption is something we trust without proof.
