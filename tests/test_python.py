import gc
import weakref
from pathlib import Path

import numpy as np
import pytest
from yalqun import Database

SOURCE = Path(__file__).parents[1] / "examples" / "experiment.yql"


def test_embedded(tmp_path):
    db = Database.open(tmp_path)
    db.register_file(SOURCE)
    a = np.full(4, 0.5, dtype=np.complex128)
    ref = weakref.ref(a)
    rid = db.execute("save", state=a, threshold=0.2)
    a[:] = 0
    del a
    gc.collect()
    assert ref() is None
    assert rid == 1
    assert db.execute("selected_runs") == [{"@rid": 1, "p00": 0.25}]
    assert db.stats()["state_reads"] == 1
    db.execute("change_threshold", id=1, value=0.30)
    assert db.execute("selected_runs") == []
    assert db.execute("by_probability", min=0.25) == [{"@rid": 1}]
    assert db.stats()["state_reads"] == 1
    db.close()
    db = Database.open(tmp_path)
    assert db.execute_version(1, "by_probability", min=0.25) == [{"@rid": 1}]
    assert db.stats()["state_reads"] == 0
    db.close()


def test_invalid(tmp_path):
    db = Database.open(tmp_path)
    db.register_file(SOURCE)
    wal = db.stats()["wal_bytes"]
    for args, error in [({}, "Missing"), ({"min": None}, "Null"),
                        ({"min": True}, "Type"), ({"min": 1.1}, "Probability")]:
        with pytest.raises(ValueError, match=error):
            db.execute("by_probability", **args)
    with pytest.raises(ValueError, match="Overflow"):
        db.execute("change_threshold", id=2**80, value=0.3)
    for v in (np.ones(4), np.ones(8, complex)[::2], np.zeros(4, complex),
              np.ones(2, complex), np.full(4, np.nan, complex)):
        with pytest.raises(ValueError):
            db.execute("save", state=v, threshold=0.1)
    assert db.stats()["wal_bytes"] == wal
    db.close()

def test_large_state_and_abrupt_exit(tmp_path):
    import subprocess
    import sys

    source = SOURCE.read_text().replace("statevector<2>", "statevector<16>")
    source = source.replace("|00>", "|" + "1" * 16 + ">")
    db = Database.open(tmp_path)
    db.register(source)
    db.close()
    subprocess.run([sys.executable, "-c", """
import os
import sys
import numpy as np
from yalqun import Database

db = Database.open(sys.argv[1])
v = np.zeros(65536, dtype=np.complex128)
v[-1] = 1j
v.flags.writeable = False
assert db.execute("save", state=v, threshold=1.0) == 1
assert db.stats()["state_reads"] == 1
os._exit(0)
""", str(tmp_path)], check=True)
    db = Database.open(tmp_path)
    assert db.execute("selected_runs") == [{"@rid": 1, "p00": 1.0}]
    db.execute("change_threshold", id=1, value=0.8)
    assert db.execute("selected_runs") == [{"@rid": 1, "p00": 1.0}]
    assert db.stats()["state_reads"] == 0
    db.close()
