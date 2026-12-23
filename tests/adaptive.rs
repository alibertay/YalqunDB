use yalqun::*;
#[test]
fn adaptive_budget_and_invalidation() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut db = Database::open(tmp.path())?;
    db.register(
        "table T{stored x:i64 adaptive a:i64=fn(new)=>new.x virtual b:i64=fn(new)=>new.x}
 query add(i:i64)=>T.insert(x:i) query update(id:rid,i:i64)=>T(id).update(x:i)
 query read()=>T when true select a,b,x query raw()=>T when true select b,x",
    )?;
    db.execute("add", &[("i", Input::Scalar(Value::Int(1)))])?;
    db.configure_adaptive(AdaptivePolicy::Cost, 1);
    let (expected, p) = db.profile(Scope::Global, "read", &[])?;
    assert_eq!(p.adaptive.reasons["budget"], 1);
    assert_eq!(p.adaptive.charged, 0);
    db.configure_adaptive(AdaptivePolicy::Cost, 1024);
    assert_eq!(db.execute("read", &[])?, expected);
    db.begin()?;
    db.execute(
        "update",
        &[
            ("id", Input::Scalar(Value::Rid(1))),
            ("i", Input::Scalar(Value::Int(2))),
        ],
    )?;
    let (row, p) = db.profile(Scope::Auto, "read", &[])?;
    assert_ne!(row, expected);
    assert_eq!(p.adaptive.invalidations, 1);
    assert_eq!(p.adaptive.reasons["churn"], 1);
    assert!(p.adaptive.charged <= 1024);
    db.rollback()?;
    assert_eq!(db.execute("read", &[])?, expected);
    let (_, p) = db.profile(Scope::Global, "raw", &[])?;
    assert!(p.adaptive.reasons.is_empty());
    Ok(())
}
