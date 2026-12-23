"""Alternate two local wheels under a single Python interpreter version, one worker per run."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import os
import subprocess
import sys

from environment import capture, digest

OUT = Path("benchmarks/raw/followup")


def worker(destination):
    import yalqun
    assert Path(yalqun.__file__).resolve().is_relative_to(Path(os.environ["PYTHONPATH"]).resolve())
    sys.path.insert(0,str(Path("bench").resolve()))
    import phase2
    import continuation
    import large
    data = {}
    for name, module in [("phase2",phase2),("index",continuation),("large",large)]:
        phase2.results.clear()
        with TemporaryDirectory(dir=OUT) as d:
            trial = module.run(Path(d))
            data[name] = json.loads(json.dumps(trial))
    destination.write_text(json.dumps(data,indent=2))


def main(previous, current):
    OUT.mkdir(exist_ok=True,parents=True)
    files = {"previous":previous.resolve(),"current":current.resolve()}
    report = dict(environment=capture("release"),wheels={k:digest(v) for k,v in files.items()},runs=[])
    assert len(set(report["wheels"].values())) == 2
    with TemporaryDirectory() as tmp:
        for key,file in files.items():
            subprocess.run([sys.executable,"-m","pip","install","--no-index","--no-deps",
                            "--target",str(Path(tmp)/key),str(file)],check=True)
        for i in range(4):
            pair = []
            for key in (["previous","current"] if i%2==0 else ["current","previous"]):
                dest = OUT/f"paired-{i}-{key}.json"
                env = dict(os.environ,PYTHONPATH=str(Path(tmp)/key),PYTHONNOUSERSITE="1")
                subprocess.run([sys.executable,__file__,"--worker",str(dest)],env=env,check=True)
                data = json.loads(dest.read_text())
                row = dict(iteration=i,wheel=key,raw=dest.name)
                for section,name in [("phase2","repeated"),("index","filtered"),("large","snapshots"),("large","compact")]:
                    metric = data[section]["results"][name]
                    row[name] = metric["latency_us"]["p50"]
                    if name=="repeated":
                        assert metric["state_reads"]==0
                row["wal_bytes"] = data["large"]["results"]["snapshots"]["wal_bytes"]
                row["reader_blocks"] = data["large"]["results"]["snapshots"]["reader_state_reads"]
                pair.append(row)
                print(row,flush=True)
            for k in ["reader_blocks","wal_bytes"]:
                assert pair[0][k]==pair[1][k]
            report["runs"].extend(pair)
            (OUT/"paired.json").write_text(json.dumps(report,indent=2))


if __name__=="__main__":
    if sys.argv[1]=="--worker":
        worker(Path(sys.argv[2]))
    else:
        main(*map(Path,sys.argv[1:]))
