"""YalqunDB embedded SDK. States are supplied by the caller."""
from contextlib import contextmanager
from functools import wraps
from secrets import randbits
from threading import RLock, Thread
from concurrent.futures import Future
from time import perf_counter_ns

import numpy as np

from ._yalqun import __version__, Database as _Core, Observation
from .adapters import from_qiskit, from_cirq, from_pennylane, condition_source, function_source


def _seed(seed):
    return randbits(64) if seed is None else seed


def _inputs(kwargs):
    return {k: v.astype(np.complex128) if type(v) is np.ndarray
            and v.dtype == np.complex64 else v for k, v in kwargs.items()}


class Database:
    """Local YQL store. A context manager closes the underlying engine on exit."""
    def __init__(self, engine):
        self._engine = engine
        self._lock = RLock()
        self._scope = ""
        self._active = False

    @classmethod
    def open(cls, path, *, observation_limit=256 << 20):
        """Open or create a local database directory with a byte limit per observation."""
        return cls(_Core.open(path, observation_limit))

    def __enter__(self) -> "Database":
        """Use the database as a resource. Use transaction() for atomic writes."""
        return self

    def __exit__(self, exc_type, exc, traceback) -> None:
        self.close()

    def __getattr__(self, name):
        if name.startswith("_") or name in {"begin", "commit", "rollback", "scoped"}:
            raise AttributeError(name)
        fn = getattr(self._engine, name)

        @wraps(fn)
        def call(*args, **kwargs):
            with self._lock:
                if self._active and name in {"close", "policies", "conflict"}:
                    raise ValueError("Conflict")
                return fn(*args, **kwargs)
        return call

    @contextmanager
    def transaction(self, context=""):
        with self._lock:
            if self._active:
                raise ValueError("Conflict")
            self._engine.begin()
            self._active = True
            self._scope = context
            try:
                yield self
            except BaseException:
                self._engine.rollback()
                raise
            else:
                self._engine.commit()
            finally:
                self._active = False
                self._scope = ""

    def rank_query(self, name, field, k, *, params=None, **filters):
        """Rank a state selected by a registered global single-RID query."""
        with self._lock:
            rows = self.execute_in("global", name, **(params or {}))
            if not isinstance(rows, list) or len(rows) != 1 or "@rid" not in rows[0]:
                raise ValueError("Select a unique record with @rid")
            return self.top_k(rows[0]["@rid"], field, k, **filters)

    def execute(self, name: str, /, **kwargs):
        """Execute a registered YQL query in the current transaction scope."""
        with self._lock:
            if self._scope:
                return self.execute_in(self._scope, name, **kwargs)
            return self._engine.execute(name, **_inputs(kwargs))

    def execute_in(self, scope, name, /, **kwargs):
        with self._lock:
            return self._engine.scoped(self._engine.version(), scope, name, **_inputs(kwargs))

    def execute_version(self, version, name, /, **kwargs):
        with self._lock:
            return self._engine.scoped(version, self._scope, name, **_inputs(kwargs))

    def reader(self):
        """Return an independent read-only handle frozen at the last commit."""
        with self._lock:
            return Database(self._engine._reader())

    def migrate_background(self, batch=8):
        """Run bounded Rust migration steps, returning a Future of migrated rows."""
        with self._lock:
            version = self._engine._migration_ticket(batch)
        future = Future()

        def migrate():
            if not future.set_running_or_notify_cancel():
                return
            total = 0
            try:
                while True:
                    with self._lock:
                        n = self._engine._background_batch(version, batch)
                    total += n
                    if not n:
                        break
            except BaseException as exc:
                future.set_exception(exc)
            else:
                future.set_result(total)

        Thread(target=migrate, name="yalqun-migration").start()
        return future

    def configure_cache(self, entries=4096, policy="lru", admission=2):
        with self._lock:
            self._engine.configure_cache(entries, policy, admission)

    def amplitude(self, rid, field, index):
        with self._lock:
            return complex(*self._engine.amplitude(rid, field, index))

    def sample(self, rid, field, axes, basis="Z", shots=1, seed=None):
        with self._lock:
            return self._engine.sample(rid, field, axes, basis, shots, _seed(seed))

    def measure(self, query, rid, field, axes, basis="Z", seed=None):
        with self._lock:
            return self._engine.measure(query, rid, field, axes, basis, _seed(seed))

    def sample_values(self, query, rid, state, field, shots=1, seed=None):
        with self._lock:
            return self._engine.sample_values(query, rid, state, field, shots, _seed(seed))

    def observation_field(self, rid, field):
        with self._lock:
            return self._engine.observation_field(rid, field, self._scope)

    @contextmanager
    def sampled_transaction(self, rid, field, seed=None):
        with self._lock:
            if self._active:
                raise ValueError("Conflict")
            label = self._engine.sample_context(rid, field, _seed(seed))
            with self.transaction(label):
                yield label

    def sample_rows(self, query, rid, state, shots=1, seed=None):
        with self._lock:
            return self._engine.sample_rows(query, rid, state, shots, _seed(seed))

    def inner_product(self, rid, other, field):
        with self._lock:
            return complex(*self._engine.inner_product(rid, other, field))

    def norm(self, rid, field):
        return self.scalar(rid, field, "norm")

    def shannon(self, rid, field):
        return self.scalar(rid, field, "shannon")

    def profile(self, name, /, **kwargs):
        with self._lock:
            before = self._engine.stats()
            devices = self._engine._devices()
            start = perf_counter_ns()
            result = self.execute(name, **kwargs)
            elapsed = perf_counter_ns() - start
            traffic = {k: {"read_bytes": r-devices[k][0], "write_bytes": w-devices[k][1]}
                       for k, (r, w) in self._engine._devices().items()
                       if k in devices and r >= devices[k][0] and w >= devices[k][1]}
            after = self._engine.stats()
            delta = {k: after[k] - before[k] for k in (
                "coalesced", "bytes_read", "state_reads", "cache_hits", "cache_misses",
                "wal_bytes", "evictions", "conditions_evaluated", "conditions_skipped",
                "adaptive_hits", "bitmap_hits", "range_hits", "expressions_reused")}
            return result, dict(delta, duration_ns=elapsed, candidates=after["candidates"],
                                adaptive=self._engine._adaptive(),
                                allocations=after["last_allocations"],
                                allocated_bytes=after["last_allocated_bytes"],
                                device_io=traffic, plan=self._engine.explain(name))

from .checkpoints import CheckpointStore as CheckpointStore
