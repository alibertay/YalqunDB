use yalqun::{vm::Row, Input::Scalar, Value::*, *};
const BASE: &str = "table T{stored x:i64} query add(a:i64)=>T.insert(x:a)";
const EXT:&str="table T{stored x:i64 stored p:probability default 0.25 stored flag:bool default true stored label:i64 default -2 stored above:bool=fn(new)=>new.p>0.1}
query add(a:i64)=>T.insert(x:a)
query set(i:rid,a:probability)=>T(i).update(p:a)
query get(min:probability)=>T when p>=min select p,above,label,flag";
fn expected(p: f64) -> Row {
    Row::from([
        ("p".into(), Prob(p)),
        ("above".into(), Bool(p > 0.1)),
        ("label".into(), Int(-2)),
        ("flag".into(), Bool(true)),
    ])
}
#[test]
fn writable_defaults() -> Result<()> {
    for mode in [
        Migration::Lazy,
        Migration::Manual,
        Migration::Immediate,
        Migration::Background,
    ] {
        let d = tempfile::tempdir()?;
        let mut db = Database::open(d.path())?;
        db.register(BASE)?;
        let a = [("a", Scalar(Int(42)))];
        db.execute("add", &a)?;
        assert_eq!(
            db.register(&EXT.replace("0.25", "1.25")),
            Err(Error::Probability)
        );
        assert_eq!(
            db.register("table T{stored x:i64 stored y:i64} query add(a:i64)=>T.insert(x:a,y:a)"),
            Err(Error::SchemaChange)
        );
        db.migration = mode;
        db.register(EXT)?;
        let args = [("min", Scalar(Prob(0.0)))];
        assert_eq!(
            db.execute("get", &args)?,
            Output::Rows(vec![expected(0.25)])
        );
        db.execute("add", &a)?;
        let change = [("i", Scalar(Rid(1))), ("a", Scalar(Prob(0.05)))];
        db.begin()?;
        db.execute("set", &change)?;
        db.rollback()?;
        drop(db);
        let mut db = Database::open(d.path())?;
        assert_eq!(
            db.execute("get", &args)?,
            Output::Rows(vec![expected(0.25); 2])
        );
        db.execute("set", &change)?;
        db.migrate_batch(10)?;
        assert_eq!(
            db.execute("get", &args)?,
            Output::Rows(vec![expected(0.05), expected(0.25)])
        );
        let args = [("min", Scalar(Prob(0.2)))];
        assert_eq!(
            db.execute("get", &args)?,
            Output::Rows(vec![expected(0.25)])
        );
        assert_eq!(db.stats().candidates, 1);
    }
    Ok(())
}
#[test]
fn background_and_scope() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(BASE)?;
    for _ in 0..19 {
        db.execute("add", &[("a", Scalar(Int(2)))])?;
    }
    db.migration = Migration::Background;
    db.register(EXT)?;
    let db = SharedDatabase::new(db);
    assert_eq!(db.migrate_background(3)?.join().unwrap()?, 19);
    drop(db);
    let mut db = Database::open(d.path())?;
    assert_eq!(db.pending_migrations(), 0);
    let params = |x| [("i", Scalar(Rid(1))), ("a", Scalar(Prob(x)))];
    db.execute_in(Scope::At(Context::basis("1")?), "set", &params(0.4))?;
    assert_eq!(db.execute("set", &params(0.3)), Err(Error::Context));
    assert_eq!(
        db.execute_in(Scope::Global, "set", &params(0.25)),
        Err(Error::Conflict)
    );
    db.conflict = ConflictPolicy::Last;
    db.execute_in(Scope::Global, "set", &params(0.25))?;
    db.execute("set", &params(0.3))?;
    Ok(())
}

#[test]
fn required_scalar_backfill_is_atomic() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(BASE)?;
    for _ in 0..2 {
        db.execute("add", &[("a", Scalar(Int(1)))])?;
    }
    let src="table T{stored x:i64 stored p:probability} query save(a:i64,b:probability)=>T.insert(x:a,p:b) query select(min:probability)=>T when p>=min select @rid";
    let mut rows = std::collections::BTreeMap::from([(1, Row::from([("p".into(), Prob(0.2))]))]);
    let wal = db.stats().wal_bytes;
    assert_eq!(db.register_backfill(src, &rows), Err(Error::SchemaChange));
    rows.insert(2, Row::from([("p".into(), Prob(1.5))]));
    assert_eq!(db.register_backfill(src, &rows), Err(Error::Probability));
    assert_eq!(db.stats().wal_bytes, wal);
    rows.insert(2, Row::from([("p".into(), Prob(0.8))]));
    db.register_backfill(src, &rows)?;
    drop(db);
    let mut db = Database::open(d.path())?;
    let (out, profile) = db.profile(Scope::Auto, "select", &[("min", Scalar(Prob(0.5)))])?;
    assert_eq!(
        out,
        Output::Rows(vec![Row::from([("@rid".into(), Rid(2))])])
    );
    assert_eq!(profile.range_hits, 1);
    Ok(())
}
