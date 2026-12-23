from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from yalqun import Database

with TemporaryDirectory() as root:
    db = Database.open(Path(root) / "experiments.ydb")
    db.register_file(Path(__file__).with_suffix(".yql"))
    state = np.full(4, 0.5, dtype=np.complex128)
    rid = db.execute("save", state=state, threshold=0.20)
    assert db.execute("selected_runs") == [{"@rid": rid, "p00": 0.25}]
    before = db.stats()["state_reads"]
    db.execute("change_threshold", id=rid, value=0.30)
    assert not db.execute("selected_runs")
    assert db.execute("by_probability", min=0.25) == [{"@rid": rid}]
    reads = db.stats()["state_reads"] - before
    assert reads == 0
    print(f"RID={rid}, p00=0.25, selected=1->0, by_probability=1, state_reads={reads}")
    db.close()
