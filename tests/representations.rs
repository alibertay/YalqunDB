use yalqun::{dense::Complex128 as C, quantum::Matrix, representation::*, *};
#[test]
fn capabilities() -> Result<()> {
    let m = [(0, 12), (3, 4)].into();
    let counts = State::Counts(2, &m);
    counts.validate()?;
    assert_eq!(counts.probability(3)?, 0.25);
    assert_eq!(counts.amplitude(1), Err(Error::Unsupported));
    let sparse = [(3, C::i())].into();
    let s = State::Sparse(2, &sparse);
    s.validate()?;
    assert_eq!(s.amplitude(3)?, C::i());
    let factors = [vec![0.0.into(), 1.0.into()], vec![1.0.into(), 0.0.into()]];
    let product = State::Product(&factors);
    product.validate()?;
    assert_eq!(product.probability(1)?, 1.);
    let mps = [[Matrix::zeros(1, 1), Matrix::identity(1, 1)]];
    let chain = State::Mps(&mps);
    chain.validate()?;
    assert_eq!(chain.probability(1)?, 1.);
    assert_eq!(State::ZStabilizer(&[true, false]).probability(1)?, 1.);
    assert_eq!(
        State::Distribution(&[0.2, 0.2]).validate(),
        Err(Error::Norm)
    );
    Ok(())
}
#[test]
fn blocks() -> Result<()> {
    use std::io::{Seek, SeekFrom, Write};
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    db.block_size(8)?;
    let src = include_str!("../examples/experiment.yql")
        .replace("<2>", "<10>")
        .replace("|00>", "|0000000000>");
    db.register(&src)?;
    let mut v = vec![C::default(); 1024];
    v[999] = C::i();
    db.execute(
        "save",
        &[
            ("state", Input::State(&v)),
            ("threshold", Input::Scalar(Value::Prob(0.2))),
        ],
    )?;
    drop(db);
    let mut db = Database::open(p.path())?;
    db.memory_budget(200);
    assert_eq!(db.state(1, "state", None), Err(Error::Budget));
    assert_eq!(db.amplitude(1, "state", 999)?, C::i());
    assert_eq!(db.stats().bytes_read, 132);
    assert_eq!(
        db.inspect(1, "state", &quantum::Operation::Norm)?,
        Value::Float(1.)
    );
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .open(p.path().join("state.seg"))?;
    f.seek(SeekFrom::Start(0))?;
    f.write_all(&[7])?;
    drop(f);
    assert_eq!(db.amplitude(1, "state", 0), Err(Error::Corrupt));
    Ok(())
}

#[test]
fn observation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    db.register("table T{stored a:i64}query new(a:i64)=>T.insert(a:a)")?;
    db.execute("new", &[("a", Input::Scalar(Value::Int(1)))])?;
    let counts = Observation {
        data: Payload::Counts(2, [(1, 3), (2, 1)].into()),
        truncation: None,
    };
    db.begin()?;
    db.attach(1, "rolled", counts.clone())?;
    db.rollback()?;
    db.attach(1, "counts", counts)?;
    db.attach(
        1,
        "complex64",
        Observation {
            data: Payload::Single(vec![0f32.into(), num_complex::Complex32::i()]),
            truncation: None,
        },
    )?;
    drop(db);
    let db = Database::open(dir.path())?;
    assert!(db.observation(1, "rolled", Scope::Auto).is_err());
    let c = db.observation(1, "counts", Scope::Auto)?;
    assert_eq!(c.probability(1)?, 0.75);
    assert_eq!(c.amplitude(1), Err(Error::Unsupported));
    assert_eq!(
        db.observation(1, "complex64", Scope::Auto)?
            .metadata()
            .precision,
        Precision::Complex64
    );
    Ok(())
}
