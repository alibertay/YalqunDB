from bell_store import experiment

with experiment() as (db, rid):
    import numpy as np

    second = db.execute_in("global", "add", v=np.array([1, 0, 0, 0], complex))
    for row in (rid, second):
        print(row, db.probability(row, "state", [0], "Z", 1))
