import numpy as np
import pytest
from yalqun import Database, Observation, condition_source, function_source


def test_columns(tmp_path):
    db = Database.open(tmp_path)
    src = function_source("def key(x:probability) -> probability: return x")
    src += condition_source("def keep(x:probability) -> bool: return (x > 0.0 and x <= 0.5) or x == 1")
    db.register(src + """
    table T{stored data:observation<2>
        virtual p:probability=fn(new)=>key(probability(new.data,|11>))}
    query add(v:observation<2>)=>T.insert(data:v)
    query read()=>T when keep(p) select @rid,p
    query replace(i:rid,v:observation<2>)=>T(i).update(data:v)
    """)
    values = [
        Observation.counts(2, {0: 1, 3: 1}),
        Observation.sparse(2, {3: (0., 1.)}),
        Observation.distribution([.5, 0., 0., .5]),
        Observation.single(np.array([1, 0, 0, 1], np.complex64) / np.float32(np.sqrt(2))),
        Observation.stabilizer([(3, 0, False), (0, 3, False)]),
        Observation.density(np.diag([.5, 0., 0., .5]).astype(complex)),
    ]
    for v in values:
        db.execute("add", v=v)
    assert len(db.execute("read")) == 6
    assert values[5].purity() == pytest.approx(.5)
    assert values[5].entropy() == pytest.approx(1.)
    assert values[5].fidelity(values[5]) == pytest.approx(1.)
    with pytest.raises(ValueError, match="Unsupported"):
        db.amplitude(1, "data", 0)
    with pytest.raises(ValueError, match="Unsupported"):
        db.sample(1, "data", [0], basis="X")
    with db.transaction("01"):
        db.execute("replace", i=1, v=values[1])
        assert db.observation_field(1, "data").probability(3) == 1
    db.close()
    db = Database.open(tmp_path)
    assert db.observation_field(1, "data").probability(3) == .5
    assert db.observation_field(4, "data").precision() == "Complex64"
    assert set(db.sample(1, "data", [0, 1], shots=100, seed=5)) == {0, 3}
    assert db.existence_probability(1, "data") == pytest.approx(1)
    db.close()
    with pytest.raises(ValueError, match="Unsupported"):
        function_source("def f(x:f64) -> f64: return abs(x)")


def test_math_and_joint(tmp_path):
    db = Database.open(tmp_path)
    db.register_file("examples/bell.yql")
    a = np.array([1., 0., 0., 1.], complex) / np.sqrt(2.)
    b = np.array([1., 1j, -1., 1j], complex) / 2.
    for v in (a, b):
        db.execute_in("global", "add", v=v)
    z = np.diag([1., -1.]).astype(complex)
    zz = np.kron(z, z)
    assert db.inner_product(1, 2, "state") == pytest.approx(np.vdot(a, b))
    assert db.hermitian(1, "state", zz, False) == pytest.approx(np.vdot(a, zz @ a))
    assert db.correlation(1, "state", [(1., [(0, "Z")])], [(1., [(1, "Z")])]) == pytest.approx(1.)
    assert db.norm(1, "state") == pytest.approx(1.)
    assert db.shannon(1, "state") == pytest.approx(1.)
    for i, v in enumerate((a, b), 1):
        w = v.reshape(2, 2)
        np.testing.assert_allclose(db.partial_trace(i, "state", [1]), w @ w.conj().T, atol=1e-14)
        np.testing.assert_allclose(db.partial_trace(i, "state", [0]), w.T @ w.conj(), atol=1e-14)
    y = np.array([[1, 1], [1j, -1j]], complex) / np.sqrt(2)
    assert db.probability(2, "state", [0], y, 0) == pytest.approx(np.linalg.norm(b.reshape(2,2) @ y[:,0].conj())**2)
    with pytest.raises(ValueError, match="InvalidBasis"):
        db.probability(2, "state", [1], np.ones((2, 2), complex), 0)
    rows = db.sample_rows("read", 1, "state", 200, 123)
    assert rows == db.sample_rows("read", 1, "state", 200, 123)
    assert {label for label, row in rows} == {"00", "11"}
    assert all(row["value"] == row["other"] for _, row in rows)
    db.close()


def test_sample_context(tmp_path):
    from pathlib import Path
    db = Database.open(tmp_path)
    db.register(Path("examples/bell.yql").read_text() + """
      query draw(src:rid,s:i64)=>R when sample(src,state,s) select value,other
    """)
    v = np.array([1, 0, 0, 1], complex) / np.sqrt(2.)
    db.execute_in("global", "add", v=v)
    for seed in range(20):
        with db.sampled_transaction(1, "state", seed) as label:
            assert label in {"00", "11"}
            x = db.execute("read")[0]["value"]
        result, profile = db.profile("draw", src=1, s=seed)
        assert result == [{"value": x, "other": x}]
        assert profile["wal_bytes"] == 0
    with pytest.raises(ValueError, match="Context"):
        db.execute("read")
    db.close()


def test_framework_inputs(tmp_path):
    from yalqun import from_cirq, from_pennylane
    cirq = pytest.importorskip("cirq")
    qml = pytest.importorskip("pennylane")
    a = np.array([0, 1j, 0, 0], complex)
    db = Database.open(tmp_path)
    db.register_file("examples/experiment.yql")
    for v in [from_cirq(cirq.to_valid_state_vector(a, num_qubits=2, dtype=np.complex128)),
              from_pennylane(qml.numpy.array(a, requires_grad=False))]:
        rid = db.execute("save", state=v, threshold=0.1)
        assert db.probability(rid, "state", [1, 0], "Z", 1) == 1.
        np.testing.assert_equal(db.state(rid, "state"), [0, 0, 1j, 0])
    db.close()


def test_conditional_distribution(tmp_path):
    db = Database.open(tmp_path)
    db.register("""table T {stored v:statevector<2>
      conditional x:f64 {when |00> =>-0.0 when |01> =>0.0 when q[1]==1=>-2.5}
      conditional y:bool {when q[0]==0=>false when q[0]==1=>true}}
      query add(a:statevector<2>)=>T.insert(v:a)
      query read()=>T when true select x,y""")
    db.execute_in("global", "add", a=np.full(4, .5, complex))
    assert db.distribution("read", 1, "v", "x") == {-2.5: .5, 0.: .5}
    assert db.distribution("read", 1, "v", "y") == {False: .5, True: .5}
    assert db.expected_value("read", 1, "v", "x") == -1.25
    assert db.expected_value("read", 1, "v", "y") == .5
    db.close()


def test_tensor_metadata(tmp_path):
    a = 1/np.sqrt(2)
    l = np.array([[a, 0]], complex)
    r = np.array([[1, 0]], complex)
    chain = Observation.mps([(l, l[:, ::-1]), (r.T, r[:, ::-1].T)], (.01, 2))
    network = Observation.network([([0], np.array([a, 0, 0, a], complex)),
                                   ([0], np.array([1, 0, 0, 1], complex))])
    values = [chain.with_estimates({0: .02, 3: .03}), network,
              Observation.product([l.ravel()/a, r.ravel()]),
              Observation.z_stabilizer([False, True])]
    with pytest.raises(ValueError, match="Probability"):
        chain.with_estimates({0: np.nan})
    with pytest.raises(ValueError, match="Dimension"):
        chain.with_estimates({4: .1})
    db = Database.open(tmp_path)
    db.register("""table T{stored x:observation<2>} query add(a:observation<2>)=>T.insert(x:a)
        query bell()=>T when probability(x,|11>)>0.4""")
    for v in values:
        db.execute("add", a=v)
    db.close()
    db = Database.open(tmp_path)
    assert db.execute("bell") == [{"@rid": 1}, {"@rid": 2}]
    for i, original in enumerate(values, 1):
        obj = db.observation_field(i, "x")
        assert obj.metadata() == original.metadata()
        assert obj.entropy() == 0.
        assert obj.purity() == 1.
    assert db.observation_field(1, "x").metadata()["reported_z_errors"] == {0:.02, 3:.03}
    assert db.observation_field(1, "x").metadata()["truncation"] == (.01, 2)
    assert "Amplitude" not in db.observation_field(4, "x").metadata()["capabilities"]
    db.close()
    import subprocess
    subprocess.run(["cargo", "run", "--quiet", "--locked", "--example", "parity", "--",
                    str(tmp_path), "metadata"], check=True)
