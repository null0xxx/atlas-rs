# What a TLA+ model may assume about write-temp / fsync / rename / fsync-dir

Labels: **[D]** documented by the owning source, **[I]** inferred, **[N]** not found. Read 2026-12-30.
Sources marked † were read through a page-reading tool, not as raw bytes; re-check wording before publishing it.

## Short answers
1. **Old or new is the customary result, not a portable guarantee.** With the temp file fsynced first, old-or-new is what journaling/CoW
   filesystems do in practice [D as an observation, by a paper]. rename()'s atomicity is about other running processes [D]. POSIX.1-2024
   says a crash may leave a multi-part operation half done, so both names may exist [D]. "Neither" or "empty" under the final name: no
   source promises they are impossible [N]; empty is the known failure when the file was NOT fsynced before the rename [D].
2. **Yes, still visible (ext4, XFS), and yes, a later fsync can falsely return 0** [D]. Btrfs reverts to the old data instead [D].
   "Reopen, read, fsync again" is **unsound**. Write the state again to a NEW file and repeat the full sequence.
3. **Not necessarily durable.** Visible is not durable. Before acting, the reader must make it durable itself. A dir fsync is enough only if no
   earlier flush failed; the reader cannot know that, so the safe rule is to rewrite the state through the full sequence [I].
4. **No** by the man page [D]. ext4/btrfs/xfs often do persist it, but that is implementation behaviour.
5. **No general guarantee** [N]. It may happen on ext4/XFS as a side effect. Keep temp and target in ONE directory and fsync that one.

## Recommended model assumptions [I, from the evidence below]
- Keep separate variables: `visible` (page cache), `durable` (disk), and the set of values the disk MAY hold.
- `rename`: visible' = new; may-hold = {old, new}. Power loss picks either one, then visible = durable. Process kill changes neither.
- Several unflushed renames: may-hold contains old and every value renamed since the last successful dir fsync.
- Dir fsync OK with no earlier failure on that directory: durable = visible. This is the only step that enables the paid request.
- Any fsync error: visible stays unchanged, OR reverts (btrfs); durable stays undetermined. A later fsync of the same object may return OK without
  changing anything. Only a new temp file + fsync + rename + dir fsync, all OK, leaves this state.
- A failure is not visible to a new process: "killed before dir fsync" and "dir fsync failed, then killed" look the same on restart.
- Assumptions to state in the spec: local ext4/xfs/btrfs, default mount options (ext4: journal, barriers on), honest disk flushes, one directory.
  To check the design without the rename custom, add a run in which power loss may also give "missing"; recovery must then refuse to pay.

## Evidence
### Q1 rename and power loss
- [D] rename(2): "it will be atomically replaced, so that there is no point at which another process attempting to access newpath will
  find it missing." It says nothing of a crash. https://raw.githubusercontent.com/mkerrisk/man-pages/master/man2/rename.2
- [D] POSIX.1-2024 XBD 4.11†: "If the system crashes before the cache is fully transferred, later operations' effects may be present in storage"
  (with earlier ones missing); rename("a","b") "may result in b being created without a being removed". The atomic transfer unit is a
  directory entry. The text does not discuss b already existing. https://pubs.opengroup.org/onlinepubs/9799919799/basedefs/V1_chap04.html
- [D, observation] Pillai OSDI'14 §2.2.1†: "Directory operations such as rename() and link() are seemingly atomic on all file systems that use
  techniques like journaling or copy-on-write". §2.2.2†: "Linux ext2 and btrfs freely reorder directory operations".
  https://files.usenix.org/s3fs-public/cdn/osdi14-paper-pillai.pdf
- [D] ext4, auto_da_alloc: new file's blocks "are forced to disk before the rename() operation is committed", which "avoids the 'zero-length'
  problem". Default data=ordered only; can be disabled; it protects un-fsynced files and does not make the rename durable.
  https://raw.githubusercontent.com/torvalds/linux/master/Documentation/admin-guide/ext4.rst
- [D] xfs: a committed transaction is not yet durable: "when a system crashes, not all the completed transactions will be replayed during
  recovery." But "if a specific change is seen after recovery, all metadata modifications that were committed prior to that change will also be seen."
  https://raw.githubusercontent.com/torvalds/linux/master/Documentation/filesystems/xfs/xfs-delayed-logging-design.rst
- [N] btrfs: no official text found promising old-or-new after a crash (old wiki FAQ could not be read).
- [D] PostgreSQL relies on it: a crash leaves "either the pre-existing or the moved file"; it fsyncs old file, target, then file and directory.
  https://raw.githubusercontent.com/postgres/postgres/master/src/backend/storage/file/fd.c (durable_rename)
- [D] tempfile `persist`: "neither the file contents nor the containing directory are synchronized".
  https://raw.githubusercontent.com/Stebalien/tempfile/master/src/file/mod.rs . Rust `fs::rename` docs do not mention durability [N].

### Q2 after an fsync error
- [D] POSIX fsync†: "If the fsync() function fails, outstanding I/O operations are not guaranteed to have been completed."
  https://pubs.opengroup.org/onlinepubs/9799919799/functions/fsync.html
- [D] Rebello ATC'20†: "all three file systems mark pages clean after fsync fails" (ext4, XFS, Btrfs); "the second fsync succeeding without
  actually writing data to disk"; "Btrfs reverts the in-memory state to be consistent with what is on disk" (§3.3.4). On ext4/XFS the cache
  keeps the new data. https://files.usenix.org/s3fs-public/cdn/atc20-rebello.pdf
- [D] Same descriptor, kernel vfs.rst: after a reported error, later requests "should return 0, unless further writeback errors have occurred".
  https://raw.githubusercontent.com/torvalds/linux/master/Documentation/filesystems/vfs.rst
- [D] New descriptor, lib/errseq.c: "If the error has been "seen", new callers will not see an old error."
  https://raw.githubusercontent.com/torvalds/linux/master/lib/errseq.c
- [D] PostgreSQL fd.c: "A later attempt to fsync again might falsely report success." Default reaction is PANIC, then WAL replay (URL above).
- [D] Delayed report, ATC'20†: with ext4 data=journal "the first fsync succeeds and the next fsync fails". Exclude that mode in the assumptions.
- **Directories:** the paper's workloads target regular files; I found no test of a failed directory fsync [N]. Journal failures†: "ext4 and Btrfs
  remount in read-only mode, XFS shuts down", so a false later success is less likely there [I], but no source rules it out [N]. Treat it like a file.

### Q3 reader after a kill
- [D] Rebello #8†: "Applications should read the on-disk content of files when performing recovery." A normal read may return cache-only data.
- [D] SQLite flushes what it read before using it: "Syncing a hot-journal to disk before attempting to roll it back ensures that if a power-failure
  occurs during the rollback, the process that attempts rollback following system recovery sees the same journal content as this process."
  https://raw.githubusercontent.com/sqlite/sqlite/master/src/pager.c . This precedent covers a kill, not an earlier failed fsync [I].
- [I] In this protocol a visible final name implies the file fsync returned OK, so only the rename is in doubt; a dir fsync would settle it if no
  dir fsync had failed. That history is lost with the process (see errseq above), hence: rewrite, all steps OK, then pay.

### Q4 new file's directory entry
- [D] fsync(2): "does not necessarily ensure that the entry in the directory containing the file has also reached disk. For that an explicit
  fsync() on a file descriptor for the directory is also needed." https://raw.githubusercontent.com/mkerrisk/man-pages/master/man2/fsync.2
  (first sentence confirmed in man-pages 6.20†: https://man7.org/linux/man-pages/man2/fsync.2.html)
- [D] Pillai §4.4.3†: "An fsync() on a file does not guarantee that the file's directory entry is also persisted."
- [D] ext4 without a journal syncs the parent of a "just-created file" (source comment, ext4_sync_parent). Stronger, but not a promise to users.
  https://raw.githubusercontent.com/torvalds/linux/master/fs/ext4/fsync.c
- A 2019 kernel patch documenting such guarantees is listed as "New, archived"†, not accepted: https://patchwork.kernel.org/patch/10849903

### Q5 another directory
- [D] POSIX fsync†: a program can fsync "the directory to ensure that the directory's entries and file attributes are synchronized"; only that one.
- [D, code] ext4 with a journal: fsync of a directory calls `ext4_force_commit(inode->i_sb)`, a whole-filesystem commit (fsync.c above), so other
  directories' renames go too [I]. xfs forces the log only up to that inode's last change, and does nothing if it has none:
  https://raw.githubusercontent.com/torvalds/linux/master/fs/xfs/xfs_inode.c (xfs_log_force_inode).
- [D, code] btrfs logs per inode. After a move A to B, "logging just A would result in losing the file", so it forces a full commit instead:
  https://raw.githubusercontent.com/torvalds/linux/master/fs/btrfs/tree-log.c . An unrelated directory gets no promise [N].
- [I] For a cross-directory rename, fsync BOTH directories, destination first.
