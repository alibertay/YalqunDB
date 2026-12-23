# YalqunDB

[![PyPI](https://img.shields.io/pypi/v/yalqun)](https://pypi.org/project/yalqun/)
[![Candidate CPython](https://img.shields.io/badge/candidate_CPython-3.9–3.13-blue)](PLATFORM_SUPPORT.md)
[![Candidate checks](https://github.com/alibertay/YalqunDB/actions/workflows/python-release.yml/badge.svg)](https://github.com/alibertay/YalqunDB/actions/workflows/python-release.yml)


Store a quantum state once and ask new questions without executing the circuit again. YalqunDB is an experimental embedded Rust database with typed YQL queries and a NumPy interface. The example below assigns a value of 10 or 20 according to the low bit of the stored state.

## Install

~~~sh
python -m pip install --only-binary=:all: yalqun
~~~

| Distribution | Prebuilt targets |
| --- | --- |
| PyPI 0.1.0 | Windows x86-64, CPython 3.13 |
| Local 0.1.1 candidate | See [tested files and platforms](PLATFORM_SUPPORT.md) |
| [Native CI](https://github.com/alibertay/YalqunDB/actions/runs/51442339396) | Linux ARM64 passed on CPython 3.9–3.13. macOS validation is incomplete. |

Binary installation requires a matching wheel. Source builds need Rust, Cargo and a native compiler. NumPy is a required dependency.

## Quick start

~~~python
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from yalqun import Database

schema = """table R {
   stored state: statevector<2>
   stored conditional value: i64 {
       when q[0] == 0 => 10
       when q[0] == 1 => 20
   }
   virtual conditional other: i64 explicit {
       when |00> => 10
       when |01> => 10
       when |10> => 20
       when |11> => 20
   }
}
query add(v:statevector<2>) => R.insert(state:v)
query replace(id:rid,v:statevector<2>) => R(id).update(state:v)
query read() => R when true select @rid,value,other
query remove(id:rid) => R(id).delete()
"""
with TemporaryDirectory() as folder:
    db = Database.open(Path(folder) / "experiment.ydb")
    try:
        db.register(schema)
        vector = np.array([1, 0, 0, 1], dtype=np.complex128) / np.sqrt(2)
        rid = db.execute_in("global", "add", v=vector)
        mean = db.expected_value("read", rid, "state", "value")
        assert np.isclose(mean, 15)
        print(mean)
    finally:
        db.close()
~~~

The two outcomes are equally likely. Their weighted mean is 15. Transactions select a state context, while explicit global writes store a new state. Use `db.close()` explicitly with 0.1.0. The database context manager is new in 0.1.1.

[Quickstart](examples/quickstart.py) · [Store statevector](examples/store_statevector.py) · [Conditional query](examples/conditional_query.py) · [State context](examples/state_context.py) · [Probability query](examples/probability_query.py) · [Expectation](examples/expectation.py) · [Experiment comparison](examples/experiment_comparison.py) · [Dependency cache](examples/dependency_cache.py)

## Architecture and limits

Python passes arrays into the Rust engine through PyO3. The engine compiles YQL, stores state blocks and evaluates conditional fields. The dependency cache reuses computed values across reads. Use normalized complex128 vectors. Storage, comparison and query operations consume existing states. Circuit execution is external. Rust-only APIs are documented separately.

[Architecture](ARCHITECTURE.md) · [Python API](PYTHON_SDK.md) · [Rust API](RUST_SDK.md) · [YQL](YQL_REFERENCE.md) · [Türkçe](README.tr.md)

## Performance

The [Windows benchmark](BENCHMARKS.md) recorded p50 of 466.4 µs uncached and 63.7 µs warm across 200 Python p10 queries on 256 rows. This historical workload illustrates cache behavior. Results depend on schema, hardware and state size.

## Development

Use Rust 1.85 and CPython 3.13 for the reference build. Run `cargo test --workspace --locked` at the root. Follow [build and verification instructions](PUBLISHING.md) for an isolated wheel install. See [contributing](CONTRIBUTING.md), [support](SUPPORT.md) and the [documentation index](docs/INDEX.md).

## Related projects

[Heyit](https://github.com/alibertay/Heyit) provides an optional execution runtime for generating states. The [joint example](examples/heyit_yalqun.py) needs both 0.1.1 candidates. Run `python examples/heyit_yalqun.py` to check Bell and GHZ states, relative phase, qubit ordering and persistent conditional values against NumPy. Neither base package depends on the other.

## License

No license has been selected in this repository. Contact the owner before redistributing code.

## Dedication

Dedicated to Yalqun Rozi.

*Yalqun Rozi’ye ve Uygur dilini yaşatanlara ithafen.*
