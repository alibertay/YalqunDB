# Turpan integration

Import CheckpointStore from yalqun. Save result["metadata"] and result["state"] from a compatible deterministic simulator. Load the returned immutable ID after restart, then pass only those two keys to the runtime for validation and continuation. Use the parent ID to persist a branch. Store exact final experiment vectors separately from simulator checkpoints and observations. See CHECKPOINT_STORAGE.md, TOPK_QUERIES.md and PAGINATION.md.

See CHECKPOINT_STORAGE.md and STORAGE_POLICIES.md for direct bytes transfer, opaque Heyit v1/v2 metadata, shared pins, migration and dry-run cleanup. Cross-process integration is exercised by Turpan scripts/ecosystem.py.
