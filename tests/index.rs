use yalqun::{dense::Complex128, Input::*, Value::*, *};
#[test]
fn range_parity() -> Result<()> {
    let path = tempfile::tempdir()?;
    let mut db = Database::open(path.path())?;
    let src = include_str!("../examples/experiment.yql").to_owned()
        + "
query replace(id:rid, v:statevector<2>) { Experiment(id).update(state:v) }";
    db.register(&src)?;
    for i in 0..64 {
        let x = ((i * 13) % 17) as f64 / 16.;
        let v = [
            x.sqrt().into(),
            (1. - x).sqrt().into(),
            0.0.into(),
            Complex128::new(0., 0.),
        ];
        db.execute(
            "save",
            &[("state", State(&v)), ("threshold", Scalar(Prob(0.5)))],
        )?;
    }
    let v = [1.0.into(), 0.0.into(), 0.0.into(), 0.0.into()];
    db.execute("replace", &[("id", Scalar(Rid(1))), ("v", State(&v))])?;
    for _ in 0..2 {
        for n in -1..=100 {
            let arg = [(
                "min",
                Scalar(Prob(if n < 0 { -0.0 } else { n as f64 / 100. })),
            )];
            db.scan = true;
            let expected = db.execute("by_probability", &arg)?;
            assert_eq!(db.stats().candidates, 64);
            db.scan = false;
            assert_eq!(expected, db.execute("by_probability", &arg)?);
            if n == 100 {
                assert!(db.stats().candidates < 64)
            }
        }
        drop(db);
        db = Database::open(path.path())?;
    }
    Ok(())
}
