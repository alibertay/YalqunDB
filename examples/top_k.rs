use yalqun::{dense::Complex128 as C, *};
fn main() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut db = Database::open(tmp.path())?;
    db.block_size(65536)?;
    db.register("table T{stored v:statevector<26>} query add(a:statevector<26>)=>T.insert(v:a)")?;
    db.memory_budget(4 << 20);
    db.insert_stream(
        Scope::Global,
        "add",
        (0..1 << 26).map(|_| C::from(1.0 / 8192.0)),
    )?;
    let r = db.top_k(
        1,
        "v",
        Ranking {
            k: 32,
            lowest: false,
            min_probability: 0.0,
            mask: 0,
            pattern: 0,
        },
    )?;
    assert_eq!(r.entries.last().unwrap().0, 31);
    assert_eq!(r.scanned, 1 << 26);
    println!(
        "scanned={} reads={} elapsed_ns={} represented={}",
        r.scanned, r.reads, r.duration_ns, r.represented
    );
    Ok(())
}
