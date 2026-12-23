use yalqun::{vm::Row, Input::*, Value::*, *};
#[test]
fn shared_graph_lazy_arms_and_guards() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    db.register(
        "condition accepts(p:probability)=>p>=0.2
 table T{stored v:statevector<2> stored x:i64
 virtual a:probability=fn(new)=>probability(new.v,|10>)
 virtual b:bool=fn(new)=>accepts(probability(new.v,|10>))
 conditional maybe:i64{when q[0]==0=>new.x}
 conditional val:i64{when q[0]==1=>7 when q[0]==0=>new.maybe}}
 query add(v:statevector<2>,x:i64)=>T.insert(v:v,x:x)
 query set(i:rid,x:i64)=>T(i).update first {when val>=7 =>(x:x)}
 query get()=>T when probability(v,|10>)>0.1 and b select a,b,x
 query skip()=>T when true or (maybe>0 and a>0.1) select val",
    )?;
    db.configure_cache(0, Eviction::Lru);
    db.execute_in(
        Scope::Global,
        "add",
        &[("v", State(&[0.5.into(); 4])), ("x", Scalar(Int(1)))],
    )?;
    let scope = Scope::At(Context::basis("01")?);
    assert_eq!(
        db.execute_in(scope, "skip", &[])?,
        Output::Rows(vec![Row::from([("val".into(), Int(7))])])
    );
    assert_eq!(db.stats().state_reads, 0);
    db.execute_in(
        scope,
        "set",
        &[("i", Scalar(Rid(1))), ("x", Scalar(Int(9)))],
    )?;
    assert_eq!(
        db.execute_in(scope, "get", &[])?,
        Output::Rows(vec![Row::from([
            ("a".into(), Prob(0.25)),
            ("b".into(), Bool(true)),
            ("x".into(), Int(9))
        ])])
    );
    assert_eq!(db.stats().state_reads, 1);
    assert!(db.stats().expressions_reused >= 2);
    Ok(())
}
#[test]
fn nested_decisions() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(
        "table T{stored x:i64} query save(x:i64)=>T.insert(x:x)
 query get()=>T when (q[0]==1 or q[2]==0) and (q[1]==0 or q[3]==1) or q[4]==1
 query short()=>T when q[0]==1 or q[4]==1",
    )?;
    db.execute("save", &[("x", Scalar(Int(1)))])?;
    for strategy in [
        Strategy::Auto,
        Strategy::Bdd,
        Strategy::Expression,
        Strategy::Mask,
    ] {
        db.strategy = strategy;
        for budget in [0, 64] {
            db.bdd_budget = budget;
            if strategy == Strategy::Bdd {
                assert_eq!(db.explain("get")?.contains("Bdd"), budget > 0);
            }
            for i in 0..32 {
                let c = Scope::At(Context::basis(&format!("{i:05b}"))?);
                assert_eq!(
                    db.execute_in(c, "get", &[])? != Output::Rows(vec![]),
                    (i & 1 == 1 || i & 4 == 0) && (i & 2 == 0 || i & 8 != 0) || i & 16 != 0
                );
            }
            db.execute_in(Scope::At(Context::basis("1")?), "short", &[])?;
            assert_eq!(
                db.execute_in(Scope::At(Context::basis("0")?), "short", &[]),
                Err(Error::BitOrder)
            );
        }
    }
    Ok(())
}
#[test]
fn shared_partial_index() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    db.register(
        "table T{stored x:i64}
 index hot on T when x>=3
 index duplicate on T when x>=3
 query save(x:i64)=>T.insert(x:x)
 query set(i:rid,x:i64)=>T(i).update(x:x)
 query hot()=>T when x>=3
 query subset(n:i64)=>T when x>=3 and x<n select x
 @index(none) query scan(n:i64)=>T when x>=3 and x<n select x",
    )?;
    for i in 0..8 {
        db.execute("save", &[("x", Scalar(Int(i)))])?;
    }
    for _ in 0..2 {
        assert!(db.explain("subset")?.contains("partial=Some"));
        db.execute("hot", &[])?;
        let hits = db.bitmap_hits;
        let check = |db: &mut Database, c| -> Result<()> {
            for n in 2..10 {
                let a = [("n", Scalar(Int(n)))];
                assert_eq!(
                    db.execute_in(c, "subset", &a)?,
                    db.execute_in(c, "scan", &a)?
                );
            }
            Ok(())
        };
        check(&mut db, Scope::Auto)?;
        assert_eq!(db.bitmap_hits - hits, 8);
        let c = Scope::At(Context::basis("0")?);
        db.begin()?;
        db.execute_in(c, "set", &[("i", Scalar(Rid(1))), ("x", Scalar(Int(6)))])?;
        check(&mut db, c)?;
        db.rollback()?;
        check(&mut db, c)?;
        drop(db);
        db = Database::open(dir.path())?;
    }
    Ok(())
}
