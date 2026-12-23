# Release work log

Local candidate 0.1.1 · 24 December 2026 · starting commit 01ea03d

| Stage | Outcome |
| --- | --- |
| Inventory | Reviewed Cargo workspace and lock, PyO3 0.23.5, Maturin metadata, binding APIs, workflows, SDK docs and 0.1.0 artifacts. |
| Baseline | 76 Rust tests and three original installed-package tests passed. |
| Packaging | Updated 0.1.1 versions and release description. Limited metadata to regular CPython 3.9–3.13 after the 3.14 build failed. Checked sdist contents, native dependencies and personal path strings. |
| Candidate iteration | Corrected Python indentation, the global context used by conditional inserts and stale distribution references before the final tests. |
| Platform tests | Five interpreter versions on Windows x64 and Linux x64. See [per-file results](PLATFORM_SUPPORT.md). |
| Integration | Validated Bell amplitudes, a qubit-order probe, input mutation, probabilities, conditional expectation, updates and persistence against NumPy. |
| Automation | Manual dispatch, required build checks, artifact manifest and isolated OIDC publisher prepared. Workflow lint passed. Hosted checks started on main. |
| Decision | Hold publication until approval and all mandatory checks pass. See [open items](RELEASE_CHECKLIST.md) and the [validation report](RELEASE_VALIDATION_REPORT.md). |

## GitHub validation

[Initial run at e47c8ee](https://github.com/alibertay/YalqunDB/actions/runs/51442339396) passed all five interpreter jobs on Linux ARM64. The Linux source job passed. A previous macOS workspace build failed on unresolved Python symbols. The native check now requests dynamic lookup for the Python cdylib only. A native macOS rerun is required. A previous Linux recovery test returned Busy once. The new hosted Linux check and the local Linux checks passed without changing locking semantics.

No Git history rewrite, account changes or package publication. No paid or live quantum jobs were run.
