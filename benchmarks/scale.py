"""Release workers use only new temporary databases and bounded block buffers."""
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time
import psutil
from environment import capture

RAW = Path("benchmarks/raw")
SEED = 20261222


def run_worker(exe, *args):
    command = list(map(str, [exe, *args]))
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as worker:
        process = psutil.Process(worker.pid)
        first = process.memory_info().rss
        peak = [first]
        stop = threading.Event()

        def sample():
            while not stop.wait(.002):
                try:
                    peak[0] = max(peak[0], process.memory_info().rss)
                except psutil.NoSuchProcess:
                    return

        thread = threading.Thread(target=sample)
        thread.start()
        try:
            worker.stdin.write("go\n")
            worker.stdin.flush()
            line = worker.stdout.readline()
            if not line:
                raise RuntimeError((command, worker.wait()))
            info = process.memory_info()
            cpu = process.cpu_times()
            peak[0] = max(peak[0], info.rss, getattr(info, "peak_wset", 0))
            worker.stdin.write("done\n")
            worker.stdin.flush()
            assert worker.wait(timeout=60) == 0
        finally:
            stop.set()
            thread.join()
        return dict(json.loads(line), rss_start=first, peak_rss=peak[0],
                    process_cpu_s=cpu.user+cpu.system, command=command)


def build(name):
    RAW.mkdir(exist_ok=True, parents=True)
    subprocess.run(["cargo","build","--release","--locked","--example",name], check=True)
    return Path("target/release/examples") / (name + (".exe" if os.name == "nt" else ""))


def main():
    exe = build("scale")
    report = {"environment": capture("release", SEED), "runs": []}
    for q in (20,24,26):
        with tempfile.TemporaryDirectory(dir=RAW) as db:
            capacity = {"free": shutil.disk_usage(db).free, "ram_available":psutil.virtual_memory().available}
            size = 16 << q
            row = dict(bits=q, logical_bytes=size, capacity=capacity)
            report["runs"].append(row)
            if capacity["free"] < 2*size or capacity["ram_available"] < 256 << 20:
                row["skipped"] = "capacity"
            else:
                measures={}
                row["measurements"]=measures
                for op in ["generate","open","amplitude","point","X","Y","pauli","diagonal","scan"]:
                    r = run_worker(exe, db, q, op, SEED)
                    measures[op]=r
                    print(q, op, r["duration_ns"], r["blocks"], r["peak_rss"], flush=True)
                row["physical_file_lengths"]={p.name:p.stat().st_size for p in Path(db).iterdir()}
                for op in ["amplitude","point"]:
                    assert measures[op]["blocks"] == 1 and measures[op]["segment_bytes"] == 65540
                assert measures["open"]["blocks"] == 0
                assert math.isclose(sum(x*x for x in measures["amplitude"]["value"]),measures["point"]["value"]["Prob"],abs_tol=1e-15)
                for op in ["X","Y","pauli","diagonal","scan"]:
                    assert measures[op]["blocks"] == (1 << q)//4096
                # The same real diagonal expectation via an independent generator sum.
                assert abs(measures["diagonal"]["value"]-measures["generate"]["z_reference"]) < 1e-12
                assert abs(measures["scan"]["value"]["Float"]-1) < 1e-10
                assert abs(2*measures["X"]["value"]["Prob"]-1-measures["pauli"]["value"]["Float"]) < 1e-12
            (RAW / "scale.json").write_text(json.dumps(report,indent=2))


if __name__=="__main__":
    main()
