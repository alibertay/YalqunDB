# YalqunDB Phase 2

## Baseline • 22 December 2026

Inspected all 26 project files, including previous architecture notes in README, docs/decisions, report and tasks. No git commits at baseline. Source snapshot retained locally in target/phase1. fmt, strict workspace clippy, 9 Rust and 3 Python tests passed. On two uniform states the stored p00 filter read 0 blocks, first and second dynamically registered p10 filters each read 2. Adding stored p10 raised SchemaChange.

Existing paths include one table, query versions, topological stored computation, virtual reads, point Z probability, serialized RID writes, CRC segments, WAL and a sorted probability index. Partial foundations for 007, 008, 015, 016, 018, 019, 021–029. Remaining features absent.

Checked entries have passing coverage for the stated scope. Unchecked entries are partial, with exclusions recorded inline.

## Current work map

001–004 extend parser, typed IR and VM with scoped views. Extend db and storage with delta logging and transactions. 005–007 share deterministic operations in compiler and block reader. 008–014 add math, sampling and immutable version access over segments. 015–018 extend catalog activation, predicate plans and indexes. 019–021 add representation contracts and resource limits. 022–025 expose the same core to both SDKs. 026–029 extend tests, bench and documentation, then rerun all checks.

- [x] YQ2-001 State context — Explicit and sampled contexts, bit order, serialized Sessions and transaction isolation tested in context, transactions and history.
- [x] YQ2-002 Conditional fields — Stored rule-arm slots, virtual and explicit maps, dependencies and correlated labels tested. Only scalar rule results and mask guards are supported.
- [x] YQ2-003 Visibility — Masks cover tables, records and fields. Dense and sparse/counts existence, contextual tombstones and references have regression tests.
- [x] YQ2-004 Contextual deltas — Scoped insert/update/delete, strict, first, last, priority and pure numeric max. Contextual index fallback and WAL batches tested.
- [x] YQ2-005 Expression cache — File-local immutable state keys for deterministic probability and math. Tests cover cross-query reuse, one-state replacement and rollback. One shared handle serializes misses. Independent snapshots have private caches.
- [x] YQ2-006 Adaptive fields — Bounded admission by frequency and entry size with configurable limits and hit counters. No automatic cost estimator.
- [x] YQ2-007 CSE — Typed graph interning across filters, fields and guards. Lazy evaluation and cross-query probability cache verified with caching both off and on in graph and cache tests.
- [x] YQ2-008 Basis probabilities — Dense Z/X/Y, custom orthonormal one-qubit basis and ordered marginals. Phases, imaginary inputs and Qiskit checks.
- [x] YQ2-009 Quantum operations — Rust typed operations including reduced density, mixed fidelity, entropy variants, norm, inner product and covariance. DSL and Python expose subsets.
- [x] YQ2-010 Observables — Pauli products, identity, weighted sums and Hermitian matrices tested. Weighted sums available via SDK.
- [x] YQ2-011 Conditional aggregation — Bell sampling, joint values, aggregation by scalar value and numerical expectations. The original all_values method still specializes in i64.
- [x] YQ2-012 Sampling — Rust/Python seeded sessions, single, multi, joint and conditional draws and registered when sample queries. Checked shared labels and unchanged WAL.
- [x] YQ2-013 Measurement — Full and subset axes, normalization, repeated projection and replacement. Every truncated prefix of a committed measurement was replayed in crash.rs.
- [x] YQ2-014 History — Retained states, branching, pointer sharing, parent IDs and history across restart. Compact copies reclaim unreachable chunks and preserve branch references. No in-place purge.
- [x] YQ2-015 Schema evolution — Writable typed defaults, explicit scalar backfill per live RID, four migration policies, three function policies and bounded background workers in both SDKs. Large atomic backfills must fit one frame.
- [x] YQ2-016 Condition compiler — Mixed AND/OR and parentheses, typed graph, masks, ordered reduced BDD nodes, node budget and expression fallback. Enumerated 32 contexts per strategy and budget.
- [x] YQ2-017 Inference — AND/OR prefixes combine strict and inclusive bounds. Distinct Z outcomes use compatible axes, numerical margins and conservative observation checks. Verified against reference mode. Uncertain cases fall back.
- [x] YQ2-018 Indexes — Shared ranges, compressed Boolean RID runs and cataloged partial expression indexes. Exact root or leading conjunct match. Verified against scans after contextual writes, rollback and restart.
- [x] YQ2-019 Representations — Dense blocks plus observation<n> for sparse vectors, distributions, counts, single precision, mixed data, stabilizers, products, MPS and binary networks. Tested persisted typed access and capability failures.
- [x] YQ2-020 Precision — Complex64 and complex128, exact counts, MPS truncation, per-outcome reported Z errors and type-derived capabilities round-tripped across both SDKs. No inferred global error bound.
- [x] YQ2-021 Large vectors — Direct and indirect blocks, COW, CRC, memory budget and streaming norm, Shannon and Z marginals. Verified one matching block out of 128.
- [x] YQ2-022 Rust SDK — Typed inputs, sessions, background worker, profile, snapshots, conditional distributions, history, measurements and backfill exercised in integration tests.
- [x] YQ2-023 Python SDK — NumPy, Qiskit, Cirq, PennyLane supplied data, restricted typed source, observation columns, custom bases, density, joint sampling and transaction wrappers. No embedded callbacks.
- [x] YQ2-024 Parity — Rust → Python → Rust on ordinary and compact files including phases, seeds, outcomes, history, observations, typed backfill and rollback. Shared error categories, background work and three optional framework inputs tested. No exhaustive error matrix.
- [x] YQ2-025 Diagnostics — Query plans, reuse, conditions, indexes, timing, segment bytes, optional Rust per-thread allocation counters and whole-device traffic. Device bytes cannot be attributed to one query.
- [x] YQ2-026 Benchmarks — Six drivers, including 64 MiB dense data, concurrent readers and a writer, compaction, recovery, SQLite, NumPy, frozen and serialized groups. Raw device counters in the final files. Windows x64 measured.
- [x] YQ2-027 Recovery — Corrupt blocks and frames, interrupted migration, measurement frame prefix sweep, observation token rollback, contextual deletes and randomized state checks. No hardware power-loss simulation.
- [x] YQ2-028 Documentation — All requested guides plus examples and baseline links. Python and legacy-wheel examples verified.
- [x] YQ2-029 Validation — Strict checks, benchmark runs, release wheel and SDK tests passed. [Final report](FINAL_REPORT.md).


## Iteration 1

001–004 partial. Explicit contexts, conditional i64 rules and maps, visibility masks, scoped CRUD, conflict handling, tombstones and atomic WAL batches added. cargo test passed including tests/context.rs. Serialized transactions. Conditional stored representation and index maintenance still need work.

## Iterations 2–4

005–007. Two-row regression in tests/cache.rs now reads 2 blocks then 0 including a second predicate and a threshold change. One replacement causes one point read on the next A query. FIFO and rollback tested. CSE is local to deterministic IR nodes. Cache keys are segment-local immutable coordinates.

008–014. Quantum math, X/Y/Z/custom bases, structured and Hermitian observables, seeded correlated samples, partial projection and version retention. tests/quantum.rs and history.rs passed. Dense allocation limits and operator coverage remain bounded.

015. Additive computed fields supported. Four migration modes tested across reopen, background work is cooperative. Existing definitions and versions persist in WAL. 016–018 predicate and bitmap implementation in progress.

## Iterations 5–7

Predicate, representation and block tests passed. Typed AND/OR chains, single-bit mask and reduced decision chains, Z lower-bound proofs, manual compressed RID runs and shared ranges. Rust supports sparse inputs, counts, distributions, density, Z stabilizers, MPS and product factors at the math layer. Segment layout is configurable before data insertion. Corruption and streaming under low RAM tested.

Rust and Python API parity tests include Bell measurements, conditional transactions, seeded NumPy comparisons and optional Qiskit 2.6.3. All eight Python tests passed with the isolated SDK. Strict clippy passed. Restricted Python source supports a single typed comparison. Progress tracking and projection stages updated to avoid unrelated work.

## Iterations 8–10

Added per-stage dependencies, stored conditional arm materialization, reference checks, branch sharing, indirect immutable chunks, durable observation payloads, Python counts, expectation and measurement helpers. Rechecked release benchmarks after removing unnecessary row cloning. A 256-row repeated point predicate used zero additional reads after warm-up. Prior to caching, 200 calls requested 51,200 blocks. 24 Rust and 9 Python tests passed, including a terminated migration process, seeded NumPy checks and Qiskit. Legacy wheel wrote a database read successfully by the new wheel. Final documentation and checklist reconciliation in progress.

## Iteration 11

Snapshot copies both files under exclusive access and refuses pending groups or existing destinations. Added supplemental snapshot benchmark, 32 threshold combinations, WHEN SAMPLE binding, invalid Hermitian and weighted-operator checks. See FINAL_REPORT.md for the validation summary.


## Previous verification

30 Rust and 9 Python tests passed, including release-wheel tests with optional Qiskit. New tests also cover preserve/on_write/recompute, shared readers around a state replacement and complete-frame corruption. All four benchmark drivers ran. 17 items checked for the explicitly documented scope and 12 remain partial. Full device I/O instrumentation is unavailable. See [BENCHMARKS.md](BENCHMARKS.md) and [FINAL_REPORT.md](FINAL_REPORT.md).

## Continuation audit • 22 December 2026

The repository has no commits. The prior checklist above records its first implementation pass.
Rechecked the archived wheel with two uniform records, p00 / p10 / p10 read 0 / 2 / 2 blocks and stored p10 raised SchemaChange.
Before edits the current build read 0 / 2 / 0, or 0 / 2 / 2 with cache disabled. Stored p10 returned 0.25 twice. A new writable column still raised SchemaChange.
Baseline fmt, strict Clippy, 30 Rust tests and 9 Python tests passed including Qiskit.

The current work map above supersedes prior iteration counts. Each check applies to the tested scope on that line.

- [x] 001–004, 015. Defaults, required scalar backfill, migration worker, scope conflicts, lazy conditional guards and contextual migration restart passed.
- [x] 005–007, 016–018. Graph, planner, cache and index tests passed. Streaming Z marginal proof skipped its second operation, while a cross-basis query attempted the required computation.
- [x] 008–014, 019–021. Structured representations, primary observation fields, sampled sessions and bounded marginal reads passed. A new repeated measurement regression exposed a conflict with outcome metadata. Restricted delta resolution to bit-labeled keys and confirmed recovery and replacement.
- [x] 022–025. Cross-process SDK round trip, NumPy and three optional framework inputs passed.
- [x] 026–029. Ran all five drivers and verified the archived format and packaged wheel. Reviewed the guide examples. Device I/O and allocator gaps were open at that checkpoint.

## Previous verification with five drivers

47 Rust tests passed. All 16 Python tests passed against both the editable release extension and the unpacked release wheel. Formatting, strict workspace Clippy and the example succeeded. The observation round trip includes a two-site MPS with reported Z errors and a connected binary tensor network. At this checkpoint, 25 items had tested coverage. Items 017, 024, 025 and 026 were partial. See [the report](FINAL_REPORT.md) and [raw measurements](BENCHMARKS.md).

## Follow-up work

Rechecked 47 Rust and 16 Python tests before edits. PhysicalDrive0 counters are available for device-wide sampling.

- [x] 017. tests/chains.rs and planner passed for AND/OR chains, normalized multi-outcome bounds, numerical fallback, and comparison to reference mode.
- [x] 024. tests/test_remaining.py passed for typed backfill, errors, and the Python migration worker. Rust reopened the resulting catalog and verified the values.
- [x] 025. tests/telemetry.rs and tests/test_remaining.py passed. Per-thread Rust allocation traffic and whole-device counters are distinct from logical segment reads.
- [x] 026. Six drivers ran, including a 64 MiB dense workload, matched serial and parallel groups, device counters, and re-opening all compact copies.
- [x] Storage. tests/compact.rs covers live versions, shared blocks, automatic rollback cleanup in the copy, restartable migration, resource budgets, corruption, and four frozen readers with a writer.

## Current verification

- [x] The 29 items above have passing coverage for the specified capabilities. The checklist describes an embedded implementation. Platform limits, representation constraints, unsupported combinations and API changes are listed in [FINAL_REPORT.md](FINAL_REPORT.md).
- [x] 58 Rust tests and 20 Python tests passed. The Python suite ran separately against the editable release and the unpacked wheel. The Rust workspace passed formatting, strict Clippy and all features. Also checked formatting on the included operations file.
- [x] Checked the checkpoint seal and deleted RID references. Python compacted a Rust-created database after measurement, then Rust verified the historical state and committed outcome. Six benchmark drivers ran after the last storage change. [Measurements](BENCHMARKS.md).
