use yalqun::{dense::Complex128 as C, *};
#[test]
fn bounded() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut db = Database::open(tmp.path())?;
    db.block_size(4)?;
    db.register("table T{stored v:statevector<8>} query add(a:statevector<8>)=>T.insert(v:a)")?;
    db.insert_stream(Scope::Global, "add", [C::from(0.0625); 256])?;
    let req = Ranking {
        k: 3,
        lowest: false,
        min_probability: 0.0,
        mask: 1,
        pattern: 1,
    };
    db.memory_budget(256);
    assert!(matches!(db.top_k(1, "v", req), Err(Error::Budget)));
    db.memory_budget(320);
    assert_eq!(db.state(1, "v", None), Err(Error::Budget));
    let r = db.top_k(1, "v", req)?;
    assert_eq!((r.scanned, r.reads), (256, 64));
    assert_eq!(r.entries.iter().map(|v| v.0).collect::<Vec<_>>(), [1, 3, 5]);
    assert_eq!(r.omitted, 253.0 / 256.0);
    Ok(())
}
