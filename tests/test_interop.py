"""Cross a real database directory between the public Rust and Python SDKs."""
import json
import subprocess
import numpy as np
import pytest
from yalqun import Database


def test_sdk_roundtrip(tmp_path):
    def rust(*args):
        return subprocess.check_output(
            ["cargo", "run", "--quiet", "--locked", "--example", "parity", "--",
             str(tmp_path), *args], text=True)

    draws = json.loads(rust("create"))
    db = Database.open(tmp_path)
    np.testing.assert_allclose(db.state(1, "state"), np.array([1, 0, 0, 1j])/np.sqrt(2))
    assert db.sample(1, "state", [0, 1], shots=64, seed=2026) == draws
    with db.transaction("11"):
        assert db.execute("read")[0]["value"] == 20
    with pytest.raises(ValueError, match="Context"):
        db.execute("read")
    with pytest.raises(RuntimeError):
        with db.transaction():
            db.attach_counts(1, "discarded", 2, {0: 2})
            db.measure("replace", 1, "state", [0], seed=12)
            raise RuntimeError("rollback")
    assert db.outcome(1, "state") is None
    db.attach_counts(1, "shots", 2, {0: 1, 3: 3})
    bit = db.measure("replace", 1, "state", [0], seed=42)
    db.compact_into(tmp_path / "compact")
    db.close()
    subprocess.run(["cargo", "run", "--quiet", "--locked", "--example", "parity", "--",
                    str(tmp_path / "compact"), "verify", str(bit)], check=True)
    copy = Database.open(tmp_path / "compact")
    assert copy.observed_probability(1, "from_rust", 2) == 1.
    assert copy.outcome(1, "state") == bit
    copy.close()
    rust("verify", str(bit))
    db = Database.open(tmp_path)
    assert db.observed_probability(1, "from_rust", 2) == 1.
    db.close()
