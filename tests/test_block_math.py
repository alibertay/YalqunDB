import numpy as np
import pytest
from yalqun import Database


def test_streamed_operators_and_projections(tmp_path):
    rng = np.random.default_rng(20261222)
    v = rng.normal(size=32) + 1j*rng.normal(size=32)
    v /= np.linalg.norm(v)
    db = Database.open(tmp_path / "data")
    db.block_size(4)
    db.register("table T{stored v:statevector<5>} query add(a:statevector<5>)=>T.insert(v:a)")
    db.execute("add", a=v)
    db.memory_budget(132)
    with pytest.raises(ValueError, match="Budget"):
        db.state(1,"v")
    raw = rng.normal(size=(32,32))+1j*rng.normal(size=(32,32))
    h = (raw+raw.T.conj())/2
    mean = np.vdot(v,h@v).real
    variance = np.linalg.norm(h@v - mean*v)**2
    for matrix in [h, np.asfortranarray(h)]:
        assert db.hermitian(1,"v",matrix,False) == pytest.approx(mean, abs=1e-12)
        assert db.hermitian(1,"v",matrix,True) == pytest.approx(variance, abs=1e-12)
    rows, cols = np.tril_indices(32)
    for name, a in zip(["row","col","value"],[rows.astype("uint64"),cols.astype("uint64"),h[rows,cols]]):
        np.save(tmp_path/name, a, allow_pickle=False)
    r,c,z = [np.load(tmp_path/(n+".npy"), mmap_mode="r",allow_pickle=False) for n in ["row","col","value"]]
    # Two distinct input blocks include two checksums. A scratch block has none.
    with pytest.raises(ValueError, match="Budget"):
        db.expectation_hermitian_stream(1,"v",32,r,c,z)
    db.memory_budget(136)
    assert db.expectation_hermitian_stream(1,"v",32,r,c,z) == pytest.approx(mean,abs=1e-12)
    with pytest.raises(ValueError, match="Dimension"):
        db.expectation_hermitian_stream(1,"v",32,r,c,z[:-1])
    with pytest.raises(ValueError, match="NonHermitian"):
        db.expectation_hermitian_stream(1,"v",32,r[:1],c[:1],np.array([1j]))
    axes = [4,0,2]
    u = np.array([[1,1],[1j,-1j]])/np.sqrt(2)
    for k in range(8):
        ket = np.kron(np.kron(u[:,k>>2],u[:,(k>>1)&1]),u[:,k&1])
        # C-order tensor axes run high to low. First selected axis is result bit zero.
        lanes = v.reshape((2,)*5).transpose(2,4,0,1,3).reshape(8,4)
        expected = np.linalg.norm(ket.conj()@lanes)**2
        assert db.probability(1,"v",axes,"Y",k)==pytest.approx(expected,abs=1e-12)
    db.close()
