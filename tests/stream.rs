use yalqun::{dense::Complex128 as C, quantum::*, *};
const SRC:&str="table T{stored v:statevector<4>} query add(a:statevector<4>)=>T.insert(v:a) query all()=>T when true";
#[test]
fn stream_matches_dense() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut db = Database::open(tmp.path())?;
    db.block_size(4)?;
    db.register(SRC)?;
    let mut v: Vec<_> = (0..16)
        .map(|i| C::new((i as f64).cos(), (i as f64 + 0.5).sin()))
        .collect();
    let norm = norm(&v);
    for z in &mut v {
        *z /= norm;
    }
    db.memory_budget(136);
    db.insert_stream(Scope::Global, "add", v.iter().copied())?;
    assert_eq!(db.state(1, "v", None), Err(Error::Budget));
    for q in 0..4 {
        for b in [
            Basis::X,
            Basis::Y,
            Basis::Z,
            Basis::Custom(Basis::Y.columns()?),
        ] {
            for result in 0..2 {
                let op = Operation::Marginal(vec![q], b, result);
                let Value::Prob(x) = db.inspect(1, "v", &op)? else {
                    panic!()
                };
                let Value::Prob(y) = op.evaluate(&v)? else {
                    panic!()
                };
                assert!((x - y).abs() < 1e-12);
            }
        }
        for p in [Pauli::X, Pauli::Y, Pauli::Z, Pauli::I] {
            let op = Operation::Moment(
                Observable::Sum(vec![
                    (0.7, vec![(q, p), ((q + 1) % 4, Pauli::Y)]),
                    (-1.1, vec![(q, Pauli::Z)]),
                ]),
                false,
            );
            let Value::Float(x) = db.inspect(1, "v", &op)? else {
                panic!()
            };
            let Value::Float(y) = op.evaluate(&v)? else {
                panic!()
            };
            assert!((x - y).abs() < 1e-12);
        }
    }
    Ok(())
}
#[test]
fn rejected_stream_never_visible() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut db = Database::open(tmp.path())?;
    db.register(SRC)?;
    let wal = db.stats().wal_bytes;
    for (n, z, err) in [
        (15, 0., Error::Dimension),
        (17, 0., Error::Dimension),
        (16, 0., Error::Norm),
        (16, f64::NAN, Error::NonFinite),
    ] {
        assert_eq!(
            db.insert_stream(Scope::Global, "add", vec![C::from(z); n]),
            Err(err)
        );
    }
    db.memory_budget(12);
    assert_eq!(
        db.insert_stream(Scope::Global, "add", [C::from(0.25); 16]),
        Err(Error::Budget)
    );
    assert_eq!(db.stats().wal_bytes, wal);
    drop(db);
    assert_eq!(
        Database::open(tmp.path())?.execute("all", &[])?,
        Output::Rows(vec![])
    );
    Ok(())
}

#[test]
fn external_hermitian_stream() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut db = Database::open(tmp.path())?;
    db.block_size(4)?;
    db.register(SRC)?;
    let v: Vec<_> = (0..16).map(|i| C::from_polar(0.25, i as f64)).collect();
    db.insert_stream(Scope::Global, "add", v.iter().copied())?;
    db.memory_budget(136);
    let mut matrix = Matrix::zeros(16, 16);
    let mut entries = Vec::new();
    for i in 0..16 {
        for j in 0..=i {
            let z = C::new((i + j) as f64 / 13., (i - j) as f64 / 17.);
            matrix[(i, j)] = z;
            matrix[(j, i)] = z.conj();
            entries.push(Ok((i as u64, j as u64, z)));
        }
    }
    let expected = Observable::Hermitian(matrix).expectation(&v)?;
    assert!((db.expectation_hermitian_stream(1, "v", 16, entries)? - expected).abs() < 1e-12);
    let before = db.stats().state_reads;
    let one = (15, 15, C::from(2.));
    let p = db.expectation_hermitian_stream(1, "v", 16, [Ok(one)])?;
    assert!((p - 0.125).abs() < 1e-12);
    assert_eq!(db.stats().state_reads - before, 1);
    let mut run = |entries: Vec<_>| db.expectation_hermitian_stream(1, "v", 16, entries);
    assert_eq!(run(vec![Ok(one), Ok(one)]), Err(Error::Dimension));
    assert_eq!(run(vec![Ok((0, 1, C::i()))]), Err(Error::Dimension));
    assert_eq!(run(vec![Ok((1, 1, C::i()))]), Err(Error::NonHermitian));
    assert_eq!(
        run(vec![Ok((1, 0, C::from(f64::NAN)))]),
        Err(Error::NonFinite)
    );
    assert_eq!(
        run(vec![Ok(one), Err(Error::Io("stream".into()))]),
        Err(Error::Io("stream".into()))
    );
    db.memory_budget(68);
    assert_eq!(
        db.expectation_hermitian_stream(1, "v", 16, [Ok((15, 0, C::i()))]),
        Err(Error::Budget)
    );
    assert_eq!(
        db.expectation_hermitian_stream(1, "v", 8, [Ok(one)]),
        Err(Error::Dimension)
    );
    Ok(())
}
