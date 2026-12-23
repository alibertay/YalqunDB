use yalqun::{vm::Row, Input::Scalar, Value::*, *};
const SRC: &str = "table T {exists when q[0] == 1
 stored x:i64
 conditional y:i64 {when q[0] == 0 => 10 when q[0] == 1 => 20}
 virtual conditional z:i64 explicit {when |01> => new.y when |11> => new.x}
}
query add(a:i64)=>T.insert(x:a)
query set(id:rid,a:i64)=>T(id).update(x:a)
query del(id:rid)=>T(id).delete()
query get()=>T when true select x,y,z";
#[test]
fn views() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    db.register(SRC)?;
    let a = Scope::At(Context::basis("01")?);
    let b = Scope::At(Context::basis("11")?);
    let id = ("id", Scalar(Rid(1)));
    let n = |i| ("a", Scalar(Int(i)));
    assert_eq!(db.execute("add", &[n(1)]), Err(Error::Context));
    db.execute_in(Scope::Global, "add", &[n(1)])?;
    let check = |db: &mut Database, s: Scope, x: i64, z: i64| {
        assert_eq!(
            db.execute_in(s, "get", &[]).unwrap(),
            Output::Rows(vec![Row::from([
                ("x".into(), Int(x)),
                ("y".into(), Int(20)),
                ("z".into(), Int(z))
            ])])
        )
    };
    check(&mut db, a, 1, 20);
    check(&mut db, b, 1, 1);
    db.execute_in(a, "set", &[id, n(5)])?;
    check(&mut db, a, 5, 20);
    check(&mut db, b, 1, 1);
    assert_eq!(
        db.execute_in(Scope::Global, "set", &[id, n(4)]),
        Err(Error::Conflict)
    );
    db.begin()?;
    db.execute_in(a, "del", &[id])?;
    db.rollback()?;
    check(&mut db, a, 5, 20);
    db.transaction(|db| db.execute_in(a, "del", &[id]))?;
    drop(db);
    let mut db = Database::open(dir.path())?;
    assert_eq!(db.execute_in(a, "get", &[])?, Output::Rows(vec![]));
    check(&mut db, b, 1, 1);
    db.execute_in(Scope::Global, "del", &[id])?;
    assert_eq!(db.execute_in(b, "get", &[])?, Output::Rows(vec![]));
    Ok(())
}

#[test]
fn policies() -> Result<()> {
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    db.register("table T{visible when q[0] == 1 stored x:i64 visible when q[1] == 0} query add(a:i64)=>T.insert(x:a) query set(i:rid,a:i64)=>T(i).update(x:a) query get()=>T when true select x")?;
    let c = Scope::At(Context::basis("01")?);
    db.execute_in(Scope::Global, "add", &[("a", Scalar(Int(1)))])?;
    for (policy, amount, expected) in [
        (ConflictPolicy::Strict, 2, 2),
        (ConflictPolicy::First, 3, 2),
        (ConflictPolicy::Last, 4, 4),
        (ConflictPolicy::Priority(5), 6, 6),
        (ConflictPolicy::Priority(2), 7, 6),
        (ConflictPolicy::MergeMax, 9, 9),
    ] {
        db.conflict = policy;
        db.execute_in(
            c,
            "set",
            &[("i", Scalar(Rid(1))), ("a", Scalar(Int(amount)))],
        )?;
        assert_eq!(
            db.execute_in(c, "get", &[])?,
            Output::Rows(vec![Row::from([("x".into(), Int(expected))])])
        );
    }
    for label in ["00", "11"] {
        assert_eq!(
            db.execute_in(Scope::At(Context::basis(label)?), "get", &[])?,
            Output::Rows(vec![])
        )
    }
    db.conflict = ConflictPolicy::Last;
    db.execute_in(
        Scope::Global,
        "set",
        &[("i", Scalar(Rid(1))), ("a", Scalar(Int(12)))],
    )?;
    assert_eq!(
        db.execute_in(c, "get", &[])?,
        Output::Rows(vec![Row::from([("x".into(), Int(12))])])
    );
    Ok(())
}
