use yalqun::{
    quantum::{Basis, Operation},
    Input::*,
    Value::*,
    *,
};
#[test]
fn streaming_proof_and_profile() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.block_size(8)?;
    db.register("table T{stored v:statevector<10>}
 query add(a:statevector<10>)=>T.insert(v:a)
 query contradiction()=>T when probability(v,q[9],basis:Z,result:0)>0.8 and probability(v,q[9],basis:Z,result:1)>0.6
 query cross()=>T when probability(v,q[9],basis:Z,result:0)>0.8 and probability(v,q[9],basis:X,result:+)>0.6")?;
    let mut v = vec![dense::Complex128::default(); 1024];
    v[0] = 1.0.into();
    db.execute("add", &[("a", State(&v))])?;
    db.memory_budget(132);
    let (rows, info) = db.profile(Scope::Global, "contradiction", &[])?;
    assert_eq!(rows, Output::Rows(vec![]));
    assert_eq!(
        (info.state_reads, info.bytes_read, info.conditions_skipped),
        (64, 64 * 132, 1)
    );
    assert!(info.plan.contains("exclusive Z outcomes"));
    assert_eq!(db.execute("cross", &[]), Err(Error::Budget));
    let b = db.stats().state_reads;
    assert_eq!(
        db.inspect(
            1,
            "v",
            &Operation::Marginal(vec![9, 8, 7, 6, 5, 4, 3], Basis::Z, 0)
        )?,
        Prob(1.)
    );
    assert_eq!(db.stats().state_reads - b, 1);
    Ok(())
}
#[test]
fn sampling_context_is_shared_and_released() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(&format!("{} query draw(source:rid,s:i64)=>R when sample(source,state,s) and value>=10 select value,other",include_str!("../examples/bell.yql")))?;
    let a = std::f64::consts::FRAC_1_SQRT_2;
    let v = [a.into(), 0.0.into(), 0.0.into(), a.into()];
    db.execute_in(Scope::Global, "add", &[("v", State(&v))])?;
    let wal = db.stats().wal_bytes;
    for seed in 0..32 {
        let (c, output) = db.sampled_transaction(1, "state", seed, |t| t.execute("read", &[]))?;
        let Output::Rows(rows) = output else { panic!() };
        assert!(c.sampled());
        let x = rows[0]["value"];
        assert_eq!(x, rows[0]["other"]);
        let params = [("source", Scalar(Rid(1))), ("s", Scalar(Int(seed as i64)))];
        let Output::Rows(draw) = db.execute("draw", &params)? else {
            panic!()
        };
        assert_eq!(draw[0]["value"], x);
        assert_eq!(draw[0]["other"], x);
    }
    assert_eq!(db.execute("read", &[]), Err(Error::Context));
    assert_eq!(db.stats().wal_bytes, wal);
    Ok(())
}
#[test]
fn observation_mass_without_expansion() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register("table T{exists when q[39]==1 stored data:observation<40> conditional v:i64{when q[0]==0=>0 when q[0]==1=>1}}
 query add(a:observation<40>)=>T.insert(data:a)
 query get()=>T when true select v")?;
    let data = representation::Observation {
        data: representation::Payload::Counts(40, [(0, 3), ((1 << 39) + 1, 1)].into()),
        truncation: None,
    };
    db.execute_in(Scope::Global, "add", &[("a", Observation(&data))])?;
    db.memory_budget(4096);
    assert_eq!(db.existence_probability(1, "data")?, 0.25);
    assert_eq!(db.expected_value("get", 1, "data", "v")?, 1.);
    assert_eq!(db.sample(1, "data", &[1], Basis::Z, 4, 1)?, [0; 4]);
    assert_eq!(db.amplitude(1, "data", 1), Err(Error::Unsupported));
    Ok(())
}
