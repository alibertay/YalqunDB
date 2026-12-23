use yalqun::{vm::Mode, Input::*, *};

#[test]
fn longer_chains_match_full_evaluation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    let mut source=String::from("table T{stored v:statevector<2> stored flag:bool default true} query add(a:statevector<2>)=>T.insert(v:a)");
    let cases=[
 "probability(v,|00>)>0.39 and flag and probability(v,|01>)>0.39 and probability(v,|10>)>0.25",
 "probability(v,|00>)<0.39 or probability(v,|01>)<0.39 or probability(v,|10>)>0.25",
 "probability(v,|00>)<0.41 and probability(v,|01>)<0.41 and probability(v,|10>)<0.11 and probability(v,|11>)>0.06",
 "probability(v,|00>)>0.39 and probability(v,|00>)>0.35 and probability(v,|01>)>=0.4",
 "probability(v,|00>)>=0.39 and probability(v,|10>)<0.55 and probability(v,|00>)>0.3"];
    for (n, case) in cases.iter().enumerate() {
        source.push_str(&format!(" query q{n}()=>T when {case}"));
    }
    db.register(&source)?;
    db.configure_cache(0, Eviction::Lru);
    let data = [
        0.4_f64.sqrt().into(),
        0.4_f64.sqrt().into(),
        0.1_f64.sqrt().into(),
        0.1_f64.sqrt().into(),
    ];
    db.execute("add", &[("a", State(&data))])?;
    for (i, reads) in [2, 2, 3, 2, 2].into_iter().enumerate() {
        let (_, profile) = db.profile(Scope::Auto, &format!("q{i}"), &[])?;
        assert_eq!(profile.state_reads, reads, "q{i}");
    }
    for n in 0..=20 {
        let a = (n as f64 / 20.).sqrt();
        let b = (1. - a * a).sqrt();
        db.execute(
            "add",
            &[("a", State(&[a.into(), b.into(), 0.0.into(), 0.0.into()]))],
        )?;
    }
    for i in 0..cases.len() {
        let q = format!("q{i}");
        db.mode = Mode::Vm;
        let fast = db.execute(&q, &[])?;
        db.mode = Mode::Reference;
        assert_eq!(fast, db.execute(&q, &[])?);
    }
    Ok(())
}

#[test]
fn reported_errors_never_authorize_skipping() -> Result<()> {
    use representation::Payload;
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(
        "table T{stored v:observation<1>} query add(a:observation<1>)=>T.insert(v:a)
 query test()=>T when probability(v,|0>)>0.8 and probability(v,|1>)>0.3
 query close()=>T when probability(v,|0>)>=0.8 and probability(v,|1>)>=0.20000001",
    )?;
    let make = || representation::Observation {
        data: Payload::Single(vec![0.8000002f32.sqrt().into(), 0.2000002f32.sqrt().into()]),
        truncation: None,
    };
    for x in [make(), make().with_estimates([(0, 0.15)].into())?] {
        db.execute("add", &[("a", Observation(&x))])?;
    }
    let (_, profile) = db.profile(Scope::Auto, "test", &[])?;
    assert_eq!(profile.conditions_skipped, 1);
    let (rows, profile) = db.profile(Scope::Auto, "close", &[])?;
    assert_eq!(profile.conditions_skipped, 0);
    assert!(matches!(rows,Output::Rows(r) if r.len()==2));
    Ok(())
}
