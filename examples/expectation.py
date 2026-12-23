from bell_store import experiment

with experiment() as (db, rid):
    value = db.expected_value("read", rid, "state", "value")
    assert abs(value - 15) < 1e-12
    print(value)
