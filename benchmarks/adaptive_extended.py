"""Paired fixed and cost admission with stable, rotating and constantly changing inputs."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter_ns, process_time_ns

import numpy as np
from yalqun import Database
from environment import capture

SEED = 20261222
N, WIDTH, ROUNDS = 256, 1024, 16
SCHEMA = """table T{stored v:statevector<10>
 adaptive a:probability=fn(new)=>probability(new.v,q[9],basis:X,result:+)}
 query add(z:statevector<10>)=>T.insert(v:z)
 query set(i:rid,z:statevector<10>)=>T(i).update(v:z)
 query read()=>T when true select @rid,a"""


def trial(folder, policy, count, budget):
    rng = np.random.default_rng(SEED)
    def states(n):
        z = rng.normal(size=(n,WIDTH)) + 1j*rng.normal(size=(n,WIDTH))
        return z/np.linalg.norm(z,axis=1,keepdims=True)

    v = states(N)
    db = Database.open(folder)
    db.register(SCHEMA)
    with db.transaction():
        for z in v:
            db.execute("add",z=z)
    db.configure_cache(1024,admission=2)
    db.configure_adaptive(policy,budget)
    times, group, cpu = [], [], []
    for i in range(ROUNDS):
        ids = (np.arange(count) + i*count) % N
        v[ids] = states(count)
        c0 = process_time_ns()
        t0 = perf_counter_ns()
        if count:
            with db.transaction():
                for j in ids:
                    db.execute("set",i=int(j)+1,z=v[j])
        t1 = perf_counter_ns()
        rows = db.execute("read")
        t2 = perf_counter_ns()
        cpu.append(process_time_ns()-c0)
        times.append(t2-t1)
        group.append(t2-t0)
        assert [r["@rid"] for r in rows] == list(range(1,N+1))
        ref = np.sum(abs(v[:,:WIDTH//2] + v[:,WIDTH//2:])**2, axis=1)/2
        np.testing.assert_allclose([r["a"] for r in rows],ref,rtol=0,atol=1e-12)
    stats = db.stats()
    profile = db.profile("read")[1]["adaptive"]
    assert profile["charged"] <= budget
    db.close()
    return dict(policy=policy,changed=count,budget=budget,read_ns=times,group_ns=group,
                cpu_ns=cpu,stats=stats,post_run=profile)


def main():
    out = Path("benchmarks/raw/followup")
    out.mkdir(exist_ok=True,parents=True)
    result = dict(environment=capture("release",SEED),records=N,rounds=ROUNDS,
                  logical_bytes=N*WIDTH*16,runs=[])
    for iteration in range(4):
        for count,budget in [(0,524288),(N//8,524288),(N,524288),(0,8192)]:
            order = ["fixed","cost"] if iteration%2==0 else ["cost","fixed"]
            pair = []
            for policy in order:
                with TemporaryDirectory(dir=out) as d:
                    r = trial(d,policy,count,budget)
                    pair.append(dict(r,iteration=iteration))
            for k in ("wal_bytes","state_reads"):
                assert pair[0]["stats"][k] == pair[1]["stats"][k]
            result["runs"].extend(pair)
            print(iteration,count,budget,[(r["policy"],np.median(r["read_ns"]),r["stats"]["adaptive_hits"]) for r in pair],flush=True)
            (out/"adaptive-extended.json").write_text(json.dumps(result,indent=2))


if __name__=="__main__":
    main()
