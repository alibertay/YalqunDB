# YalqunDB

Store and query externally supplied quantum states in an embedded Rust database with NumPy support. This release is experimental.

~~~sh
python -m pip install yalqun
~~~

~~~python
from pathlib import Path
from tempfile import TemporaryDirectory
from yalqun import Database

with TemporaryDirectory() as folder:
    db = Database.open(Path(folder) / "demo.ydb")
    db.close()
~~~

Source builds require Rust, Cargo and a native compiler toolchain.
See the [project documentation](https://github.com/alibertay/YalqunDB) for more examples.
