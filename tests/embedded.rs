use yalqun::{
    dense::Complex128,
    vm::{Mode, Row},
    Input::*,
    Value::*,
    *,
};
const SRC: &str = include_str!("../examples/experiment.yql");
#[test]
fn fixture() -> Result<()> {
    for mode in [Mode::Vm, Mode::Reference] {
        let dir = tempfile::tempdir()?;
        let mut db = Database::open(dir.path())?;
        db.mode = mode;
        db.register(SRC)?;
        let v = [Complex128::new(0.5, 0.); 4];
        assert_eq!(
            db.execute(
                "save",
                &[("state", State(&v)), ("threshold", Scalar(Prob(0.2)))]
            )?,
            Output::Id(1)
        );
        let rid = Row::from([("@rid".into(), Rid(1))]);
        let mut selected = rid.clone();
        selected.insert("p00".into(), Prob(0.25));
        assert_eq!(
            db.execute("selected_runs", &[])?,
            Output::Rows(vec![selected])
        );
        let reads = db.stats().state_reads;
        assert_eq!(reads, 1);
        db.execute(
            "change_threshold",
            &[("id", Scalar(Rid(1))), ("value", Scalar(Prob(0.3)))],
        )?;
        assert_eq!(db.execute("selected_runs", &[])?, Output::Rows(vec![]));
        assert_eq!(
            db.execute("by_probability", &[("min", Scalar(Prob(0.25)))])?,
            Output::Rows(vec![rid])
        );
        assert_eq!(db.stats().state_reads, reads);
        assert!(db
            .register(&SRC.replace("p >= min", "p >= invalid"))
            .is_err());
        assert_eq!(db.version(), 1);
        db.register(&SRC.replace("p >= min", "min >= p"))?;
        drop(db);
        let mut db = Database::open(dir.path())?;
        assert_eq!(
            db.execute_version(1, "selected_runs", &[])?,
            Output::Rows(vec![])
        );
        assert!(matches!(db.execute("selected_runs",&[])?,Output::Rows(r) if r[0]["@rid"]==Rid(1)));
        assert_eq!(db.stats().state_reads, 0);
    }
    Ok(())
}
