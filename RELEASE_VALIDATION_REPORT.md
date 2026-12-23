# YalqunDB release validation · 0.1.1

**Unpublished candidate.** The recommended patch preserves prior imports and adds a database context manager and extension version metadata. The 0.1.0 index files are unchanged. Code was pushed to main. No tag, deployment, account change or package publication took place. See [hosted checks at e47c8ee](https://github.com/alibertay/YalqunDB/actions/runs/51442339396) and [follow-up evidence](RELEASE_PROGRESS.md).

## Decision by distribution

| Target | Decision | Reason |
| --- | --- | --- |
| Heyit PyPI | Hold for hosted validation | Windows and Linux x86-64 passed. Require complete Mac coverage, artifact validation and protected approval. |
| YalqunDB PyPI | Hold for license decision and hosted validation | Same native coverage gap. No explicit repository license was found or added. |
| Heyit crates.io | Blocked | No crate named heyit. The qrt-core dry run passed, but qrt-engine packaging rejected unversioned path dependencies. Plan a facade and dependency publication order before offering cargo add heyit. |
| YalqunDB crates.io | Blocked | cargo package verified the local crate. The existing publish=false setting blocks the dry run. Resolve licensing and establish the minimum Rust version before changing that guard. |

The crates.io sparse index returned HTTP 404 for both desired names. The registry API returned 403. Availability is unconfirmed and neither name is reserved. Rust 1.85 was tested. Heyit declares this version. YalqunDB has no verified lower bound. The existing feature model keeps Python bindings separate from ordinary Rust use.

## Results

- Windows Rust baseline and candidate each passed 76 tests with `cargo test --workspace --locked`. Formatting and Clippy passed. No host-specific CPU optimizations were requested.
- 25 Python tests passed in the base test environment. The two optional cases skipped there passed with Qiskit 2.6.3, Cirq Core 1.8.0 and PennyLane 0.45.1 installed, for 27 passes. The eight new examples cover creation, storage, queries, conditional contexts, probabilities, means, experiments and cache reuse. The suite also exercises locking, rollback and Rust interoperability.
- The old Windows 3.13 packages upgraded to the candidates. The five Windows and five Linux interpreter environments ran installed-wheel examples and passed dependency, removal, reinstallation and joint checks. Rust and compiler directories were excluded from the Windows installer PATH. Binary-only pip was used throughout the wheel checks.
- The integration compared NumPy complex128 amplitudes and all four Z probabilities, checked an asymmetric qubit-order probe, overwrote the input buffer after insertion, updated a second record and reopened both rows. The conditional expectation was 15 before and after reopening.
- Source installations were exercised with isolated pip builds and fresh extracted archives. Final wheels were built from the extracted archives. Windows release builds used 16 codegen units, LTO disabled and Rust path remapping. Linux builds used the manylinux 2.28 x86-64 container. Checksums describe these exact local files. CI rebuilds may differ.
- All 11 files passed strict Twine checks, archive inspection and metadata consistency checks. Both introductory code snippets executed successfully. The README and package description rendered with readme-renderer. Actionlint accepted the three release-related workflows. Initial local checks preceded the GitHub runs.
- CPython 3.14 failed the PyO3 version check on Linux. The metadata now excludes it. The stable ABI trial remains experimental. [Platform matrix and sizes](PLATFORM_SUPPORT.md) · [Checksums](SHA256SUMS)

## Hygiene and limitations

The initial history had three commits. No matching credential or personal-path strings were identified by the initial text patterns. Internal development reports and research notes remain tracked for owner review. The early source archive included a pytest cache README. Updated exclusions removed the cache and unrelated benchmark/CI files. The candidate preserves the existing NumPy requirement and adds explicit context-manager cleanup.

The scan examined Git objects reachable from local refs for common token formats, key markers, personal paths, database and executable signatures. It cannot rule out all secrets. No live credential exposure was confirmed. The original Windows 0.1.0 extension contains a local user profile path. The new Windows extensions were checked for that profile string after rebuilding. No private values are reproduced here. Existing history and release files were preserved. Tracked notes and historical machine-generated evidence were retained. They are excluded from the Python artifacts.

The initial hosted matrix passed the Linux x86-64 and ARM64 wheel checks. Trusted publication has not run. The current directory holds 10 wheels and one source archive per project. Publication requires all 25 wheels and the archive for each project. Windows ARM64, musllinux, free-threaded Python, native Mac runtime behavior and live provider execution remain outside the verified claims.

## Owner actions and exact procedure

1. Review the diff, retained historical notes and release scope. Choose licensing terms before describing the repository as open source. Rebuild with the approved license.
2. Follow [PUBLISHING.md](PUBLISHING.md) to configure both protected environments and issuer mappings. Keep any account-wide legacy token out of CI.
3. Review main and authorize the version tag separately. Run the native matrix, resolve failures and review all artifacts. Dispatch TestPyPI first. Require a separate production decision and verify the final hashes and imports.
4. Keep Rust publication independent. Neither crate target is ready.

## Files changed or added in the initial candidate

- `.github/ISSUE_TEMPLATE/bug.md`
- `.github/ISSUE_TEMPLATE/feature.md`
- `.github/pull_request_template.md`
- `.github/workflows/python-release.yml`
- `.github/workflows/release.yml`
- `.github/workflows/security.yml`
- `.gitignore`
- `CHANGELOG.md`
- `CODE_OF_CONDUCT.md`
- `CONTRIBUTING.md`
- `Cargo.lock`
- `Cargo.toml`
- `PLATFORM_SUPPORT.md`
- `PUBLISHING.md`
- `PYTHON_SDK.md`
- `README.md`
- `README.tr.md`
- `RELEASE_CHECKLIST.md`
- `RELEASE_PROGRESS.md`
- `RELEASE_VALIDATION_REPORT.md`
- `SECURITY.md`
- `SHA256SUMS`
- `SUPPORT.md`
- `benchmarks/package_pilot.py`
- `docs/INDEX.md`
- `examples/bell_store.py`
- `examples/conditional_query.py`
- `examples/dependency_cache.py`
- `examples/expectation.py`
- `examples/experiment_comparison.py`
- `examples/heyit_yalqun.py`
- `examples/probability_query.py`
- `examples/quickstart.py`
- `examples/state_context.py`
- `examples/store_statevector.py`
- `python/Cargo.toml`
- `python/PYPI.md`
- `python/py/yalqun/__init__.py`
- `python/pyproject.toml`
- `python/src/lib.rs`
- `scripts/public_examples.txt`
- `scripts/test_wheel.py`
- `scripts/verify_release.py`

The ignored `rc-dist/` directory holds the local files. Local auditwheel, DLL and test summaries are under `artifacts/release/validation-0.1.1/`. [Task status](RELEASE_CHECKLIST.md) · [Progress](RELEASE_PROGRESS.md)
