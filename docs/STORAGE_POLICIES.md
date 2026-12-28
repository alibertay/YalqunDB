# Checkpoint policies in 0.1.3

Use a trusted dedicated local store. max_bytes bounds one state (32 bytes through 4 GiB, default 64 MiB). disk_bytes checks publication and includes temporary files. It does not reserve disk space or bound metadata updates. usage() includes staging directories. Temporary writes may exceed the quota.

Pass owner="experiment-1" to save, then pin(key, "experiment-2") to share. Release exactly one reference with pin(key, owner, False) only after the experiment is retired. protect(key) also prevents removal. Old headers have no owners. Before enabling cleanup, supply every legacy checkpoint reference via live or pin each owner. Never use an older cleaner with pinned stores.

cleanup(keep=10, live=ids, target_bytes=budget) returns a dry run, ordered IDs, estimated logical bytes, retained count and target_met. Repeat with dry_run=False to recompute under the exclusive lock and delete eligible leaves up to the target. No target means prune every eligible entry. Newest entries, protected entries, named references, caller roots and all their ancestors survive even when the target cannot be met. The SDK rejects corrupt graphs and missing live IDs. The plan is O(N log N) time plus filesystem walks and O(N) metadata. retain(count) explicitly applies the same policy without a byte target or external roots.

A rename publishes each deletion separately. recover_cleanup() finishes recognized tombstones left after interruption. A killed cleanup can leave a valid partial subset. Native power-loss semantics apply. No remote locking or background daemon.
