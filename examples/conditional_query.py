from bell_store import experiment

with experiment() as (db, rid):
    with db.transaction("11"):
        assert db.execute("read")[0]["value"] == 20
