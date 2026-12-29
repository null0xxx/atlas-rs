# Atlas vocabulary

Atlas organizes code changes, independent review and verification.

## Language

**Snapshot** is an immutable copy of a particular project state.

**File facts** are definitions and call sites extracted from a single file without consulting other files.

**Caller candidate** is a function with a call site that might refer to the target. The relationship still needs verification.

**Role context** is the information selected for one role. A semantic packet always identifies the target and describes coverage limits.

**Evidence** is a verification result bound to an operation and a project state. A candidate edge alone cannot determine a verdict.
