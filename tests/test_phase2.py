import concurrent.futures
from pathlib import Path

import numpy as np
import pytest

from yalqun import Database, condition_source, from_cirq, from_pennylane, from_qiskit

SOURCE = Path("examples/experiment.yql").read_text()
BELL = """table R {stored state:statevector<2>
conditional value:i64 {when q[0] == 0 => 10 when q[0] == 1 => 20}
conditional y:i64 {when q[1] == 0 => 10 when q[1] == 1 => 20}}
query add(v:statevector<2>)=>R.insert(state:v)
query replace(id:rid,v:statevector<2>)=>R(id).update(state:v)
query read()=>R when true select @rid,value,y
query remove(id:rid)=>R(id).delete()
"""


def test_bell(tmp_path):
    db = Database.open(tmp_path)
    db.register(BELL)
    v = np.array([1, 0, 0, 1], complex) / np.sqrt(2)
    rid = db.execute_in("global", "add", v=v)
    assert db.all_values("read", rid, "state", "value") == pytest.approx({10: .5, 20: .5})
    assert db.expected_value("read", rid, "state", "value") == pytest.approx(15)
    assert set(db.sample_values("read", 1, "state", "value", 300, 123)) == {10, 20}
    assert db.existence_probability(1, "state") == pytest.approx(1.)
    with pytest.raises(RuntimeError):
        with db.transaction("01"):
            db.execute("remove", id=rid)
            assert not db.execute("read")
            raise RuntimeError
    def check(i):
        ctx = format(i % 4, "02b")
        with db.transaction(ctx):
            row = db.execute("read")[0]
            assert row["value"] == 10 + (i & 1) * 10
            assert row["y"] == 10 + ((i >> 1) & 1) * 10
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        list(pool.map(check, range(50)))
    with pytest.raises(ValueError, match="Context"):
        db.execute("read")
    assert db.entanglement(1,"state",[0]) == pytest.approx(1)
    assert db.moment(1,"state",[(1., [(0,"Z"),(1,"Z")])],False) == pytest.approx(1)
    assert db.moment(1,"state",[(1., [(0,"Z")])],True) == pytest.approx(1)
    assert db.fidelity(1,1,"state") == pytest.approx(1)
    db.retain(1, 2)
    old = db.history(1, "state")[0][0]
    outcome = db.measure("replace", 1, "state", [1], seed=123)
    db.close()
    db = Database.open(tmp_path)
    assert db.outcome(1, "state") == outcome
    assert db.sample(1, "state", [0], shots=50) == [outcome] * 50
    np.testing.assert_array_equal(db.state(1, "state", old), v)
    db.close()


def test_parity(tmp_path):
    db = Database.open(tmp_path)
    cond = condition_source("def dominant(p: probability, min: probability) -> bool: return p >= min")
    with pytest.raises(ValueError):
        condition_source("def bad(a:i64): return print(a)")
    db.register(cond + SOURCE[SOURCE.index("table"):])
    for sign in (1, -1):
        v = np.array([.5, .5, .5*sign, .5*sign], np.complex64)
        i = db.execute("save", state=v, threshold=.2)
        assert db.probability(i, "state", [1], "X", 0) == pytest.approx(float(sign == 1))
    db.register(SOURCE + " query ten()=>Experiment when probability(state,|10>) > 0.2")
    assert db.profile("ten")[1]["state_reads"] == 2
    assert db.profile("ten")[1]["cache_hits"] == 2
    db.close()


def test_random_states(tmp_path):
    db = Database.open(tmp_path)
    db.register(SOURCE.replace("<2>", "<3>").replace("|00>", "|000>"))
    rng = np.random.default_rng(729)
    for v in [np.array([1,0,0,0,0,0,0,1], complex)] + [
            rng.normal(size=8)+1j*rng.normal(size=8) for _ in range(12)]:
        v /= np.linalg.norm(v)
        rid = db.execute("save", state=v, threshold=.1)
        for q in range(3):
            for b, plus in [("X", [1,1]), ("Y", [1,1j]), ("Z", [1,0])]:
                ket = np.array(plus) / np.linalg.norm(plus)
                expected = np.linalg.norm(np.tensordot(ket.conj(), v.reshape(2,2,2), axes=(0,2-q)))**2
                assert db.probability(rid, "state", [q], b, 0) == pytest.approx(expected)
    db.close()


def test_adapters():
    a = np.array([0, 1, 0, 0], complex)
    assert np.argmax(from_cirq(a)) == np.argmax(from_pennylane(a)) == 2
    assert np.argmax(from_pennylane(a, first_wire="msb_first")) == 1


def test_qiskit(tmp_path):
    statevector = pytest.importorskip("qiskit.quantum_info").Statevector
    db = Database.open(tmp_path)
    db.register(SOURCE)
    s = statevector([.5, .5j, -.5, .5])
    db.execute("save", state=from_qiskit(s), threshold=.2)
    for q in [[0], [1], [1,0]]:
        for r, expected in enumerate(s.probabilities(qargs=q)):
            assert db.probability(1, "state", q, "Z", r) == pytest.approx(expected)
    db.close()

def test_interrupted_migration(tmp_path):
    import subprocess
    import sys
    src = SOURCE.replace("virtual selected", "stored p10: probability = fn(new) => probability(new.state, |10>) virtual selected")
    db = Database.open(tmp_path)
    db.register(SOURCE)
    for _ in range(4):
        db.execute("save", state=np.full(4,.5,complex), threshold=.1)
    db.attach_counts(1,"shots",2,{0:75,3:25})
    db.policies("manual","preserve")
    db.register(src)
    db.close()
    subprocess.run([sys.executable,"-c", """
import sys, os
from yalqun import Database
d=Database.open(sys.argv[1])
assert d.migrate_batch(2)==2
os._exit(0)
""", str(tmp_path)], check=True)
    db = Database.open(tmp_path)
    assert db.pending_migrations() == 2
    assert db.migrate_batch(10) == 2
    assert db.observed_probability(1,"shots",3)==.25
    db.close()
