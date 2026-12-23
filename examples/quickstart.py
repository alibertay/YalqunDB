from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from yalqun import Database

schema = """table R {
   stored state: statevector<2>
   stored conditional value: i64 {
       when q[0] == 0 => 10
       when q[0] == 1 => 20
   }
   virtual conditional other: i64 explicit {
       when |00> => 10
       when |01> => 10
       when |10> => 20
       when |11> => 20
   }
}
query add(v:statevector<2>) => R.insert(state:v)
query replace(id:rid,v:statevector<2>) => R(id).update(state:v)
query read() => R when true select @rid,value,other
query remove(id:rid) => R(id).delete()
"""
with TemporaryDirectory() as folder:
    with Database.open(Path(folder) / "experiment.ydb") as db:
        db.register(schema)
        vector = np.array([1, 0, 0, 1], dtype=np.complex128) / np.sqrt(2)
        rid = db.execute_in("global", "add", v=vector)
        mean = db.expected_value("read", rid, "state", "value")
        assert np.isclose(mean, 15)
        print(mean)
