use yalqun::{Input::*, Value::*, *};
#[test]
fn optimization() -> Result<()> {
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    let s=format!("{} query contradiction()=>Experiment when probability(state,|00>) > 0.90 and probability(state,|11>) > 0.80
query weak()=>Experiment when probability(state,|00>) > 0.90 and probability(state,|00>) >= 0.70
@index(manual) query bits()=>Experiment when q[1] == 1 or q[0] == 1 select @rid
@index(none) query scan()=>Experiment when q[1] == 1 or q[0] == 1 select @rid",include_str!("../examples/experiment.yql"));
    db.register(&s)?;
    let v = [1.0.into(), 0.0.into(), 0.0.into(), 0.0.into()];
    db.execute(
        "save",
        &[("state", State(&v)), ("threshold", Scalar(Prob(0.2)))],
    )?;
    db.configure_cache(0, Eviction::Lru);
    let b = db.stats().state_reads;
    assert_eq!(db.execute("contradiction", &[])?, Output::Rows(vec![]));
    assert_eq!(db.stats().state_reads - b, 1);
    assert!(db.explain("weak")?.contains("threshold implication"));
    for x in ["00", "01", "10", "11"] {
        let scope = Scope::At(Context::basis(x)?);
        let r = db.execute_in(scope, "bits", &[])?;
        assert_eq!(r, db.execute_in(scope, "bits", &[])?);
        db.bdd_budget = 0;
        assert_eq!(r, db.execute_in(scope, "scan", &[])?);
        db.bdd_budget = 10;
        assert_eq!(r == Output::Rows(vec![]), x == "00");
    }
    assert_eq!(db.bitmap_hits, 4);
    Ok(())
}

#[test]
fn thresholds() -> Result<()> {
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    let mut s = String::from(
        "table T{stored v:statevector<1>} query save(a:statevector<1>)=>T.insert(v:a)",
    );
    let mut cases = vec![];
    for op in ["<", "<=", ">", ">="] {
        for op2 in ["<", "<=", ">", ">="] {
            for bit in [0, 1] {
                let i = cases.len();
                s.push_str(&format!(" query q{i}()=>T when probability(v,|0>) {op} 0.25 and probability(v,|{bit}>) {op2} 0.25"));
                cases.push((op, op2, bit));
            }
        }
    }
    db.register(&s)?;
    for a in [0., 0.5, 1.0] {
        let v = [a.into(), f64::sqrt(1. - a * a).into()];
        db.execute("save", &[("a", State(&v))])?;
    }
    let cmp = |x: f64, op: &str| match op {
        "<" => x < 0.25,
        "<=" => x <= 0.25,
        ">" => x > 0.25,
        _ => x >= 0.25,
    };
    for (i, (op, op2, bit)) in cases.into_iter().enumerate() {
        let expected = [0., 0.25, 1.]
            .into_iter()
            .enumerate()
            .filter(|(_, x)| cmp(*x, op) && cmp(if bit == 0 { *x } else { 1. - x }, op2))
            .map(|(j, _)| vm::Row::from([("@rid".into(), Rid(j as u64 + 1))]))
            .collect();
        assert_eq!(db.execute(&format!("q{i}"), &[])?, Output::Rows(expected))
    }
    Ok(())
}
