import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from phase2 import bench, results, Database, SOURCE, np


with TemporaryDirectory() as folder:
    root = Path(folder)
    db = Database.open(root / "base")
    db.register(SOURCE)
    for _ in range(256):
        db.execute("save", state=np.full(4, .5, complex), threshold=.2)
    bench("snapshot", db, lambda i: db.snapshot(root / str(i)), 50)

    def restore(i):
        copy = Database.open(root / str(i))
        assert len(copy.execute("selected_runs")) == 256
        assert copy.amplitude(1, "state", 0) == .5
        copy.close()

    bench("open_snapshot", None, restore, 50)
    db.close()
Path(os.getenv("YALQUN_SNAPSHOT_OUTPUT", "bench/snapshot.json")).write_text(json.dumps(results, indent=2) + "\n")
