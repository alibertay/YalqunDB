"""Verify local packages without a Git HEAD. Never stage or publish anything."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib


def package():
    os.environ["PATH"] = str(Path(sys.executable).parent)+os.pathsep+os.environ["PATH"]
    target = Path("target").resolve()
    target.mkdir(exist_ok=True)
    package = tomllib.loads(Path("Cargo.toml").read_text())["package"]
    name = f'{package["name"]}-{package["version"]}'
    crate = target/"package"/(name+".crate")
    allowed = {"Cargo.toml","python/Cargo.toml","python/src/lib.rs"}
    for pattern in package["include"]:
        allowed.update(p.as_posix() for p in Path().glob(pattern) if p.is_file())
    with tempfile.TemporaryDirectory() as root:
        for source in sorted(allowed):
            destination = Path(root)/source
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source,destination)
        subprocess.run(["cargo","package","--locked","--offline","-p","yalqun",
                        "--target-dir",str(target)], cwd=root, check=True)
    with tarfile.open(crate) as archive:
        contents = {str(Path(m.name).relative_to(name).as_posix()) for m in archive if m.isfile()}
        assert contents <= allowed | {"Cargo.toml.orig"}, contents-allowed
        assert {"Cargo.toml","src/lib.rs","tests/fixtures/phase2.json"} <= contents
    with tempfile.TemporaryDirectory(dir=target) as folder:
        subprocess.run(["maturin","build","--release","--locked","--offline",
                        "-i",sys.executable,"-m","python/Cargo.toml","--out",folder],check=True)
        wheel, = Path(folder).glob("*.whl")
        dest = target/"wheels"/wheel.name
        dest.parent.mkdir(exist_ok=True)
        shutil.copyfile(wheel,dest)
    for path in (crate,dest):
        print(path.name, path.stat().st_size, hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    package()
