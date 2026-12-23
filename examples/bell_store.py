"""Small local fixture shared by the YalqunDB examples."""
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from yalqun import Database


@contextmanager
def experiment():
    with TemporaryDirectory(prefix="ölçüm 研究 ") as folder:
        with Database.open(Path(folder) / "bell.ydb") as db:
            db.register_file(Path(__file__).with_name("bell.yql"))
            vector = np.array([1, 0, 0, 1], dtype=np.complex128) / np.sqrt(2)
            yield db, db.execute_in("global", "add", v=vector)
