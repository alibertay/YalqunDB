"""Run from the repository root with a release build installed."""
import json
import os
import math
import platform
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from time import perf_counter_ns

import numpy as np
import psutil
from time import process_time_ns
from io_metrics import counters, changes
from yalqun import Database

N = 1024
SOURCE = Path("examples/experiment.yql")


def build(path):
    db = Database.open(path)
    db.register_file(SOURCE)
    for i in range(N):
        # Exactly 1/8 of rows pass min=0.875, with ties.
        p = (i * 37 % 128) / 128
        a = np.array([math.sqrt(p), math.sqrt(1 - p), 0, 0], complex)
        db.execute("save", state=a, threshold=0.2)
    for i in range(101):
        db.force_scan(True)
        expected = db.execute("by_probability", min=i / 100)
        db.force_scan(False)
        assert expected == db.execute("by_probability", min=i / 100)
    assert db.stats()["state_reads"] == N
    db.close()


def run(path, cache, op):
    cold = cache == "cold"
    n = 200 if cold else 1000
    write = op == "update"
    wal0 = (path / "delta.wal").stat().st_size
    times = []
    reads = 0
    if not cold:
        db = Database.open(path)
        db.force_scan(op == "scan")
        if not write:
            for _ in range(20):
                db.execute("by_probability", min=0.875)
    disks = counters()
    proc = psutil.Process()
    io_start = proc.io_counters().read_bytes if hasattr(proc, "io_counters") else None
    cpu_start = process_time_ns()
    for i in range(n):
        start = perf_counter_ns()
        if cold:
            db = Database.open(path)
            db.force_scan(op == "scan")
        if write:
            result = db.execute("change_threshold", id=1, value=0.30 if i % 2 == 0 else 0.20)
        else:
            result = db.execute("by_probability", min=0.875)
        times.append(perf_counter_ns() - start)
        stats = db.stats()
        if not write:
            assert len(result) == N // 8
            assert stats["candidates"] == (N if op == "scan" else N // 8)
        if cold:
            reads += stats["state_reads"]
            db.close()
    if not cold:
        reads = stats["state_reads"]
        db.close()
    cpu = process_time_ns() - cpu_start
    process_io = proc.io_counters().read_bytes - io_start if io_start is not None else None
    traffic = changes(disks)
    assert reads == 0
    info = psutil.Process().memory_info()
    peak = info.peak_wset if hasattr(info, "peak_wset") else None
    if peak is None:
        import resource
        peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
        if sys.platform != "darwin":
            peak *= 1024
    times.sort()
    return dict(device_io=traffic, process_read_bytes=process_io, cpu_ms=cpu/1e6,
                cache=cache, operation=op, samples=n,
                p50_us=times[math.ceil(n * .50)-1] / 1000,
                p95_us=times[math.ceil(n * .95)-1] / 1000,
                p99_us=times[math.ceil(n * .99)-1] / 1000,
                p999_us=times[math.ceil(n * .999)-1] / 1000,
                ops_s=round(n * 1e9 / sum(times), 1),
                state_blocks=reads, wal_added=stats["wal_bytes"] - wal0,
                wal_final=stats["wal_bytes"], index_bytes=stats["index_bytes"],
                peak_rss=peak, candidates=stats["candidates"])


def main():
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp) / "base.ydb"
        build(base)
        for cache in ("cold", "warm"):
            for op in ("scan", "index", "update"):
                path = Path(tmp) / f"{cache}-{op}.ydb"
                shutil.copytree(base, path)
                rows.append(json.loads(subprocess.check_output(
                    [sys.executable, __file__, str(path), cache, op], text=True)))
    data = dict(system=platform.platform(), python=platform.python_version(),
                numpy=np.__version__, rows=N, results=rows)
    Path(os.environ.get("YALQUN_BENCH_OUTPUT", "bench/results.json")).write_text(json.dumps(data, indent=2) + "\n")
    print(json.dumps(data, indent=2))


if __name__ == "__main__":
    if len(sys.argv) == 4:
        print(json.dumps(run(Path(sys.argv[1]), *sys.argv[2:])))
    else:
        main()
