use yalqun::{dense::Complex128 as C, representation::*, vm::Row, *};
fn obs(data: Payload) -> Observation {
    Observation {
        data,
        truncation: None,
    }
}
#[test]
fn correlated_structures() -> Result<()> {
    let a = C::from(std::f64::consts::FRAC_1_SQRT_2);
    let z = C::default();
    let one = C::from(1.);
    let g = |x, z, negative| Generator { x, z, negative };
    let bell = obs(Payload::Stabilizer(vec![g(3, 0, false), g(3, 3, true)]));
    let network = obs(Payload::Network(vec![
        Tensor {
            bonds: vec![0],
            entries: vec![a, z, z, a],
        },
        Tensor {
            bonds: vec![0],
            entries: vec![one, z, z, one],
        },
    ]));
    for state in [bell, network] {
        state.validate()?;
        for i in 0..4 {
            let expected = if i == 0 || i == 3 { 0.5 } else { 0. };
            assert!((state.probability(i)? - expected).abs() < 1e-12);
        }
    }
    let ghz = obs(Payload::Stabilizer(vec![
        g(7, 0, false),
        g(0, 3, false),
        g(0, 6, false),
    ]));
    ghz.validate()?;
    for i in 0..8 {
        assert_eq!(ghz.probability(i)?, if i == 0 || i == 7 { 0.5 } else { 0. });
    }
    assert_eq!(
        State::Stabilizer(&[g(1, 0, false), g(0, 1, false)]).validate(),
        Err(Error::Type)
    );
    assert_eq!(
        State::Stabilizer(&[g(1, 0, false); 2]).validate(),
        Err(Error::Dimension)
    );
    assert_eq!(
        State::Network(&[Tensor {
            bonds: vec![1],
            entries: vec![one, z, z, z]
        }])
        .validate(),
        Err(Error::Dimension)
    );
    Ok(())
}
#[test]
fn typed_observations() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register("table T{stored data:observation<2> stored p:probability=fn(new)=>probability(new.data,|11>) adaptive q:probability=fn(new)=>probability(new.data,|01>)}
 query add(v:observation<2>)=>T.insert(data:v)
 query set(i:rid,v:observation<2>)=>T(i).update(data:v)
 query get(min:probability)=>T when p>=min select p,q")?;
    let c = obs(Payload::Counts(2, [(1, 3), (3, 1)].into()));
    let s = obs(Payload::Sparse(2, [(3, C::i())].into()));
    let args = [("min", Input::Scalar(Value::Prob(0.2)))];
    let set = [
        ("i", Input::Scalar(Value::Rid(1))),
        ("v", Input::Observation(&s)),
    ];
    db.execute("add", &[("v", Input::Observation(&c))])?;
    let expected = |p| {
        Output::Rows(vec![Row::from([
            ("p".into(), Value::Prob(p)),
            ("q".into(), Value::Prob(1. - p)),
        ])])
    };
    assert_eq!(db.execute("get", &args)?, expected(0.25));
    db.begin()?;
    db.execute("set", &set)?;
    assert_eq!(db.execute("get", &args)?, expected(1.));
    db.rollback()?;
    assert_eq!(db.execute("get", &args)?, expected(0.25));
    let at = Scope::At(Context::basis("01")?);
    db.execute_in(at, "set", &set)?;
    drop(db);
    let mut db = Database::open(d.path())?;
    assert_eq!(db.execute_in(at, "get", &args)?, expected(1.));
    assert_eq!(db.execute("get", &args)?, expected(0.25));
    assert_eq!(
        db.observation_field(1, "data", Scope::Global)?.amplitude(1),
        Err(Error::Unsupported)
    );
    assert_eq!(db.observation_field(1, "data", at)?.amplitude(3)?, C::i());
    Ok(())
}

#[test]
fn mixed_entropy_is_not_shannon() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register("table T{stored v:observation<1> virtual h:f64=fn(new)=>shannon(new.v) virtual s:f64=fn(new)=>entropy(new.v) virtual p:f64=fn(new)=>purity(new.v)}
 query save(a:observation<1>)=>T.insert(v:a) query read()=>T when true select h,s,p")?;
    let v = obs(Payload::Mixed(quantum::Density::new(
        quantum::Matrix::from_element(2, 2, C::from(0.5)),
        1e-12,
    )?));
    db.execute("save", &[("a", Input::Observation(&v))])?;
    let Output::Rows(r) = db.execute("read", &[])? else {
        panic!()
    };
    for (k, expected) in [("h", 1.), ("s", 0.), ("p", 1.)] {
        let Value::Float(x) = r[0][k] else { panic!() };
        assert!((x - expected).abs() < 1e-12);
    }
    let counts = obs(Payload::Counts(1, [(1, 1)].into()));
    db.execute("save", &[("a", Input::Observation(&counts))])?;
    assert_eq!(db.execute("read", &[]), Err(Error::Unsupported));
    Ok(())
}

#[test]
fn rejected_payload_does_not_seed_next_write() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register("table T {stored v:observation<1> stored a:probability=fn(new)=>probability(new.v,|1>) stored b:f64=fn(new)=>purity(new.v)}
 query save(a:observation<1>)=>T.insert(v:a) query read()=>T when true select a")?;
    let counts = obs(Payload::Counts(1, [(1, 1)].into()));
    assert_eq!(
        db.execute("save", &[("a", Input::Observation(&counts))]),
        Err(Error::Unsupported)
    );
    let pure = obs(Payload::Sparse(1, [(0, C::from(1.))].into()));
    db.execute("save", &[("a", Input::Observation(&pure))])?;
    assert_eq!(
        db.execute("read", &[])?,
        Output::Rows(vec![Row::from([("a".into(), Value::Prob(0.))])])
    );
    let v = [C::from(1. + 1e-8), C::default()];
    assert_eq!(dense::validate(&v, 1), Err(Error::Norm));
    dense::validate_with_tolerance(&v, 1, 1e-7)?;
    assert_eq!(
        dense::validate_with_tolerance(&v, 1, f64::NAN),
        Err(Error::Type)
    );
    Ok(())
}
