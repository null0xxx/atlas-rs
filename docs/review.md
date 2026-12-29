# How to Test the Laws Themselves

## The Value of a Decision

Every new rule should answer three questions. Which specific wrong decision will become impossible? What does it cost to enforce? Which legitimate work might it obstruct? If the resulting answer cannot be verified, it is still a hypothesis.

**The core distinction.** A program law defines a permissible transition. An experiment defines an observation of the environment. A critic proposes a possible counterexample. None of these three can prove on its own that a program is universally correct.

## Two Independent Critical Passes

Claude Code received only the abstract rules, with an empty tool list. In the first pass, I asked for the shortest counterexample stories. In the second, I gave the same model the revised conditions in a new session and asked it to refute them. This was not independent expert review by two different models. The decisions and limitations that resulted are listed below. The author of this project is responsible for the tests and code.

| Assumption | Counterexample | Correction and open question |
|---|---|---|
| Code identity is enough | The environment changed after approval | The candidate, the observed environment and the reviewed head are part of the approval. Who observes external changes, and when? For now this is the adapter's obligation. |
| Repeating a failure twice is safe | A flaky test turned green on the third attempt | Fail is final on the same tree. Only Infrastructure permits a repeat. What prevents misclassification? A trusted process result and a verifiable reason are required. |
| A hash change is progress | Whitespace changes, the defect remains | The exact same tree is blocked, and a different one consumes an attempt. Semantic progress must be shown by an additional test. |
| Parallel responses do not conflict with each other | A is rejected, B's success arrives late | Each response requires its own permit, and the previous head changes. In both orderings the change remains Blocked. |
| Restoring the record restores the action | The command finished, and the process died before the response was written | Unknown stops the case. A trusted executor must first establish the external result. Repeating an indeterminate action is not allowed. |
| Protected tests equal a correct function | The code satisfies only the visible example | Retained tests provide one signal. An independent property test, undisclosed cases or a user scenario are needed. |
| Two critics mean two independent pieces of evidence | Both have the same false premise | Separated context reduces influence. Unanimity does not count as evidence. |
| Longer context increases quality | An unrelated old record overrode the current requirement | Search results do not exist in the core's input. Search will be added only with a separately measured benefit. |

I partly disagreed with the second critique. I did not automatically stop the whole run on the third infrastructure fault. The remaining independent evidence may still be useful. A new attempt receives RetryLimit, and approval is impossible with a missing result. The price of this behavior is that the external controller must not endlessly resubmit such a rejection as new work.

## How to Ask the Right Question

Every question should come with an observable difference. If we would take the same action for both possible answers, the user does not need to be asked yet.

1. **Outcome** — Which external behavior must change, and which must stay?
2. **Difference** — Which two reasonable interpretations would give different results on a specific input?
3. **Source of knowledge** — Does the answer come from the code, from an experiment or only from the product owner's choice?
4. **Refutation** — What is the smallest example that would prove my plan wrong?
5. **Limit** — In the absence of which data, permission or resource can I no longer conclude success?

Here is an example from a payment system. “How can we improve retry?” is too broad. First check the contract and the old tests. If the answer is not apparent, ask the owner, “For a repeated request with the same key but a different amount, should we return a conflict or the old response?” The two choices lead to different server behavior and different tests. The core does not arbitrarily decide on either one.

## Information Boundaries

| Function | What it needs | What to withhold before the first assessment | Essential question |
|---|---|---|---|
| planner | Requirement, constraints, dependencies | The desired number of agents, the popularity of the previous plan | Which shared invariant will break if the work is split? |
| context-scout | Scope, version, search question | The proposed answer, secrets | Which source contradicts what was found? |
| elite-coder | Contract, necessary files, reproducible failure | Hidden tests, approval rights | What is the smallest verifiable change? |
| correctness | First the requirement, then the diff and behavioral evidence | The author's justification, other assessments | Which condition remains unproven? |
| quality | Local standards, diff and relevant boundaries | The author's identity, other conclusions | Which future change will become excessively difficult? |
| security | Permissions, data paths, environment | A previous conclusion that everything is safe | Where does information cross into another trust domain? |
| integration | Shared tree, dependencies, comparative tests | The individual critics' votes | What changes only after merging? |
| Human | The full diff, risk, failures, uncertainty, cost | Nothing material | Exactly which change am I approving? |

At this stage, role isolation is a requirement for a future adapter. The core checks only source correspondence. This table does not require an additional model call for each item.

## What We Did Not Move into the Core

- WOW's search index, persistent session memory and local model. A paired experiment on Georgian and English tasks is needed. It should measure retrieval of the necessary source, false hints, tokens per completed task and peak RSS.
- LENREK's file system and isolation. Copying the trusted boundary part of it would have created an additional implementation that needs to be proven. Only the principle of evaluating a protected change has been brought in.
- A universal progress score produced by a model. When code quality, security and cost are summed, one strong metric may mask a serious flaw.
- A mandatory additional critic call for every change. Its value must be demonstrated by additional real defects discovered.
