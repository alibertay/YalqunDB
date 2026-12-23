"""Run the stored .crate in a fresh Rust client. Compare to the NumPy-checked wheel CSV."""
import csv
import math
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

raw = Path("benchmarks/raw")
import tomllib
name = "yalqun-" + tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    with tarfile.open(Path("target/package")/(name+".crate")) as archive:
        archive.extractall(root,filter="data")
    (root/"src").mkdir()
    shutil.copyfile("benchmarks/pilot.rs",root/"src/main.rs")
    (root/"Cargo.toml").write_text(f"""[package]
name="internal-pilot"
version="0.1.0"
edition="2021"
publish=false
[dependencies]
yalqun={{path="{name}"}}
""")
    shutil.copyfile("Cargo.lock",root/"Cargo.lock")
    output = subprocess.check_output(["cargo","run","--offline","--release","--","trial.ydb"],cwd=root,text=True)
    with (raw/"pilot.csv").open(newline="") as f:
        reference=list(csv.DictReader(f))
    actual=list(csv.DictReader(output.splitlines()))
    assert len(reference)==len(actual)==4
    for a,b in zip(actual,reference):
        for key in ("rid","basis","threshold","selected","blocks"):
            assert a[key].lower()==b[key].lower(),(a,b)
        assert math.isclose(float(a["actual"]),float(b["expected"]),abs_tol=1e-12,rel_tol=0)
    (raw/"rust-pilot.csv").write_text(output)
    print(output)
