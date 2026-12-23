"""Capture a tiny local fixture with the installed engine. Never overwrite a reference."""
import json
import tempfile
from pathlib import Path
import numpy as np
from yalqun import Database


def capture(destination):
    schema = """table T{stored v:statevector<2>}
    query add(a:statevector<2>)=>T.insert(v:a)
    query one()=>T when probability(v,|01>)>0.99 select @rid
    query two()=>T when probability(v,|10>)>0.99 select @rid"""
    with tempfile.TemporaryDirectory() as d:
        db = Database.open(d)
        db.register(schema)
        db.execute("add", a=np.array([0, 1j, 0, 0], complex))
        assert db.execute("one") == [{"@rid": 1}] and not db.execute("two")
        db.close()
        data = {p.name:list(p.read_bytes()) for p in Path(d).iterdir()}
    with Path(destination).open("x",encoding="utf-8") as f:
        json.dump(dict(files=data, schema_version=1, label="01", index=1, q0=1, q1=0,
                       amplitude=[0,1], hits=[1]), f)
        f.write("\n")


if __name__ == "__main__":
    import sys
    capture(sys.argv[1])
