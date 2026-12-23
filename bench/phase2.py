"""Embedded Python workloads. All reported elapsed times include SDK conversion."""
import json
import os
import platform
import sqlite3
import tempfile
import time
import concurrent.futures
from pathlib import Path

import numpy as np
import psutil
from io_metrics import counters, changes

from yalqun import Database

N = 256
SOURCE = Path("examples/experiment.yql").read_text()
EXT = SOURCE.replace("virtual selected", """
virtual p10: probability = fn(new) => probability(new.state, |10>)
adaptive a10: probability = fn(new) => probability(new.state, |10>)
virtual selected""") + """
query repeated()=>Experiment when probability(state,|10>) >= 0.25
query shared()=>Experiment when probability(state,|10>) < 0.8
query via_virtual()=>Experiment when p10 >= 0.25
query via_adaptive()=>Experiment when a10 >= 0.25
@index(manual) query bitmap()=>Experiment when q[0] == 1 and p00 >= 0.25
"""
results = {}
proc = psutil.Process()


def bench(name, db, operation, n=200):
    before = db.stats() if db else {}
    disks = counters()
    io_before = proc.io_counters().read_bytes if hasattr(proc, "io_counters") else None
    times = []
    cpu = time.process_time_ns()
    for i in range(n):
        start = time.perf_counter_ns()
        operation(i)
        times.append(time.perf_counter_ns() - start)
    cpu = time.process_time_ns() - cpu
    after = db.stats() if db else {}
    delta = {key: after[key] - before[key] for key in (
        "state_reads", "cache_hits", "cache_misses", "adaptive_hits", "bitmap_hits",
        "wal_bytes", "bytes_read", "range_hits", "expressions_reused",
        "conditions_evaluated", "conditions_skipped") if key in before}
    if io_before is not None:
        delta["process_read_bytes"] = proc.io_counters().read_bytes - io_before
    if db:
        lookups = delta["cache_hits"] + delta["cache_misses"]
        delta["cache_hit_fraction"] = delta["cache_hits"]/lookups if lookups else None
    results[name] = dict(samples=n, device_io=changes(disks), ops_s=round(n*1e9/sum(times), 2),
                         latency_us=dict(zip(("p50","p95","p99","p99.9"),
                            np.percentile(times, [50,95,99,99.9], method="higher")/1000)),
                         cpu_ms=cpu/1e6, process_peak_bytes=getattr(proc.memory_info(), "peak_wset", None),
                         **delta)


def run(root):
    path = root / "records.ydb"
    db = Database.open(path)
    db.register(SOURCE)
    values = np.full((N, 4), 0.5, complex)
    for row in values:
        db.execute("save", state=row, threshold=0.2)
    bench("register", db, lambda _: db.register(EXT), 10)
    expected = [{"@rid": i+1} for i in range(N)]
    assert db.execute("by_probability", min=.25) == expected
    db.configure_cache(0)
    bench("uncached", db, lambda _: db.execute("repeated"))
    db.configure_cache(2*N)
    assert db.profile("repeated")[1]["state_reads"] == N
    assert db.profile("shared")[1]["state_reads"] == 0
    for name in ("repeated","shared","via_adaptive","via_virtual"):
        assert db.execute(name) == expected
        bench(name, db, lambda _: db.execute(name))
    bench("stored", db, lambda _: db.execute("by_probability", min=.25))
    db.force_scan(True)
    bench("scan", db, lambda _: db.execute("by_probability", min=.25))
    db.force_scan(False)
    assert db.execute_in("01","bitmap") == expected
    bench("bitmap", db, lambda _: db.execute_in("01","bitmap"))
    bench("threshold", db, lambda i: db.execute("change_threshold", id=1, value=.4 if i%2 else .3))
    db.conflict("last", 0)
    bench("context_write", db, lambda i: db.execute_in("01","change_threshold",id=1,value=.6 if i%2 else .5))
    db.conflict("strict", 0)
    def conflict(_):
        try:
            db.execute_in("global","change_threshold",id=1,value=.9)
        except ValueError as e:
            assert "Conflict" in str(e)
            return
        raise AssertionError("conflict missing")
    bench("conflict", db, conflict)
    def concurrent_call(i):
        if i == 0:
            return db.execute("change_threshold",id=2,value=.6)
        return db.execute("repeated")
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        bench("four_serialized_calls", db, lambda _: list(pool.map(concurrent_call,range(4))), 50)
    db.close()
    def reopen(_):
        db = Database.open(path)
        assert db.execute("repeated") == expected
        db.close()
    bench("recovery_and_query", None, reopen, 50)
    with sqlite3.connect(root/"ref.db") as conn:
        conn.execute("CREATE TABLE p (id INTEGER PRIMARY KEY, p REAL)")
        conn.executemany("INSERT INTO p VALUES(?,?)", ((i+1,.25) for i in range(N)))
        conn.execute("CREATE INDEX sorted ON p(p)")
        conn.commit()
        def sql(_):
            return [{"@rid": i} for i, in conn.execute("SELECT id FROM p WHERE p>=? ORDER BY id",(.25,))]
        assert sql(0)==expected
        bench("sqlite_materialized_read", None, sql)
    conn.close()
    def array(_):
        return [{"@rid": int(i)+1} for i in np.flatnonzero(np.abs(values[:,2])**2 >= .25)]
    assert array(0)==expected
    bench("numpy_in_memory",None,array)
    files = {f.name:f.stat().st_size for f in path.iterdir()}
    return dict(rows=N, python=platform.python_version(), numpy=np.__version__, system=platform.platform(),
                final_bytes=files, logical_state_bytes=values.nbytes,
                storage_amplification=sum(files.values())/values.nbytes, results=results)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as d:
        data = run(Path(d))
    Path(os.getenv("YALQUN_PHASE2_OUTPUT", "bench/phase2_results.json")).write_text(json.dumps(data,indent=2)+"\n")
