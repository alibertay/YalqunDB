from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from yalqun import Database

with TemporaryDirectory() as folder, Database.open(Path(folder) / "cache") as db:
    db.register("""
    table T {
        stored state:statevector<2>
        virtual p:probability=fn(new)=>probability(new.state,|11>)
    }
    query add(v:statevector<2>)=>T.insert(state:v)
    @index(none) query lookup()=>T when p>0.1 select @rid,p
    """)
    db.configure_cache(128)
    db.execute("add", v=np.full(4, 0.5, complex))
    first, cold = db.profile("lookup")
    second, warm = db.profile("lookup")
    assert first == second and warm["state_reads"] == 0
    print(cold["cache_misses"], warm["cache_hits"])
