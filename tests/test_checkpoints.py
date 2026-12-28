import numpy as np
import pytest
from yalqun import CheckpointStore, Database


def test_restart(tmp_path):
    data = np.array([0.6, 0.8j], dtype="<c16").tobytes()
    a = CheckpointStore(tmp_path).save("header", data, protected=True)
    store = CheckpointStore(tmp_path)
    b = store.save("child", data, parent=a)
    assert store.load(b)["state"] == data
    one = store.page(limit=1)[0]
    assert store.page((one["created_ns"], a))[0]["id"] == b
    with pytest.raises(ValueError):
        store.delete(a)
    store.protect(b)
    assert store.retain(0) == 0
    store.protect(b, False)
    assert store.retain(0) == 1
    assert store.load(a)["state"] == data
    assert store.usage()["count"] == 1
    (tmp_path / a / "header").write_bytes(b"broken")
    with pytest.raises(ValueError):
        store.load(a)


def test_unpublished(tmp_path):
    store = CheckpointStore(tmp_path, disk_bytes=1)
    with pytest.raises(ValueError):
        store.save("invalid", np.array([1, 0], dtype="<c16").tobytes())
    (tmp_path / ".writing-1").mkdir()
    assert store.page() == []
    with pytest.raises(ValueError):
        store.load("../")


def test_rank(tmp_path):
    with Database.open(tmp_path) as db:
        db.block_size(4)
        db.register(
            "table T{stored v:statevector<8>} query add(a:statevector<8>)=>T.insert(v:a) query all()=>T when true select @rid"
        )
        v = np.random.default_rng(23).normal(size=512).view(complex)
        v /= np.linalg.norm(v)
        for _ in range(3):
            db.execute_in("global", "add", a=v)
        assert db.history_page(1, "v") == db.history(1, "v")
        with pytest.raises(ValueError):
            db.rank_query("all", "v", 2)
        assert db.records_page(limit=2) == [1, 2]
        assert db.records_page(after=2) == [3]
        assert db.catalog_page("fields", 1)[0][0] == "v"
        assert len(db.catalog_page("queries", 1)) == 2
        for lowest in (False, True):
            out = db.top_k(
                1, "v", 9, lowest=lowest, mask=1, pattern=1, min_probability=0.001
            )
            p = abs(v) ** 2
            selected = [i for i in range(1, 256, 2) if p[i] >= 0.001]
            expected = sorted(selected, key=p.__getitem__, reverse=not lowest)[:9]
            assert [i for i, *_ in out["entries"]] == expected
            assert out["represented"] == pytest.approx(sum(p[expected]))
            assert out["block_reads"] == 64
        with pytest.raises(ValueError):
            db.top_k(1, "v", 0)
