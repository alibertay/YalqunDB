use yalqun::{vm::Row, Input::Scalar, Value::*, *};
const SRC: &str = "function identity(x:i64) -> i64 => x
table T {
 stored x:i64
 stored conditional y:i64 {when q[0] == 0 => identity(new.x) when q[0] == 1 => 5}
 virtual conditional z:i64 {when q[0] == 0 => new.y when q[0] == 1 => new.x}
}
query add(a:i64)=>T.insert(x:a)
query set(id:rid,a:i64)=>T(id).update(x:a)
query read()=>T when true select z";
#[test]
fn simultaneous() -> Result<()> {
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    db.register(SRC)?;
    db.execute_in(Scope::Global, "add", &[("a", Scalar(Int(2)))])?;
    let db = SharedDatabase::new(db);
    let mut joins = vec![];
    for i in 0..8 {
        let d = db.clone();
        joins.push(std::thread::spawn(move || {
            let scope = Scope::At(Context::basis(&format!("{i:03b}"))?);
            d.transaction(scope, |t| {
                t.execute("set", &[("id", Scalar(Rid(1))), ("a", Scalar(Int(i + 10)))])?;
                assert_eq!(
                    t.execute("read", &[])?,
                    Output::Rows(vec![Row::from([("z".into(), Int(i + 10))])])
                );
                Ok(())
            })
        }));
    }
    for t in joins {
        t.join().unwrap()?
    }
    drop(db);
    let mut db = Database::open(p.path())?;
    for i in 0..8 {
        let c = Scope::At(Context::basis(&format!("{i:03b}"))?);
        assert_eq!(
            db.execute_in(c, "read", &[])?,
            Output::Rows(vec![Row::from([("z".into(), Int(i + 10))])])
        )
    }
    Ok(())
}
#[test]
fn no_eager_projection() -> Result<()> {
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    let s = include_str!("../examples/experiment.yql").replace(
        "virtual selected",
        "virtual p10:probability=fn(new)=>probability(new.state,|10>) virtual selected",
    );
    db.register(&(s + " query rejected()=>Experiment when false and p10 > 0.2 select p10"))?;
    db.execute(
        "save",
        &[
            ("state", Input::State(&[0.5.into(); 4])),
            ("threshold", Scalar(Prob(0.2))),
        ],
    )?;
    let b = db.stats().state_reads;
    assert_eq!(db.execute("rejected", &[])?, Output::Rows(vec![]));
    assert_eq!(db.stats().state_reads, b);
    Ok(())
}

#[test]
fn references() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    db.register("table T {stored parent:ref} query add(p:rid)=>T.insert(parent:p) query del(id:rid)=>T(id).delete()")?;
    let global = Scope::Global;
    let c = Scope::At(Context::basis("01")?);
    let parent = [("p", Scalar(Rid(1)))];
    let id = [("id", Scalar(Rid(1)))];
    db.execute_in(global, "add", &parent)?;
    db.execute_in(c, "add", &parent)?;
    assert_eq!(db.execute_in(c, "del", &id), Err(Error::Conflict));
    assert_eq!(db.execute_in(global, "del", &id), Err(Error::Conflict));
    db.execute_in(global, "del", &[("id", Scalar(Rid(2)))])?;
    db.execute_in(global, "del", &id)?;
    assert_eq!(db.execute_in(global, "add", &parent), Err(Error::Conflict));
    Ok(())
}

#[test]
fn snapshot() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path().join("a"))?;
    db.register(include_str!("../examples/experiment.yql"))?;
    db.execute(
        "save",
        &[
            ("state", Input::State(&[0.5.into(); 4])),
            ("threshold", Scalar(Prob(0.2))),
        ],
    )?;
    let dest = dir.path().join("b");
    db.begin()?;
    assert_eq!(db.snapshot(&dest), Err(Error::Conflict));
    db.rollback()?;
    db.snapshot(&dest)?;
    assert_eq!(db.snapshot(&dest), Err(Error::Conflict));
    db.execute(
        "change_threshold",
        &[("id", Scalar(Rid(1))), ("value", Scalar(Prob(0.5)))],
    )?;
    drop(db);
    let mut a = Database::open(dir.path().join("a"))?;
    let mut b = Database::open(&dest)?;
    assert_eq!(a.execute("selected_runs", &[])?, Output::Rows(vec![]));
    assert_ne!(
        a.execute("selected_runs", &[])?,
        b.execute("selected_runs", &[])?
    );
    assert_eq!(a.state(1, "state", None)?, b.state(1, "state", None)?);
    Ok(())
}
