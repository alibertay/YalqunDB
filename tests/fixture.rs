use yalqun::*;
fn check(text: &str) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let f: serde_json::Value = serde_json::from_str(text).unwrap();
    for file in ["delta.wal", "state.seg", "yalqun.manifest"] {
        if !f["files"][file].is_null() {
            let bytes: Vec<u8> = serde_json::from_value(f["files"][file].clone()).unwrap();
            std::fs::write(tmp.path().join(file), bytes)?;
        }
    }
    let mut db = Database::open(tmp.path())?;
    let c = Context::basis(f["label"].as_str().unwrap())?;
    if (c.bit(0)?, c.bit(1)?) != (true, false) {
        return Err(Error::Context);
    }
    assert_eq!(f["q0"], 1);
    assert_eq!(f["q1"], 0);
    assert_eq!(db.version() as u64, f["schema_version"]);
    let i = f["index"].as_u64().unwrap();
    assert_eq!(i, 1);
    let z = db.amplitude(1, "v", i)?;
    assert_eq!((z.re, z.im), (0., 1.));
    assert_eq!(f["amplitude"], serde_json::json!([0, 1]));
    assert_eq!(f["hits"], serde_json::json!([1]));
    assert_eq!(
        db.execute("one", &[])?,
        Output::Rows(vec![vm::Row::from([("@rid".into(), Value::Rid(1))])])
    );
    assert_eq!(db.execute("two", &[])?, Output::Rows(vec![]));
    Ok(())
}
#[test]
fn previous() -> Result<()> {
    check(include_str!("fixtures/phase2.json"))
}
#[test]
fn current() -> Result<()> {
    check(include_str!("fixtures/phase3.json"))
}

#[test]
fn reversed_bits_and_corrupt_block_fail() {
    let mut f: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/phase3.json")).unwrap();
    f["label"] = "10".into();
    assert_eq!(check(&f.to_string()), Err(Error::Context));
    f["label"] = "01".into();
    let b = &mut f["files"]["state.seg"][0];
    *b = (b.as_u64().unwrap() ^ 1).into();
    assert_eq!(check(&f.to_string()), Err(Error::Corrupt));
}
