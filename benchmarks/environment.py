"""Reproducibility metadata for local measurements. No Git staging."""
import hashlib, json, platform, shutil, subprocess, sys, time
from pathlib import Path
import psutil
from importlib.metadata import version, PackageNotFoundError


def command(*args):
    return subprocess.run(args, capture_output=True, text=True, check=True).stdout.strip()


def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def capture(profile, seed=None):
    files = [Path(x) for x in ("Cargo.toml","Cargo.lock","python/Cargo.toml","python/pyproject.toml","pytest.ini",".gitignore","python/ci-requirements.txt")]
    for folder in ("src","tests","examples","python/src","python/py","bench","benchmarks","scripts",".github"):
        files.extend(p for p in Path(folder).rglob("*") if "raw" not in p.parts and p.suffix in {".rs",".yql",".py",".yml",".toml",".txt"} or p.parent.name=="fixtures")
    hashes={p.as_posix():digest(p) for p in sorted(set(files)) if p.is_file()}
    packages={}
    for name in ("psutil","numpy","pytest","maturin","yalqun","cirq-core","pennylane","qiskit"):
        try:
            packages[name]=version(name)
        except PackageNotFoundError:
            pass
    return dict(packages=packages,root=command("git","rev-parse","--show-toplevel"),
        git=command("git","status","--short"), commits=command("git","rev-list","--all","--count"),
        timestamp=time.strftime("%Y-%m-%dT%H:%M:%S%z"), os=platform.platform(), cpu=platform.processor(),
        cores=psutil.cpu_count(logical=False), logical=psutil.cpu_count(), ram=psutil.virtual_memory().total,
        free_disk=shutil.disk_usage(".").free, rustc=command("rustc","-Vv"), cargo=command("cargo","-V"),
        python=sys.version, maturin=command("maturin","--version"), profile=profile, seed=seed,
        files=hashes, source=hashlib.sha256(json.dumps(hashes,sort_keys=True).encode()).hexdigest())


if __name__=="__main__":
    Path("benchmarks/raw").mkdir(exist_ok=True)
    Path("benchmarks/raw/"+sys.argv[1]+".json").write_text(json.dumps(capture("debug tests, release benchmarks"),indent=2))
