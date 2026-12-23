"""64 MiB of dense data, direct block reads, parallel readers and compaction."""
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Barrier
from phase2 import Database, bench, np, results

N = 64
SIZE = 1 << 16
SOURCE = """
table T{stored v:statevector<16> stored x:i64}
query add(a:statevector<16>,n:i64)=>T.insert(v:a,x:n)
query update(i:rid,n:i64)=>T(i).update(x:n)
query set(i:rid,a:statevector<16>)=>T(i).update(v:a)
query point()=>T when probability(v,|0000000000000000>)>0.5 select @rid
query inspect()=>T when true select x
query half()=>T when probability(v,q[15],basis:Z,result:0)>0.5 select @rid
"""


def files(path):
    return {f.name: f.stat().st_size for f in path.iterdir()}


def run(root):
    path = root / "source"
    db = Database.open(path)
    db.block_size(256)
    db.register(SOURCE)
    v = np.zeros(SIZE, dtype=np.complex128)
    with db.transaction():
        for j in range(N):
            v.fill(0)
            v[(j % 2) << 15] = 1
            db.execute("add", a=v, n=j)
    expected = [{"@rid": i + 1} for i in range(0, N, 2)]
    first, p = db.profile("point")
    assert first == expected and p["state_reads"] == N
    assert p["allocated_bytes"] > 0
    bench("warm_point", db, lambda _: db.execute("point"), 500)
    assert results["warm_point"]["state_reads"] == 0
    db.configure_cache(0)
    bench("uncached_point", db, lambda _: db.execute("point"), 100)
    assert results["uncached_point"]["state_reads"] == N * 100
    assert db.execute("half") == expected
    bench("streaming_half", db, lambda _: db.execute("half"), 10)
    assert results["streaming_half"]["state_reads"] == 10 * N * 128

    # Same point results across all workers. Only a separate scalar changes.
    # A sample includes dispatch and completion of three reads and one commit.
    barrier = Barrier(4)
    with ThreadPoolExecutor(4) as pool:
        for kind in ("serialized", "snapshots"):
            readers = [db] * 3 if kind == "serialized" else [db.reader() for _ in range(3)]
            def call(j, n):
                barrier.wait(timeout=20)
                if j == 3:
                    return db.execute("update", i=1, n=n)
                return readers[j].execute("point")
            def group(i):
                tasks = [pool.submit(call, j, i + 1) for j in range(4)]
                for task in tasks[:3]:
                    assert task.result() == expected
                tasks[3].result()
            bench(kind, db, group, 100)
            if kind == "snapshots":
                results[kind]["reader_state_reads"] = sum(r.stats()["state_reads"] for r in readers)
                results[kind]["reader_bytes_read"] = sum(r.stats()["bytes_read"] for r in readers)
                assert results[kind]["reader_state_reads"] == N * 300
                for r in readers:
                    r.close()
            else:
                assert results[kind]["state_reads"] == N * 300

    # Replaced and aborted dense writes leave unreachable bytes in the source.
    for j in range(8):
        db.execute("set", i=2, a=v)
    try:
        with db.transaction():
            db.execute("set", i=1, a=v)
            raise RuntimeError("rollback")
    except RuntimeError as exc:
        assert str(exc) == "rollback"
    assert db.execute("point") == expected
    before = files(path)
    bench("compact", db, lambda j: db.compact_into(root / str(j)), 3)
    assert before == files(path)
    after = files(root / "0")
    assert sum(after.values()) < sum(before.values())
    for j in range(3):
        copy = Database.open(root / str(j))
        assert copy.execute("point") == expected
        assert copy.execute("inspect") == db.execute("inspect")
        copy.close()
    db.close()
    logical = N * v.nbytes
    return dict(rows=N, logical_state_bytes=logical, first_point=p,
                before=before, after=after,
                amplification_before=sum(before.values())/logical,
                amplification_after=sum(after.values())/logical, results=results)


if __name__ == "__main__":
    with TemporaryDirectory() as d:
        data = run(Path(d))
    Path("bench/final_large.json").write_text(json.dumps(data, indent=2) + "\n")
