use yalqun::{vm::Mode, *};
#[test]
fn reorder_only_total_terms() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut d = Database::open(dir.path())?;
    d.register(
        "table T{stored x:i64 stored flag:bool stored v:statevector<1>}
 query add(i:i64,b:bool,a:statevector<1>)=>T.insert(x:i,flag:b,v:a)
 query ok()=>T when x>0 and flag and probability(v,|0>)>0.5
 query mixed()=>T when x>0.5 and flag
 query fail()=>T when probability(v,|0>)>0.5 and flag",
    )?;
    d.execute(
        "add",
        &[
            ("i", Input::Scalar(Value::Int(i64::MAX))),
            ("b", Input::Scalar(Value::Bool(false))),
            ("a", Input::State(&[1.0.into(), 0.0.into()])),
        ],
    )?;
    d.memory_budget(1);
    assert!(d.explain("ok")?.contains("cheap_first=Some([1, 0, 2])"));
    for m in [Mode::Vm, Mode::Reference] {
        d.mode = m;
        let (out, p) = d.profile(Scope::Auto, "ok", &[])?;
        assert_eq!(out, Output::Rows(vec![]));
        assert_eq!(p.conditions_evaluated, if m == Mode::Vm { 1 } else { 2 });
        assert_eq!(d.execute("mixed", &[]), Err(Error::Type));
        assert_eq!(d.execute("fail", &[]), Err(Error::Budget));
    }
    Ok(())
}
