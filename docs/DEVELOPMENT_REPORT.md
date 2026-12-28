# Local candidate 0.1.2

Build using cargo test -p yalqun, cargo clippy --workspace --all-targets -- -D warnings, cargo package -p yalqun --locked --allow-dirty --offline --no-verify and maturin build --release --manifest-path python/Cargo.toml -i python3.13 --locked. Install the wheel with NumPy and pytest, then run python -I -m pytest tests --basetemp <fresh-directory>. Existing test fixtures exercise old file compatibility.

Windows x64, cargo run --release --example top_k, 1 GiB uniform complex state supplied as an iterator. With a 4 MiB engine operation budget, 32 winners, 67,108,864 scanned and 1,024 checksummed reads, ranking took 658,189,000 ns in one run. This excludes state generation. The configured budget is not process RSS. Source in examples/top_k.rs. No time guarantee for another storage device.

Windows results. 77 Rust tests and strict workspace Clippy passed. 33 Python tests passed, including process termination immediately before publication, truncated data, unknown header versions and three concurrent readers/writers. The combined Cirq/PennyLane adapter case skipped because Cirq was unavailable in the dedicated environment. Use a fresh pytest --basetemp directory on this host to avoid the pre-existing pytest-current permission issue. Cross-process exact restoration passed on Windows and Ubuntu WSL with the 0.1.2 Heyit wheel. Read old YDBs directly. No schema migration is required.

## Binary inventory

Local files, SHA-256. Rebuilds may differ.

~~~text
b9c5ef2c7d6605d906b1e2e95228e13fd7a5eb31d0eaec8235f07616fc3f07ec  rc-dist/ecosystem/yalqun-0.1.2-cp313-cp313-manylinux_2_35_x86_64.whl
1a857d9a8fc6ea10468d8291b2349cb7bd96aef97de38639996e6dae43cdf7c9  rc-dist/ecosystem/yalqun-0.1.2-cp313-cp313-win_amd64.whl
2ee18291b15aee8119e9b09366b842cee25f9579c934e5861bc69f595cfd31d1  target/package/yalqun-0.1.2.crate
~~~
