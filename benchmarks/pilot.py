"""Internal pilot using synthetic input, never requests a circuit execution."""
from tempfile import TemporaryDirectory
import csv
import json
from pathlib import Path
import numpy as np
from yalqun import Database

BASE = """table T{stored state:statevector<2> stored t:probability}
query add(v:statevector<2>,n:probability)=>T.insert(state:v,t:n)
query update(i:rid,n:probability)=>T(i).update(t:n)"""
EXT = BASE + """
 query phase()=>T when probability(state,q[1],basis:X,result:+)>t select @rid
 query y()=>T when probability(state,q[1],basis:Y,result:+)>t select @rid"""


def pilot(root):
    v = np.array([1,2,1j,2j],complex)/np.sqrt(10)
    db = Database.open(root)
    db.register(BASE)
    rid = db.execute("add", v=v, n=.4)
    db.close()
    db = Database.open(root)
    db.register(EXT)
    assert db.version() == 2
    records=[]
    for t in (.4,.7):
        if t == .7:
            db.execute("update",i=rid,n=t)
            db.attach_counts(rid,"counts",2,{0:3,1:7})
        for q,basis,bra in [("phase","X",np.array([1,1])),("y","Y",np.array([1,-1j]))]:
            ref = float(np.linalg.norm((bra/np.sqrt(2))@v.reshape(2,2))**2)
            rows,p = db.profile(q)
            actual = db.probability(rid,"state",[1],basis,0)
            assert np.isclose(actual,ref,rtol=0,atol=1e-12)
            assert rows == ([{"@rid":rid}] if ref>t else [])
            if t==.7:
                assert p["state_reads"]==0
            records.append(dict(rid=rid,basis=basis,threshold=t,expected=ref,actual=actual,
                                selected=bool(rows),blocks=p["state_reads"]))
    db.close()
    db = Database.open(root)
    np.testing.assert_array_equal(db.state(1,"state"),v)
    counts = np.array([3,7,0,0])
    np.testing.assert_allclose([db.observed_probability(1,"counts",i) for i in range(4)],counts/counts.sum())
    assert db.execute("y")==[{"@rid":1}] and db.execute("phase")==[]
    db.close()
    return records


if __name__ == "__main__":
    raw = Path("benchmarks/raw")
    raw.mkdir(parents=True,exist_ok=True)
    with TemporaryDirectory() as folder:
        result = pilot(folder)
    with (raw/"pilot.csv").open("w", newline="",encoding="utf-8") as output:
        writer=csv.DictWriter(output,fieldnames=result[0])
        writer.writeheader()
        writer.writerows(result)
    print(json.dumps({"scope":"internal","rows":result}))
