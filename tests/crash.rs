use yalqun::{quantum::Basis, Input::*, Value::*, *};
#[test]
fn every_truncated_measurement_prefix_is_uncommitted() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register_file("examples/bell.yql")?;
    let a = std::f64::consts::FRAC_1_SQRT_2;
    let before = [a.into(), 0.0.into(), 0.0.into(), a.into()];
    db.execute_in(Scope::Global, "add", &[("v", State(&before))])?;
    db.retain(1, 2)?;
    let old_len = db.stats().wal_bytes as usize;
    let outcome = db.measure("replace", 1, "state", &[0], Basis::Z, 42)?;
    let after = db.state(1, "state", None)?;
    drop(db);
    let wal = d.path().join("delta.wal");
    let committed = std::fs::read(&wal)?;
    assert!(committed.len() > old_len);
    for end in old_len..=committed.len() {
        std::fs::write(&wal, &committed[..end])?;
        let mut db = Database::open(d.path())?;
        let complete = end == committed.len();
        assert_eq!(
            db.stats().wal_bytes as usize,
            if complete { end } else { old_len }
        );
        assert_eq!(db.outcome(1, "state"), complete.then_some(outcome as u64));
        assert_eq!(
            db.state(1, "state", None)?.as_slice(),
            if complete { after.as_slice() } else { &before }
        );
        assert_eq!(db.history(1, "state")?.len(), if complete { 2 } else { 1 });
    }
    Ok(())
}
#[test]
fn rollback_reused_observation_token() -> Result<()> {
    use yalqun::representation::Payload;
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    db.register("table T{stored obs:observation<1> adaptive p:probability=fn(new)=>probability(new.obs,|1>)} query add(v:observation<1>)=>T.insert(obs:v) @index(manual) query test()=>T when p>=0.5 select p")?;
    db.admission = 1;
    let v = |i| representation::Observation {
        data: Payload::Counts(1, [(i, 1)].into()),
        truncation: None,
    };
    db.begin()?;
    db.execute("add", &[("v", Observation(&v(1)))])?;
    for _ in 0..2 {
        assert_ne!(db.execute("test", &[])?, Output::Rows(vec![]));
    }
    db.rollback()?;
    db.execute("add", &[("v", Observation(&v(0)))])?;
    assert_eq!(db.execute("test", &[])?, Output::Rows(vec![]));
    drop(db);
    let mut db = Database::open(dir.path())?;
    assert_eq!(db.execute("test", &[])?, Output::Rows(vec![]));
    Ok(())
}
#[test]
fn manual_migration_survives_contextual_delete() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    let src =
        "table T{stored x:i64} query add(a:i64)=>T.insert(x:a) query del(i:rid)=>T(i).delete()";
    db.register(src)?;
    db.execute("add", &[("a", Scalar(Int(1)))])?;
    db.migration = Migration::Manual;
    db.register(
        &(src.replace(
            "stored x:i64",
            "stored x:i64 stored p:probability default 0.7",
        ) + " query get(min:probability)=>T when p>=min"),
    )?;
    db.execute_in(
        Scope::At(Context::basis("0")?),
        "del",
        &[("i", Scalar(Rid(1)))],
    )?;
    assert_eq!(db.pending_migrations(), 1);
    let args = [("min", Scalar(Prob(0.5)))];
    assert_ne!(db.execute("get", &args)?, Output::Rows(vec![]));
    db.migrate_batch(1)?;
    assert_ne!(db.execute("get", &args)?, Output::Rows(vec![]));
    Ok(())
}

#[test]
fn replacing_state_clears_previous_outcome() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register_file("examples/bell.yql")?;
    let v = [0.5.into(); 4];
    db.execute_in(Scope::Global, "add", &[("v", State(&v))])?;
    db.measure("replace", 1, "state", &[0], Basis::Z, 7)?;
    assert!(db.outcome(1, "state").is_some());
    let a = db.measure("replace", 1, "state", &[0], Basis::Z, 8)?;
    assert_eq!(db.outcome(1, "state"), Some(a as u64));
    db.execute_in(
        Scope::Global,
        "replace",
        &[("id", Scalar(Rid(1))), ("v", State(&v))],
    )?;
    drop(db);
    let db = Database::open(d.path())?;
    assert_eq!(db.outcome(1, "state"), None);
    Ok(())
}
