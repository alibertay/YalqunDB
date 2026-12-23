import subprocess
import pytest
from yalqun import Database

BASE = "table T{stored x:i64} query add(a:i64)=>T.insert(x:a)"
REQUIRED = """table T{stored x:i64 stored p:probability stored enabled:bool}
query add(a:i64,b:probability,c:bool)=>T.insert(x:a,p:b,enabled:c)
query read(min:probability)=>T when p>=min and enabled select @rid,p"""
EXT = REQUIRED.replace("stored x:i64", "stored x:i64 stored y:i64 default -3")


def test_backfill_worker_and_rollback(tmp_path):
    db = Database.open(tmp_path)
    db.register(BASE)
    for i in range(20):
        db.execute("add", a=i)
    values = {i: {"p": i/20, "enabled": i%2 == 0} for i in range(1, 21)}
    wal = db.stats()["wal_bytes"]
    for bad, code in [({}, "SchemaChange"), ({1:{"p":2., "enabled":True}}, "Probability"),
                      ({1:{"p":True,"enabled":False}}, "Type"),
                      ({1:{"p":None,"enabled":False}}, "Null")]:
        with pytest.raises(ValueError, match=code):
            db.register_backfill(REQUIRED, {**values, **bad} if bad else {})
        assert db.stats()["wal_bytes"] == wal
    assert db.register_backfill(REQUIRED, values) == 2
    for value, code in [(2., "Probability"), (True, "Type"), (None, "Null")]:
        with pytest.raises(ValueError, match=code):
            db.execute("read", min=value)
    with pytest.raises(ValueError, match="Conflict"):
        db.migrate_background(4)
    db.policies("background", "preserve")
    db.register(EXT)
    with db.transaction():
        with pytest.raises(ValueError, match="Conflict"):
            db.migrate_background(2)
    with pytest.raises(ValueError, match="Dimension"):
        db.migrate_background(0)
    worker = db.migrate_background(3)
    assert worker.result(timeout=20) == 20
    assert db.pending_migrations() == 0
    assert db.execute("read", min=.95) == [{"@rid":20,"p":1.}]
    db.close()
    subprocess.run(["cargo", "run", "--quiet", "--locked", "--example", "parity", "--",
                    str(tmp_path), "backfill"], check=True)

def test_profile_allocations(tmp_path):
    db = Database.open(tmp_path)
    db.register(BASE)
    rid, p = db.profile("add", a=7)
    assert rid == 1 and p["allocations"] > 0 and p["allocated_bytes"] > 0
    assert p["bytes_read"] == 0 and p["wal_bytes"] > 0
    for traffic in p["device_io"].values():
        assert traffic["read_bytes"] >= 0 and traffic["write_bytes"] >= 0
    db.close()

def test_reader_and_compact(tmp_path):
    db = Database.open(tmp_path / "src")
    db.register(BASE + " query read()=>T when true select x")
    db.execute("add", a=1)
    reader = db.reader()
    db.execute("add", a=2)
    assert reader.execute("read") == [{"x": 1}]
    with pytest.raises(ValueError, match="ForbiddenWrite"):
        reader.execute("add", a=3)
    db.compact_into(tmp_path / "copy")
    copy = Database.open(tmp_path / "copy")
    assert copy.execute("read") == db.execute("read") == [{"x": 1}, {"x": 2}]
    db.close()
    assert reader.execute("read") == [{"x": 1}]
    reader.close()
    copy.close()

def test_observation_budget(tmp_path):
    from yalqun import Observation
    db = Database.open(tmp_path, observation_limit=1)
    db.register("table T{stored v:observation<1>} query add(a:observation<1>)=>T.insert(v:a)")
    with pytest.raises(ValueError, match="Budget"):
        db.execute("add", a=Observation.sparse(1, {1: (1, 0)}))
    assert db.stats()["observation_charge"] == 0
    db.close()
