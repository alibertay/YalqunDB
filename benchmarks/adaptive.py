"""Fixed frequency versus measured admission. Reads and combined times reported separately."""
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter_ns, process_time_ns
import json
import numpy as np
from yalqun import Database
from environment import capture

SCHEMA="""table T{stored v:statevector<8>
 adaptive a:probability=fn(new)=>probability(new.v,q[7],basis:X,result:+)}
 query add(z:statevector<8>)=>T.insert(v:z)
 query set(i:rid,z:statevector<8>)=>T(i).update(v:z)
 query read()=>T when true select @rid,a"""
N=16
RUNS=60
SEED=20261222


def run(path, policy, churn, values):
    db=Database.open(path)
    db.register(SCHEMA)
    for v in values[0]:
        db.execute("add",z=v)
    db.configure_cache(256, admission=2)
    db.configure_adaptive(policy,65536)
    times=[]
    combined=[]
    cpu=0
    for i in range(RUNS):
        batch=values[i+1 if churn else 0]
        started=process_time_ns()
        begin=perf_counter_ns()
        if churn:
            with db.transaction():
                for rid,v in enumerate(batch,1):
                    db.execute("set",i=rid,z=v)
        start=perf_counter_ns()
        rows=db.execute("read")
        end=perf_counter_ns()
        cpu+=process_time_ns()-started
        times.append(end-start)
        combined.append(end-begin)
        assert [r["@rid"] for r in rows]==list(range(1,N+1))
        reference=np.sum(np.abs(batch[:,:128]+batch[:,128:])**2,axis=1)/2
        np.testing.assert_allclose([r["a"] for r in rows],reference,atol=1e-12,rtol=0)
    stats=db.stats()
    _,profile=db.profile("read")
    db.close()
    return dict(policy=policy, churn=churn,query_ns=times,combined_ns=combined,cpu_ns=cpu,
                p50_ns=float(np.median(times)), combined_p50_ns=float(np.median(combined)),
                stats=stats,post_run_profile=profile)


if __name__=="__main__":
    rng=np.random.default_rng(SEED)
    shape=(RUNS+1,N,256)
    values=rng.normal(size=shape)+1j*rng.normal(size=shape)
    values/=np.linalg.norm(values,axis=2,keepdims=True)
    rows=[]
    for iteration in range(3):
        for churn in [False,True]:
            pair=[]
            for policy in (["fixed","cost"] if iteration%2==0 else ["cost","fixed"]):
                with TemporaryDirectory() as d:
                    pair.append(run(d,policy,churn,values))
            assert pair[0]["stats"]["wal_bytes"]==pair[1]["stats"]["wal_bytes"]
            rows.extend(pair)
    raw=Path("benchmarks/raw")
    raw.mkdir(exist_ok=True,parents=True)
    (raw/"adaptive.json").write_text(json.dumps(dict(environment=capture("release",SEED),rows=rows),indent=2))
    for churn in [False,True]:
        for policy in ["fixed","cost"]:
            samples=[x for x in rows if x["churn"]==churn and x["policy"]==policy]
            print(churn,policy,np.median([x["query_ns"] for x in samples]),
                  np.median([x["combined_ns"] for x in samples]),samples[0]["stats"]["adaptive_hits"])
