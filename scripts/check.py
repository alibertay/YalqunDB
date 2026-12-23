"""Build locally and test the actual wheel in a fresh venv."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import venv


def run(*args, **kwargs):
    print("+", *args, flush=True)
    subprocess.run(args, check=True, **kwargs)


def install(root):
    py = root / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    env = dict(os.environ, PYTEST_DISABLE_PLUGIN_AUTOLOAD="1", PYTHONNOUSERSITE="1")
    env.pop("PYTHONPATH", None)
    env.pop("VIRTUAL_ENV", None)
    run("maturin", "build", "--release", "--locked",
        "-i", sys.executable, "-m", "python/Cargo.toml", "--out", root)
    wheel, = root.glob("*.whl")
    venv.EnvBuilder(with_pip=True).create(root)
    run(py, "-m", "pip", "install", "-r", "python/ci-requirements.txt", wheel, env=env)
    run(py, "-c", "import sys, pathlib, yalqun; print(yalqun.__file__); assert pathlib.Path(yalqun.__file__).is_relative_to(sys.prefix)", env=env)
    return py, env


if __name__ == "__main__":
    os.environ["PATH"]=str(Path(sys.executable).parent)+os.pathsep+os.environ["PATH"]
    logs=Path("benchmarks/raw")
    logs.mkdir(parents=True, exist_ok=True)
    run("cargo","fmt","--all","--","--check")
    run("rustfmt","--edition","2021","--check","src/operations.rs")
    run("cargo","clippy","--workspace","--all-targets","--all-features","--locked","--","-D","warnings")
    run("cargo","test","--workspace","--all-features","--locked")
    if sys.platform == "darwin":
        # The host interpreter provides Python symbols when it loads the cdylib.
        # Apply dynamic lookup only to the extension, never to tests or binaries.
        run("cargo", "build", "--release", "--locked", "-p", "yalqun")
        run("cargo", "rustc", "--release", "--locked", "-p", "yalqun-python", "--",
            "-C", "link-arg=-undefined", "-C", "link-arg=dynamic_lookup")
    else:
        run("cargo", "build", "--release", "--workspace", "--locked")
    with tempfile.TemporaryDirectory() as d:
        py, env=install(Path(d))
        run(py,"-m","pytest","-ra","--basetemp="+str(Path(d)/"cases"),"--junitxml="+str(logs/"pytest.xml"),env=env)
        with (logs/"wheel-env.txt").open("w") as f:
            run(py,"-m","pip","freeze",stdout=f,env=env)
        run(py,"benchmarks/pilot.py",env=env)
