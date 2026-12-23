"""Run directly to save per-step counters, or with pytest to check invariants."""
import json
import tempfile
from pathlib import Path

import numpy as np
from yalqun import Database

SCHEMA = """
function pick(v:statevector<2>) -> probability => probability(v,|10>)
table T {
 stored state:statevector<2>
 stored t:probability
 virtual p:probability=fn(new)=>pick(new.state)
 virtual x1:probability=fn(new)=>probability(new.state,q[1],basis:X,result:+)
 virtual x0:probability=fn(new)=>probability(new.state,q[0],basis:X,result:+)
 virtual y1:probability=fn(new)=>probability(new.state,q[1],basis:Y,result:+)
}
query add(v:statevector<2>,n:probability)=>T.insert(state:v,t:n)
query replace(i:rid,v:statevector<2>)=>T(i).update(state:v)
query threshold(i:rid,n:probability)=>T(i).update(t:n)
@index(none) query A()=>T when p>t select @rid,p
@index(none) query B()=>T when p<0.8 select @rid,p
query X()=>T when true select @rid,x1
query Q()=>T when true select @rid,x0
query Y()=>T when true select @rid,y1
"""


def matrix(tmp_path):
    db, ref = [Database.open(tmp_path / name) for name in ("cached", "reference")]
    log = []
    for engine in (db, ref):
        engine.register(SCHEMA)
        for v in ([.5, .5, -.5, -.5], [0, 0, 1, 0]):
            engine.execute("add", v=np.array(v, complex), n=.5)
    db.configure_cache(128)
    ref.configure_cache(0)
    ref.force_scan(True)
    ref.reference_mode(True)

    def check(step, name, expected=None):
        rows, p = db.profile(name)
        assert rows == ref.execute(name)
        if expected is not None:
            assert (p["state_reads"], p["cache_misses"]) == (expected, expected), (step, p)
        log.append(dict(step=step, rows=rows, profile=p))
        return rows

    first = check("cold", "A", 2)
    assert first == [{"@rid": 2, "p": 1.}]
    assert check("repeat", "A", 0) == first
    assert check("shared", "B", 0) == [{"@rid": 1, "p": .25}]
    for engine in (db, ref):
        engine.execute("threshold", i=1, n=.1)
    assert len(check("threshold", "A", 0)) == 2
    for engine in (db, ref):
        engine.execute("replace", i=2, v=np.array([1, 0, 0, 0], complex))
    committed = check("replacement", "A", 1)
    frozen = db.reader()
    class Abort(Exception):
        pass
    try:
        with db.transaction(), ref.transaction():
            for engine in (db, ref):
                engine.execute("replace", i=1, v=np.array([0, 0, 1j, 0], complex))
            assert check("pending", "A", 1) != committed
            assert frozen.execute("A") == committed
            raise Abort()
    except Abort:
        pass
    assert check("rollback", "A") == committed == frozen.execute("A")
    frozen.close()
    for name in ("X", "Y", "Q"):
        check(name, name)
        assert log[-1]["profile"]["cache_misses"] == 2
    # Change only the body. The signature, field, calls and queries stay identical.
    changed = SCHEMA.replace("probability(v,|10>)", "probability(v,|00>)")
    for engine in (db, ref):
        engine.register(changed)
    assert check("function_v2", "A", 2) != committed
    for engine in (db, ref):
        engine.close()
    return log


def test_cache_reference(tmp_path):
    matrix(tmp_path)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as root:
        Path("benchmarks/raw/cache.json").write_text(json.dumps(matrix(Path(root)), indent=2))
