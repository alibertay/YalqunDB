"""Run unchanged Phase 2 workloads, keeping their previous JSON files intact."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import json
from environment import capture
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"bench"))
import phase2
import continuation
import large


def run(label):
    raw=Path("benchmarks/raw")
    raw.mkdir(parents=True, exist_ok=True)
    for name,module in [("phase2",phase2),("index",continuation),("large",large)]:
        phase2.results.clear()
        with TemporaryDirectory() as d:
            data = module.run(Path(d))
            data["environment"]=capture("release")
            (raw/f"{label}-{name}.json").write_text(json.dumps(data,indent=2))


if __name__=="__main__":
    run("current")
