import json
from pathlib import Path
import pytest
from yalqun import Database


@pytest.mark.parametrize("file", sorted(Path(__file__).parent.joinpath("fixtures").glob("phase*.json")))
def test_shared(tmp_path, file):
    f = json.loads(file.read_text())
    for key in ("state.seg", "delta.wal", "yalqun.manifest"):
        if key in f["files"]:
            (tmp_path / key).write_bytes(bytes(f["files"][key]))
    db = Database.open(tmp_path)
    try:
        assert db.version() == f["schema_version"]
        assert f["index"] == int(f["label"], 2) == 1
        assert [int(x) for x in f["label"][::-1]] == [f["q0"], f["q1"]] == [1, 0]
        assert db.amplitude(1, "v", 1) == complex(*f["amplitude"]) == 1j
        assert db.execute("one") == [{"@rid": rid} for rid in f["hits"]] == [{"@rid": 1}]
        assert db.execute("two") == []
    finally:
        db.close()
