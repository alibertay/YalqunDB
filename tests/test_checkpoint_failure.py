"""Process interruption, integrity and lock regression cases."""

import subprocess
import sys
from pathlib import Path

import numpy as np
import pytest
from yalqun import CheckpointStore

STATE = np.array([1, 0], dtype="<c16").tobytes()


def test_crash_before_publication(tmp_path):
    store = CheckpointStore(tmp_path)
    first = store.save("seed", STATE, protected=True)
    code = """
import os,sys
import yalqun.checkpoints as cp
import numpy as np
publish=cp._publish
def interrupt(*args):
    publish(*args)
    os._exit(73)
cp._publish=interrupt
cp.CheckpointStore(sys.argv[1]).save("unfinished", np.array([1,0],dtype="<c16").tobytes())
"""
    child = subprocess.run(
        [sys.executable, "-I", "-c", code, str(tmp_path)], timeout=30, check=False
    )
    assert child.returncode == 73
    assert len(store.page()) == 1
    assert store.load(first)["state"] == STATE
    assert store.retain(0) == 0


def test_damage(tmp_path):
    store = CheckpointStore(tmp_path)
    first = store.save("header", STATE)
    seg = Path(tmp_path, first, "state.ydb", "state.seg")
    with seg.open("r+b") as file:
        file.truncate(8)
    with pytest.raises(
        ValueError, match="Corrupt|corrupt|Io|I/O|truncated|buffer|UnexpectedEof"
    ):
        store.load(first)


def test_version(tmp_path):
    import yalqun.checkpoints as cp

    store = CheckpointStore(tmp_path)
    key = store.save("opaque", STATE)
    cp._publish(tmp_path / key, {**store.page()[0], "version": 2})
    with pytest.raises(ValueError, match="Unsupported"):
        store.load(key)


def test_multi_process(tmp_path):
    store = CheckpointStore(tmp_path)
    key = store.save("seed", STATE)
    code = """
from yalqun import CheckpointStore
import sys
s=CheckpointStore(sys.argv[1])
for _ in range(3):
    h=s.load(sys.argv[2])
    s.save(h["metadata"],h["state"],parent=h["id"])
"""
    children = [
        subprocess.Popen([sys.executable, "-I", "-c", code, str(tmp_path), key])
        for _ in range(3)
    ]
    assert [child.wait(timeout=45) for child in children] == [0, 0, 0]
    assert len(store.page()) == 10
    assert store.retain(1) == 8
    assert store.load(key)["state"] == STATE
