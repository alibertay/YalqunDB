use yalqun::{vm::Row, Input::*, Value::*, *};

#[test]
fn function_evolution() -> Result<()> {
    for policy in [
        Evolution::Preserve,
        Evolution::OnWrite,
        Evolution::Recompute,
    ] {
        let d = tempfile::tempdir()?;
        let mut db = Database::open(d.path())?;
        let src = "function transform(a:i64)->i64 => a
table T {stored x:i64 stored y:i64 stored z:i64=fn(new)=>transform(new.x)}
query add(a:i64)=>T.insert(x:a,y:a)
query set(i:rid,a:i64)=>T(i).update(y:a)
query read()=>T when true select z";
        db.register(src)?;
        db.execute("add", &[("a", Scalar(Int(4)))])?;
        db.evolution = policy;
        db.register(&src.replace("=> a\n", "=> 9\n"))?;
        let check = |db: &mut Database, n| {
            assert_eq!(
                db.execute("read", &[]).unwrap(),
                Output::Rows(vec![Row::from([("z".into(), Int(n))])])
            )
        };
        check(&mut db, if policy == Evolution::Recompute { 9 } else { 4 });
        db.execute("set", &[("i", Scalar(Rid(1))), ("a", Scalar(Int(8)))])?;
        drop(db);
        let mut db = Database::open(d.path())?;
        check(&mut db, if policy == Evolution::Preserve { 4 } else { 9 });
    }
    Ok(())
}

#[test]
fn concurrent_cache() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    let src = include_str!("../examples/experiment.yql").to_string()
        + " query p()=>Experiment when probability(state,|10>) >= 0.25
query replace(i:rid,v:statevector<2>)=>Experiment(i).update(state:v)";
    db.register(&src)?;
    db.execute(
        "save",
        &[
            ("state", State(&[0.5.into(); 4])),
            ("threshold", Scalar(Prob(0.3))),
        ],
    )?;
    let shared = SharedDatabase::new(db);
    let mut workers = vec![];
    for i in 0..10 {
        let db = shared.clone();
        workers.push(std::thread::spawn(move || {
            db.transaction(Scope::Global, |tx| {
                let before = tx.execute("p", &[])?;
                if i == 3 {
                    tx.execute(
                        "replace",
                        &[
                            ("i", Scalar(Rid(1))),
                            (
                                "v",
                                State(&[1.0.into(), 0.0.into(), 0.0.into(), 0.0.into()]),
                            ),
                        ],
                    )?;
                    assert_eq!(tx.execute("p", &[])?, Output::Rows(vec![]));
                } else {
                    assert_eq!(before, tx.execute("p", &[])?)
                }
                Ok(())
            })
        }));
    }
    for w in workers {
        w.join().unwrap()?
    }
    shared.transaction(Scope::Global, |tx| {
        assert_eq!(tx.execute("p", &[])?, Output::Rows(vec![]));
        Ok(())
    })?;
    Ok(())
}

#[test]
fn irreversible_wal_corruption_is_reported() -> Result<()> {
    use std::io::{Seek, SeekFrom, Write};
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(include_str!("../examples/experiment.yql"))?;
    drop(db);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .open(d.path().join("delta.wal"))?;
    f.seek(SeekFrom::Start(12))?;
    f.write_all(&[0])?;
    drop(f);
    assert!(matches!(Database::open(d.path()), Err(Error::Corrupt)));
    Ok(())
}
