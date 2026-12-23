use yalqun::{Input::*, Value::*, *};
#[test]
fn reuse() -> Result<()> {
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    let s = include_str!("../examples/experiment.yql");
    db.register(s)?;
    let u = [0.5.into(); 4];
    let w = [0.0.into(), 0.0.into(), 1.0.into(), 0.0.into()];
    for _ in 0..2 {
        db.execute(
            "save",
            &[("state", State(&u)), ("threshold", Scalar(Prob(0.2)))],
        )?;
    }
    db.register(&format!(
        "{s}
query A()=>Experiment when probability(state,|10>) > 0.5
query B()=>Experiment when probability(state,|10>) < 0.8
query set(id:rid,v:statevector<2>)=>Experiment(id).update(state:v)"
    ))?;
    let id = ("id", Scalar(Rid(1)));
    let before = db.stats().state_reads;
    let a = db.execute("A", &[])?;
    assert_eq!(a, Output::Rows(vec![]));
    db.execute("A", &[])?;
    db.execute("B", &[])?;
    db.execute("change_threshold", &[id, ("value", Scalar(Prob(0.6)))])?;
    db.execute("B", &[])?;
    assert_eq!(db.stats().state_reads - before, 2);
    db.begin()?;
    db.execute("set", &[id, ("v", State(&w))])?;
    assert_ne!(db.execute("A", &[])?, a);
    db.rollback()?;
    assert_eq!(db.execute("A", &[])?, a);
    db.execute("set", &[id, ("v", State(&w))])?;
    let b = db.stats().state_reads;
    assert_ne!(db.execute("A", &[])?, a);
    assert_eq!(db.stats().state_reads - b, 1);
    db.configure_cache(1, Eviction::Fifo);
    db.execute("B", &[])?;
    assert_eq!(db.stats().cache_entries, 1);
    assert!(db.stats().evictions > 0);
    Ok(())
}
