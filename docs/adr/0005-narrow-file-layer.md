---
status: accepted
---
# The store writes through a narrow file layer

A test that kills a process never loses data that was written but not flushed, because the operating system keeps it. In a copy all three flushes of the store were removed, and every Rust test still passed (measured, 2026-12-30). The store therefore does its four kinds of writing through a trait, `Disk`. The approved [specification](../superpowers/specs/2026-12-30-milestone-1-one-real-change.md#54-three-additions-the-owner-accepted) asks for such a layer and leaves its shape open.

| Operation of `Disk` | A power cut before the matching flush can |
| --- | --- |
| `make_dir` | remove the folder |
| `write` | leave the new file missing, empty, cut short or full of zeros |
| `replace` | bring back the previous file |
| `flush` | nothing. After it returned, the file, or the names in the folder, stay |

The order of these operations stays in the store, above the trait. A removed flush is therefore visible to the test.

## Considered options

- **Four operations with real files below, chosen.** The test version passes every operation on to a real folder and also remembers what was flushed. After every operation it builds each folder that a power cut could leave, and the ordinary `Store::open` reads it, with its checks of owner, mode and links. Reading and locking need no trait.
- **A deep interface, `save` and `load`.** Smaller for the caller. But the flushes would lie below it, where the test version replaces them, so removing one would again go unnoticed.
- **A complete file system in memory.** Reading, modes, owners and locks would be imitated too. More code, and the test would then check the imitation of the safety checks and not the checks.
- **No layer: record system calls, or a real block device that drops writes.** Nothing changes in the program, and the kernel's own behavior is included. It needs `ptrace` or root, so it cannot be part of `cargo test`. Useful as a second look: `strace` shows whether the real program flushes in the expected order.
- **Build nothing.** Nothing would notice when a later change loses a flush, or that one was missing already, and several tickets are about to change it.

## Rules

1. Whoever makes a folder that a record depends on also flushes its name. `create_session` and `Store::create` do this for the session and for the store.
2. `open` checks the record and saves the same bytes again in a new file before it reports anything. Otherwise a process could report an answer that the process before it had written but not flushed, and a power cut would take that answer back. A flush alone is not enough. After a failed flush Linux may report the next one of the same data as done although nothing was saved. This is known for files and an inference for folders, for which we found no test.
3. Every flush happens before anything is said or sent that relies on it.

## Shown on 2026-12-30

One run with three sent calls, a lost reply, a refusal and a result was cut after each of its steps, and again after each single error and after two in a row, each followed by the next command. In every case each sent call was in the record, no reported state or answer was taken back, and no call was sent twice. Before the start had reported success nothing was sent, and the store could then also refuse to open.

- The store broke rule 2, and the test found it: the directory flush failed, the next command reported the saved state, and a power cut took it back. A single flush at opening was the first repair. A reviewer refuted it with a flush that reports success and saves nothing after a failed one. The test disk now behaves like that.
- Removing any one call of `flush`, or the saving at opening, or the system call itself for files or for folders, makes at least one test fail. So does reading without the checksum.
- Two kinds of flush are not needed where they happen. After a command that ended well, the folder flush at opening confirms what was already there. The other is the one after the frozen context, because the reservation follows before anything is said or sent. The test names both.

## The patch of a review

Added for issue #77. `review` wrote `candidate.patch` past this layer and never flushed the folder, so a power cut could remove a patch it had already reported, and with it the way to undo an applied change. It now uses the same `save` as the record.

## Limits

- **Assumption:** a flush that is reported as done is done, except directly after a failed flush of the same data. Disks and file systems that break this are not covered.
- Opening needs room for one more copy of the record and a writable disk. On a full disk even `status` ends with the error of the disk and shows nothing. The record stays as it was, and the command works again once there is room. Showing an unconfirmed state was the alternative. We preferred one rule without an exception.
- A command that is killed while it saves can leave a temporary file of at most 2 MiB beside the record. Nothing removes it yet. Since opening saves too, this now includes `status`. A killed `review` can leave one beside the patch, as large as the patch.
- No Rust test runs the whole `review`, because that needs the sandbox. The type `Saved` narrows the gap: only a completed `save` returns one, and `review` cannot form its apply and undo commands without it. `cargo test` does not notice a `review` that gives up this type, or one that removes or overwrites the earlier patch itself. `tools/check_review.py` does. It lets both flushes of the patch fail in the real command, but only where `strace` is installed. Otherwise its report says `NOT RUN`.
- The test version is more pessimistic than usual Linux file systems: unflushed changes may survive in any combination. It does not cover damage to data that was already flushed. The checksum finds that, and the store refuses to open.
- No test notices if `ask` makes its session without `create_session`. This was only looked at with `strace`.
- Folders above the one that holds the session or the store belong to the person. Atlas does not flush them.
