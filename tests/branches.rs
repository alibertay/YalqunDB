use yalqun::{vm::*, Input::Scalar, Value::*, *};
#[test]
fn registered_branches() -> Result<()> {
    for mode in [Mode::Vm, Mode::Reference] {
        let path = tempfile::tempdir()?;
        let mut db = Database::open(path.path())?;
        db.mode = mode;
        let mut src = String::from(
            "table T {stored x: probability stored y: probability}
query add(a: probability) => T.insert(x:a,y:a)
query get(min: probability) => T when x >= min select x,y",
        );
        for (name, policy, target) in [("one", "", "y"), ("both", "all", "y"), ("fail", "all", "x")]
        {
            src.push_str(&format!(
                "
query {name}(id:rid,a:probability,b:probability,min:probability){{
 T(id).update {policy} {{
 when x >= min => (x:a)
 when y >= min => ({target}:b)
 otherwise => (y:a)
 }}
}}"
            ));
        }
        db.register(&src)?;
        db.execute("add", &[("a", Scalar(Prob(0.5)))])?;
        let change = |db: &mut Database, name: &str, min: f64| {
            db.execute(
                name,
                &[
                    ("id", Scalar(Rid(1))),
                    ("a", Scalar(Prob(0.6))),
                    ("b", Scalar(Prob(0.7))),
                    ("min", Scalar(Prob(min))),
                ],
            )
        };
        let check = |db: &mut Database, x: f64, y: f64| {
            assert_eq!(
                db.execute("get", &[("min", Scalar(Prob(x)))]).unwrap(),
                Output::Rows(vec![Row::from([
                    ("x".into(), Prob(x)),
                    ("y".into(), Prob(y))
                ])])
            )
        };
        change(&mut db, "one", 0.)?;
        check(&mut db, 0.6, 0.5);
        change(&mut db, "one", 1.)?;
        check(&mut db, 0.6, 0.6);
        change(&mut db, "both", 0.)?;
        check(&mut db, 0.6, 0.7);
        let size = db.stats().wal_bytes;
        assert_eq!(change(&mut db, "fail", 0.), Err(Error::Conflict));
        assert_eq!(db.stats().wal_bytes, size);
        drop(db);
        let mut db = Database::open(path.path())?;
        check(&mut db, 0.6, 0.7);
    }
    Ok(())
}
