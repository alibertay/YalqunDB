"""Atomic publication of typed YalqunDB states and opaque runtime headers."""

import hashlib
import heapq
import json
import os
from contextlib import contextmanager
from pathlib import Path
import re
import shutil
from tempfile import TemporaryDirectory
import time
import uuid

import numpy as np

from . import Database


def _sync(path):
    if os.name != "nt":
        fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)


def _encode(info):
    return json.dumps(info, sort_keys=True, separators=(",", ":")).encode()


def _publish(folder, info):
    raw = _encode(info)
    with (folder / "header.tmp").open("xb") as f:
        f.write(hashlib.sha256(raw).hexdigest().encode() + b"\n" + raw)
        f.flush()
        os.fsync(f.fileno())
    os.replace(folder / "header.tmp", folder / "header")
    _sync(folder)


class CheckpointStore:
    """One dedicated local directory, one exclusive writer or reader at a time."""

    def __init__(self, path, *, max_bytes=64 << 20, disk_bytes=None):
        self.path = Path(path).resolve()
        self.path.mkdir(parents=True, exist_ok=True)
        self.max_bytes = max_bytes
        self.disk_bytes = disk_bytes

    @contextmanager
    def _lock(self):
        with (self.path / ".checkpoint.lock").open("a+b") as lock:
            lock.seek(0)
            if os.name == "nt":
                import msvcrt

                msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
            else:
                import fcntl

                fcntl.flock(lock, fcntl.LOCK_EX)
            yield

    def _dir(self, key):
        if not isinstance(key, str) or not re.fullmatch("[a-f0-9]{32}", key):
            raise ValueError("Invalid checkpoint ID")
        path = self.path / key
        if path.resolve() != path:
            raise ValueError("Unexpected link in checkpoint store")
        return path

    def _read(self, key):
        file = self._dir(key) / "header"
        with file.open("rb") as f:
            data = f.read(65537)
        digest, _, body = data.partition(b"\n")
        if len(data) > 65536 or digest != hashlib.sha256(body).hexdigest().encode():
            raise ValueError("Checkpoint header integrity failure")
        info = json.loads(body)
        if info["version"] != 1 or info["id"] != key:
            raise ValueError("Unsupported checkpoint header")
        return info

    def _items(self):
        with os.scandir(self.path) as dirs:
            for entry in dirs:
                if re.fullmatch("[a-f0-9]{32}", entry.name):
                    yield self._read(entry.name)

    @staticmethod
    def _size(path):
        return sum(f.stat().st_size for f in path.rglob("*") if f.is_file())

    def usage(self):
        with self._lock():
            return {
                "bytes": self._size(self.path),
                "count": sum(1 for _ in self._items()),
            }

    def save(self, metadata, state, *, parent=None, protected=False):
        if not isinstance(metadata, str) or len(metadata.encode()) > 4096:
            raise ValueError("Expected a short runtime header")
        if (
            not isinstance(state, bytes)
            or not 32 <= len(state) <= self.max_bytes
            or len(state) & (len(state) - 1)
        ):
            raise ValueError("Expected a bounded complex128 state")
        vector = np.frombuffer(state, dtype="<c16")
        n = vector.size.bit_length() - 1
        with self._lock(), TemporaryDirectory(dir=self.path, prefix=".writing-") as tmp:
            if parent is not None:
                self._read(parent)
            key = uuid.uuid4().hex
            folder = Path(tmp) / key
            folder.mkdir()
            with Database.open(folder / "state.ydb") as db:
                db.register(
                    f"table Snapshot {{stored data:statevector<{n}>}}\nquery save(v:statevector<{n}>)=>Snapshot.insert(data:v)\nquery records()=>Snapshot when true select @rid"
                )
                rid = db.execute_in("global", "save", v=vector.copy())
            info = dict(
                id=key,
                version=1,
                parent=parent,
                protected=bool(protected),
                created_ns=time.time_ns(),
                metadata=metadata,
                rid=rid,
                bytes=len(state),
                sha256=hashlib.sha256(state).hexdigest(),
            )
            _publish(folder, info)
            if self.disk_bytes is not None and self._size(self.path) > self.disk_bytes:
                raise ValueError("Checkpoint disk budget exceeded")
            folder.rename(self._dir(key))
            _sync(self.path)
            return key

    def load(self, key):
        with self._lock():
            info = self._read(key)
            if not 32 <= info["bytes"] <= self.max_bytes:
                raise ValueError("Checkpoint exceeds memory budget")
            state_path = self._dir(key) / "state.ydb"
            if not state_path.is_dir() or state_path.resolve() != state_path:
                raise ValueError("Missing checkpoint database")
            with Database.open(state_path) as db:
                rid = info["rid"]
                if db.execute_in("global", "records") != [{"@rid": rid}]:
                    raise ValueError("Checkpoint record mismatch")
                if db.top_k(rid, "data", 1)["scanned"] * 16 != info["bytes"]:
                    raise ValueError("Checkpoint dimensions changed")
                state = db.state(rid, "data").astype("<c16", copy=False).tobytes()
            if hashlib.sha256(state).hexdigest() != info["sha256"]:
                raise ValueError("Checkpoint state integrity failure")
            return {**info, "state": state}

    def page(self, after=None, limit=64):
        if not 1 <= limit <= 1024:
            raise ValueError("Invalid page size")
        with self._lock():

            def cursor(i):
                return i["created_ns"], i["id"]

            return heapq.nsmallest(
                limit,
                (i for i in self._items() if after is None or cursor(i) > tuple(after)),
                key=cursor,
            )

    def protect(self, key, enabled=True):
        with self._lock():
            info = self._read(key)
            folder = self._dir(key)
            (folder / "header.tmp").unlink(missing_ok=True)
            _publish(folder, {**info, "protected": bool(enabled)})

    def _delete(self, key):
        if self._read(key)["protected"] or any(
            i["parent"] == key for i in self._items()
        ):
            raise ValueError("Protected or referenced checkpoint")
        trash = self.path / (".removed-" + key)
        self._dir(key).rename(trash)
        _sync(self.path)
        shutil.rmtree(trash)

    def delete(self, key):
        with self._lock():
            self._delete(key)

    def retain(self, keep):
        """Keep newest records, all protected records and their ancestors."""
        if not 0 <= keep <= 65536:
            raise ValueError("Invalid retention limit")
        with self._lock():
            recent = heapq.nlargest(
                keep, self._items(), key=lambda i: (i["created_ns"], i["id"])
            )
            saved = {i["id"] for i in recent}
            count = 0
            while True:
                leaf = next(
                    (
                        i
                        for i in self._items()
                        if not i["protected"]
                        and i["id"] not in saved
                        and not any(j["parent"] == i["id"] for j in self._items())
                    ),
                    None,
                )
                if leaf is None:
                    return count
                self._delete(leaf["id"])
                count += 1
