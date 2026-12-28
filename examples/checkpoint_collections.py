"""Compare checkpoint layout costs. Use a disposable local volume."""

import json
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter_ns
import statistics
import tracemalloc
from importlib.metadata import version

import numpy as np
from yalqun import CheckpointStore


def measure(n):
    with TemporaryDirectory() as tmp:
        store = CheckpointStore(tmp)
        blob = np.array([1] + [0] * 255, dtype="<c16").tobytes()
        row = {
            "records": n,
            "payload_bytes": n * len(blob),
            "version": version("yalqun"),
        }
        t = perf_counter_ns()
        keys = [store.save("header", blob) for _ in range(n)]
        row["write_ns"] = perf_counter_ns() - t
        row.update(store.usage())
        t = perf_counter_ns()
        tracemalloc.start()
        first = store.page(limit=32)
        row["first_page_ns"] = perf_counter_ns() - t
        row["page_python_peak"] = tracemalloc.get_traced_memory()[1]
        tracemalloc.stop()
        samples = []
        for key in keys[:: max(1, n // 20)]:
            t = perf_counter_ns()
            assert store.load(key)["state"] == blob
            samples.append(perf_counter_ns() - t)
        row["median_load_ns"] = statistics.median(samples)
        t = perf_counter_ns()
        for key in keys[:20]:
            assert store._read(key)["id"] == key
        row["metadata_mean_ns"] = (perf_counter_ns() - t) // 20
        (Path(tmp) / ".writing-test").mkdir()
        assert CheckpointStore(tmp).page(limit=32) == first
        t = perf_counter_ns()
        assert store.retain(n - 10) == 10
        row["prune_10_ns"] = perf_counter_ns() - t
        return row


for size in (100, 1000):
    print(json.dumps(measure(size)), flush=True)
