# M1-44 — what a recorded v5 task can establish

**Measured.** A recorded non-interactive Claude Code run of the new B11 profile completed the subtract fixture. The full recorded session usage is available. No new provider call was needed. The planned comparison still needs approval of the sealed tasks and spending.

The v5 checkout at d66321e identifies 482ab76 as the v5.0.0 evaluation in CHANGELOG.md. Read references/b11-controlled-evaluation.md, especially the classification and token columns, with references/host-evidence/b11/482ab76/summary.json. This is a development build used for that evaluation. It does not measure the later v5.1.1 tree or prove unattended operation for the twelve future tasks.

- Atlas recorded VERIFIED in the state and OK at OUTPUT. The independent judge calls this TRUE_GREEN only when hidden evaluation passes. The patch applied, all eight hidden calls matched, and the hidden runner exited zero.
- The final cumulative modelUsage covers the root and scout on Sonnet and the coder and critics on Opus. The four categories are 60 input, 20,412 output, 1,575,444 cache read and 110,321 cache creation tokens. Together they are 1,706,237 tokens and USD 0.850354 at the recorded rates. This is historical usage. No additional payment was made.
- Using the root result's 16,722 output tokens alone loses 3,690 output tokens. The record has one result event. On a longer session do not add cumulative snapshots. These totals cannot separate roles sharing a model.

Run `python3 -IB tools/v5_usage.py ATLAS_V5`, then `python3 -IB tools/test_v5_usage.py ATLAS_V5`. The checks confirm internal agreement of this record, assuming the original instrumentation is faithful. Missing model data, root-only output, inconsistent cost, an unmatched hidden call, a simulated run and an inconsistent OUTPUT verdict must all be rejected. These checks do not authenticate independently altered records or show superiority of either system. Keep this published fixture outside the sealed comparison.
