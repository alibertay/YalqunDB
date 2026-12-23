from bell_store import experiment

with experiment() as (db, rid):
    p = db.probability(rid, "state", [0], "Z", 1)
    assert abs(p - 0.5) < 1e-12
    print(p)
