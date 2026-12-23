from bell_store import experiment

with experiment() as (db, rid):
    print(rid, db.amplitude(rid, "state", 3))
