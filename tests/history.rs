use yalqun::{quantum::Basis, Input::*, *};
const BELL: &str = "table R {stored state:statevector<2>
 conditional value:i64 {when q[0] == 0 => 10 when q[0] == 1 => 20}
 conditional other:i64 {when q[1] == 0 => 10 when q[1] == 1 => 20}}
 query add(v:statevector<2>)=>R.insert(state:v)
 query replace(id:rid,v:statevector<2>)=>R(id).update(state:v)
 query read()=>R when true select @rid,value,other";
#[test]
fn history() -> Result<()> {
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    db.register(BELL)?;
    let a = std::f64::consts::FRAC_1_SQRT_2;
    let v = [a.into(), 0.0.into(), 0.0.into(), a.into()];
    db.execute_in(Scope::Global, "add", &[("v", State(&v))])?;
    db.retain(1, 4)?;
    let d = db.all_values("read", 1, "state", "value")?;
    for i in [10, 20] {
        assert!((d[&i] - 0.5).abs() < 1e-12)
    }
    assert!((db.expected_value("read", 1, "state", "value")? - 15.).abs() < 1e-12);
    for (c, r) in db.sample_rows("read", 1, "state", 100, 33)? {
        assert!(c.sampled());
        assert_eq!(r["value"], r["other"])
    }
    let (ctx, output) = db.when_sample(1, "state", "read", &[], 77)?;
    assert!(ctx.sampled() && matches!(ctx.label().as_str(), "00" | "11"));
    assert_eq!(output, db.execute_in(Scope::At(ctx), "read", &[])?);
    let old = db.history(1, "state")?[0].0;
    let outcome = db.measure("replace", 1, "state", &[0], Basis::Z, 3)?;
    drop(db);
    let mut db = Database::open(p.path())?;
    assert_eq!(db.outcome(1, "state"), Some(outcome as u64));
    assert_eq!(db.history(1, "state")?[1].1, Some(old));
    assert_eq!(db.state(1, "state", Some(old))?, v);
    let child = db.branch(1, "state", old)?;
    assert_eq!(db.state(child, "state", None)?, v);
    assert_eq!(
        db.sample(1, "state", &[1], Basis::Z, 20, 2)?,
        vec![outcome; 20]
    );
    Ok(())
}
#[test]
fn migration() -> Result<()> {
    for mode in [
        Migration::Manual,
        Migration::Immediate,
        Migration::Lazy,
        Migration::Background,
    ] {
        let p = tempfile::tempdir()?;
        let mut db = Database::open(p.path())?;
        let s = include_str!("../examples/experiment.yql");
        db.register(s)?;
        let v = [0.5.into(); 4];
        for _ in 0..3 {
            db.execute(
                "save",
                &[
                    ("state", State(&v)),
                    ("threshold", Scalar(Value::Prob(0.2))),
                ],
            )?;
        }
        db.migration = mode;
        db.register(&(s.replace("virtual selected","stored p10:probability=fn(new)=>probability(new.state,|10>) adaptive p01:probability=fn(new)=>probability(new.state,|01>) virtual selected")+" query ten(min:probability)=>Experiment when p10>=min select @rid,p01"))?;
        if mode == Migration::Immediate {
            assert_eq!(db.pending_migrations(), 0)
        } else {
            assert_eq!(db.migrate_batch(1)?, 1)
        }
        drop(db);
        let mut db = Database::open(p.path())?;
        if mode == Migration::Manual {
            assert_eq!(db.pending_migrations(), 2);
            db.migrate_batch(2)?;
        }
        assert!(
            matches!(db.execute("ten",&[("min",Scalar(Value::Prob(0.2)))])?,Output::Rows(r) if r.len()==3)
        );
        assert_eq!(db.pending_migrations(), 0);
        for _ in 0..3 {
            db.execute("ten", &[("min", Scalar(Value::Prob(0.2)))])?;
        }
        assert!(db.adaptive_hits > 0);
    }
    Ok(())
}

#[test]
fn cow() -> Result<()> {
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    db.block_size(64)?;
    db.register("table T {stored v:statevector<10>} query save(x:statevector<10>)=>T.insert(v:x) query set(i:rid,x:statevector<10>)=>T(i).update(v:x)")?;
    let mut v = vec![dense::Complex128::default(); 1024];
    v[0] = 1.0.into();
    db.execute("save", &[("x", State(&v))])?;
    db.retain(1, 4)?;
    let path = p.path().join("state.seg");
    let b = path.metadata()?.len();
    for i in 0..2 {
        v.swap(i, i + 1);
        db.execute("set", &[("x", State(&v)), ("i", Scalar(Value::Rid(1)))])?;
    }
    assert_eq!(path.metadata()?.len() - b, 2 * (64 * 16 + 4 + 16 * 12));
    drop(db);
    let mut db = Database::open(p.path())?;
    assert_eq!(db.amplitude(1, "v", 2)?, 1.0.into());
    assert_eq!(db.stats().state_reads, 1);
    assert_eq!(db.state(1, "v", Some(0))?[0], 1.0.into());
    assert_eq!(db.state(1, "v", None)?, v);
    Ok(())
}
