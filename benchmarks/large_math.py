"""Exercise the new bounded reductions on phase-rich uniform random amplitudes."""
import json
from pathlib import Path
import shutil
import tempfile

import psutil
from scale import build, run_worker, capture, RAW, SEED


def main():
    exe = build("scale")
    out = RAW/"followup"
    out.mkdir(exist_ok=True, parents=True)
    report = dict(environment=capture("release", SEED), runs=[])
    for bits in (20,24,26):
        with tempfile.TemporaryDirectory(dir=out) as root:
            size = 16 << bits
            row = dict(qubits=bits, logical_bytes=size, free=shutil.disk_usage(root).free,
                       available=psutil.virtual_memory().available)
            report["runs"].append(row)
            if row["free"] < size*2 or row["available"] < 256 << 20:
                row["skipped"] = "capacity"
            else:
                m = row["measurements"] = {}
                for name in ("generate", "Y", "yy0", "yy1", "yy2", "yy3", "pauli", "variance"):
                    x = m[name] = run_worker(exe,root,bits,name,SEED)
                    if name != "generate":
                        blocks = (1 << bits)//4096
                        assert x["blocks"] == blocks * (4 if name=="variance" else 1)
                        assert x["max_request"] <= 65540
                    print(bits,name,x["blocks"],x["duration_ns"],x["peak_rss"],flush=True)
                probs = [m[f"yy{i}"]["value"]["Prob"] for i in range(4)]
                assert abs(sum(probs)-1) < 1e-11 and min(probs) >= 0
                assert abs(probs[0]+probs[2]-m["Y"]["value"]["Prob"]) < 1e-11
                assert abs(m["variance"]["value"]["Float"]+m["pauli"]["value"]["Float"]**2-1) < 1e-11
            (out/"large-math.json").write_text(json.dumps(report,indent=2))


if __name__=="__main__":
    main()
