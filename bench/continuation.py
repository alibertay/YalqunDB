"""Test partial indexes and shared deterministic operands against identical results."""
import json
import os
import tempfile
import tracemalloc
from pathlib import Path
from phase2 import Database, bench, np, results
from yalqun import Observation

N = 512
schema = """
table T {
    stored v:statevector<2>
    stored x:i64
    virtual p:probability=fn(new)=>probability(new.v,|01>)
    virtual flag:bool=fn(new)=>probability(new.v,|01>)>0.1
}
index high on T when x>=448
query add(a:statevector<2>,n:i64)=>T.insert(v:a,x:n)
query filtered(n:i64)=>T when x>=448 and x<n select @rid
@index(none) query scan(n:i64)=>T when x>=448 and x<n select @rid
query shared()=>T when probability(v,|01>)>0.2 and flag select p
query nested()=>T when (q[0]==1 and q[1]==0) or (q[1]==1 and q[0]==0)
"""


def run(root):
    db = Database.open(root / "graph")
    db.register(schema)
    v = np.full(4, .5, complex)
    with db.transaction():
        for i in range(N):
            db.execute("add", a=v, n=i)
    for n in (0, 448, 449, 500, 512):
        assert db.execute("filtered", n=n) == db.execute("scan", n=n)
    for name in ("filtered", "scan"):
        bench(name, db, lambda _: db.execute(name, n=500))
    db.configure_cache(0)
    rows, stats = db.profile("shared")
    assert rows == [{"p": .25}] * N
    assert stats["state_reads"] == N
    assert stats["expressions_reused"] >= 2*N
    bench("graph_no_cache", db, lambda _: db.execute("shared"), 100)
    assert len(db.execute_in("10", "nested")) == N
    bench("nested_bdd", db, lambda _: db.execute_in("10", "nested"))
    tracemalloc.start()
    rows = db.execute("filtered", n=500)
    _, peak = tracemalloc.get_traced_memory()
    tracemalloc.stop()
    assert len(rows) == 52
    db.close()
    db = Database.open(root / "observations")
    db.register("""table T {stored v:observation<40>}
        query add(a:observation<40>)=>T.insert(v:a)
        query hot()=>T when probability(v,|1000000000000000000000000000000000000000>)>=0.9""")
    sparse = Observation.sparse(40, {1 << 39: (0, 1)})
    with db.transaction():
        for _ in range(N):
            db.execute("add", a=sparse)
    assert len(db.execute("hot")) == N
    bench("sparse_40", db, lambda _: db.execute("hot"))
    db.close()
    return {"rows": N, "filtered_python_peak_traced_bytes": peak, "results": results}


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as d:
        data = run(Path(d))
    Path(os.getenv("YALQUN_CONTINUATION_OUTPUT", "bench/continuation.json")).write_text(json.dumps(data, indent=2) + "\n")
