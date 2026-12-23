"""Measure the installed release wheel sequentially, with explicit commands and environment."""
from pathlib import Path
import subprocess
import sys
import json
import time
from environment import capture

RAW = Path("benchmarks/raw")


def run():
    RAW.mkdir(exist_ok=True)
    tasks = ["tests/test_cache_matrix.py", "benchmarks/compare.py", "benchmarks/adaptive.py",
             "benchmarks/scale.py", "benchmarks/readers.py"]
    report = dict(environment=capture("release", 20261222), runs=[])
    for path in tasks:
        command = [sys.executable, path]
        print("+", *command, flush=True)
        start = time.perf_counter()
        result = subprocess.run(command)
        report["runs"].append(dict(command=command, elapsed_s=time.perf_counter()-start,
                                   returncode=result.returncode))
        (RAW/"commands.json").write_text(json.dumps(report, indent=2))
        result.check_returncode()


if __name__ == "__main__":
    run()
