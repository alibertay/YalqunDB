"""Offline pilot for externally supplied NumPy vectors. No callbacks or circuits."""
import argparse
import csv
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from yalqun import Database


def pilot(path, destination, thresholds, qubit):
    vector = np.load(path, allow_pickle=False, mmap_mode="r")
    if (not isinstance(vector, np.ndarray) or vector.dtype not in (np.complex64,np.complex128)
            or vector.ndim != 1 or not 2 <= vector.size <= 2**20
            or vector.size & (vector.size-1)):
        raise ValueError("Expected 1 to 20 qubits as a one-dimensional complex64 or complex128 vector")
    bits = vector.size.bit_length()-1
    if not 0 <= qubit < bits or not thresholds or not all(0<=t<=1 for t in thresholds):
        raise ValueError("Invalid qubit or probability threshold")
    v = np.asarray(vector,dtype=np.complex128)
    norm = float(np.linalg.norm(v))
    if not np.isfinite(norm) or abs(norm-1) > (1e-6 if vector.dtype==np.complex64 else 1e-12):
        raise ValueError("Invalid norm")
    # Record the correction explicitly. Never overwrite the source.
    v = v/norm
    halves = np.moveaxis(v.reshape((2,)*bits),bits-1-qubit,0).reshape(2,-1)
    refs = {"X":np.linalg.norm((halves[0]+halves[1])/np.sqrt(2))**2,
            "Y":np.linalg.norm((halves[0]-1j*halves[1])/np.sqrt(2))**2}
    base = f"""table T{{stored v:statevector<{bits}> stored t:probability}}
        query add(a:statevector<{bits}>,p:probability)=>T.insert(v:a,t:p)
        query update(i:rid,p:probability)=>T(i).update(t:p)"""
    queries = "".join(f" query test{b}()=>T when probability(v,q[{qubit}],basis:{b},result:+)>t select @rid"
                      for b in refs)
    rows = []
    with TemporaryDirectory() as root:
        db = Database.open(root)
        try:
            db.register(base)
            rid = db.execute("add",a=v,p=thresholds[0])
            db.close()
            db = Database.open(root)
            db.register(base+queries)
            for i,t in enumerate(thresholds):
                if i:
                    db.execute("update",i=rid,p=t)
                for b,expected in refs.items():
                    result,info = db.profile("test"+b)
                    actual = db.probability(rid,"v",[qubit],b,0)
                    if abs(expected-actual)>1e-11 or result!=([{"@rid":rid}] if actual>t else []):
                        raise ValueError("Reference or filter mismatch")
                    if i and info["state_reads"]:
                        raise ValueError("State read after threshold change")
                    close = abs(expected-t)<=1e-11
                    if not close and bool(result)!=bool(expected>t):
                        raise ValueError("NumPy threshold mismatch")
                    rows.append(dict(bits=bits,qubit=qubit,dtype=str(vector.dtype),input_norm=norm,
                                     threshold=t,basis=b,reference=expected,actual=actual,
                                     selected=bool(result),near_boundary=close,blocks=info["state_reads"]))
            db.close()
            db=Database.open(root)
            for b in refs:
                if bool(db.execute("test"+b))!=next(x["selected"] for x in reversed(rows) if x["basis"]==b):
                    raise ValueError("Reopen mismatch")
        finally:
            db.close()
    with Path(destination).open("x",newline="",encoding="utf-8") as f:
        writer=csv.DictWriter(f,fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input",type=Path)
    parser.add_argument("output",type=Path)
    parser.add_argument("--qubit",type=int,default=0)
    parser.add_argument("--thresholds",nargs="+",type=float,default=[.4,.7])
    args=parser.parse_args()
    pilot(args.input,args.output,args.thresholds,args.qubit)
