# YalqunDB 0.1.3 verification

Windows CPython 3.13.18. Run cargo test -p yalqun --locked (77 passed) and cargo clippy --workspace --all-targets --locked -- -D warnings (passed after removing redundant casts). Build with maturin build --manifest-path python/Cargo.toml --locked --release -i python3.13 and cargo package -p yalqun --allow-dirty --locked --offline --no-verify. Install the local wheel with NumPy, pytest and optional adapters. Use python -I -m pytest -q tests --basetemp <fresh-path>.

| Candidate | Minimal environment | With Cirq Core and PennyLane |
|---|---|---|
| 0.1.2 | 33 passed, one adapter skip | 34 passed |
| 0.1.3 | 36 passed, one adapter skip | 37 passed |

The two earlier totals describe different installations. The optional run used Cirq Core 1.8 and PennyLane 0.45.1. Initial wheel collection failed on Python indentation. Rebuilt both platforms and repeated validation. The collection benchmark in examples/checkpoint_collections.py retains independent YDB directories. At 1000 small states, pruning ten dropped from 12455.5 to 502.5 ms. Median retrieval dropped from 5.64 to 4.51 ms. Writing rose from 11.66 to 13.18 s. A page still scans all headers. Timings are single Windows runs. See docs/collections.jsonl. No change to the dedication, schema or segment layout.

## Binary inventory

Local files, SHA-256. Rebuilds may differ.

~~~text
02d511f8a1266920fa7e5e27504d1681e4d5306ab0cc5121ad6c768414d52a90  rc-dist/ecosystem/yalqun-0.1.3-cp313-cp313-manylinux_2_35_x86_64.whl
4aa3cf09e39fadd0460a650986ebc593de76b2afdb2c5cde1b9b4c7ab754f7a9  rc-dist/ecosystem/yalqun-0.1.3-cp313-cp313-win_amd64.whl
38ef2a2f85925407d799e43eb9a9287ccab098b80510c40cdbbe403d7e7805bf  target/package/yalqun-0.1.3.crate
~~~
