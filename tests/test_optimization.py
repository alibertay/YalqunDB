import numpy as np
from yalqun import Database


def test_numpy_optimized_and_reference(tmp_path):
    db = Database.open(tmp_path)
    db.register("""table T{stored v:statevector<2>}
      query add(a:statevector<2>)=>T.insert(v:a)
      query set(i:rid,a:statevector<2>)=>T(i).update(v:a)
      query same()=>T when probability(v,|00>)>=0.25 and probability(v,|00>)>0.25
      query cross()=>T when probability(v,|00>)>=0.25 and probability(v,q[1],basis:X,result:+)>0.8
      query chain()=>T when probability(v,|01>)>0.35 and probability(v,|00>)>0.35 and probability(v,|10>)>0.31
      query phase()=>T when probability(v,q[1],basis:Y,result:+)>0.5""")
    rng = np.random.default_rng(20261222)
    v = np.array([[1,1,1,1],[1,1,-1,-1],[1,1,1j,1j],[1,0,0,1]], complex)
    v = np.vstack([v,rng.normal(size=(128,4))+1j*rng.normal(size=(128,4))])
    v /= np.linalg.norm(v,axis=1)[:,None]
    with db.transaction():
        for row in v:
            db.execute("add",a=row)
    for version in range(2):
        if version:
            v[0] = v[1]
            db.execute("set",i=1,a=v[0])
        p = np.abs(v)**2
        x = np.sum(np.abs(v[:,:2]+v[:,2:])**2,axis=1)/2
        y = np.sum(np.abs(v[:,:2]-1j*v[:,2:])**2,axis=1)/2
        if not version:
            np.testing.assert_array_equal(p[:2],np.full((2,4),.25))
            np.testing.assert_allclose(x[:2],[1,0])
            np.testing.assert_allclose(y[2],1)
        for reference in (False,True):
            db.reference_mode(reference)
            db.force_scan(reference)
            db.configure_cache(0 if reference else 8192)
            for name,mask in dict(same=p[:,0]>.25,cross=(p[:,0]>=.25)&(x>.8),
                                  chain=(p[:,1]>.35)&(p[:,0]>.35)&(p[:,2]>.31),
                                  phase=y>.5).items():
                expected = [{"@rid":int(i)+1} for i in np.flatnonzero(mask)]
                assert db.execute(name) == expected
    db.close()
