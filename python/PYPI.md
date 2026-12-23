# YalqunDB

Save a statevector once and evaluate several conditional queries without repeating the original circuit. A PyO3 extension connects NumPy to the embedded Rust storage engine. In this example, the two equally likely values are 10 and 20.

## Install

~~~sh
python -m pip install yalqun
~~~

The first release provides a Windows x86-64 CPython 3.13 wheel. Check the release files for additional targets. Use `--only-binary=:all:` to require a prebuilt wheel. Source installations require Rust, Cargo and a platform C toolchain. The current binding targets standard CPython 3.9–3.13. Python 3.14 and free-threaded builds are excluded. The native wheel targets are Windows x64, Linux x64 and ARM64 with glibc 2.28+, and macOS Intel and Apple Silicon. See the [platform evidence](https://github.com/alibertay/YalqunDB/blob/main/PLATFORM_SUPPORT.md) before choosing a build.

## Try it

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
    with Database.open(Path(folder) / "experiment.ydb") as db:
        db.register(schema)
        vector = np.array([1, 0, 0, 1], dtype=np.complex128) / np.sqrt(2)
        rid = db.execute_in("global", "add", v=vector)
        mean = db.expected_value("read", rid, "state", "value")
        assert np.isclose(mean, 15)
        print(mean)
~~~

Use complex128 arrays with unit norm. Qubit zero is the least significant bit. Close the database before opening it in another process.

The engine compiles YQL and caches dependent expressions. In a historical Windows test of 200 queries over 256 records, median query time was 466.4 microseconds uncached and 63.7 microseconds warm. See the [measurements](https://github.com/alibertay/YalqunDB/blob/main/BENCHMARKS.md). These measurements depend on the workload.

## Reuse a state across projects

With both 0.1.1 packages installed, run the [joint example](https://github.com/alibertay/YalqunDB/blob/main/examples/heyit_yalqun.py) with Python. It stores Bell and GHZ amplitudes and queries them again after reopening the database. [Heyit](https://github.com/alibertay/Heyit) is optional. To contribute, include a test and follow the [development guide](https://github.com/alibertay/YalqunDB/blob/main/CONTRIBUTING.md).

This experimental 0.x API may evolve. Test against your own workload before relying on it.

[Documentation](https://github.com/alibertay/YalqunDB#readme) · [Examples](https://github.com/alibertay/YalqunDB/tree/main/examples) · [Source](https://github.com/alibertay/YalqunDB) · [Issues](https://github.com/alibertay/YalqunDB/issues)

License information — No explicit license is declared. Ask the owner about redistribution before reusing the code.

Dedicated to Yalqun Rozi.
