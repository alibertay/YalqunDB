from bell_store import experiment

with experiment() as (db, rid):
    for scope in ("00", "11"):
        print(scope, db.execute_in(scope, "read"))
