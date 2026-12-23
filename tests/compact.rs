use yalqun::{
    dense::Complex128 as C,
    representation::{Observation, Payload, Representation},
    Input::{Scalar, State},
    *,
};
const SCHEMA: &str = "table T{stored v:statevector<10>}
query add(a:statevector<10>)=>T.insert(v:a)
query set(i:rid,a:statevector<10>)=>T(i).update(v:a)
query del(i:rid)=>T(i).delete()
query hot()=>T when probability(v,|0000000000>)>0.5 select @rid";
fn basis(j: usize) -> Vec<C> {
    let mut x = vec![C::default(); 1024];
    x[j] = 1.0.into();
    x
}
fn replace(db: &mut Database, j: usize) -> Result<Output> {
    db.execute(
        "set",
        &[("i", Scalar(Value::Rid(1))), ("a", State(&basis(j)))],
    )
}
#[test]
fn compact_cow_history_retention_and_migrations() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("src");
    let dest = dir.path().join("dest");
    let next = dir.path().join("next");
    let mut db = Database::open(&p)?;
    db.block_size(64)?;
    db.register(SCHEMA)?;
    db.execute("add", &[("a", State(&basis(0)))])?;
    db.retain(1, 2)?;
    let mut reader = db.reader()?;
    db.begin()?;
    replace(&mut db, 777)?;
    assert_eq!(db.compact_into(&dest), Err(Error::Conflict));
    assert!(matches!(db.reader(), Err(Error::Conflict)));
    db.rollback()?;
    replace(&mut db, 1)?;
    assert_eq!(db.branch(1, "v", 0)?, 2);
    for i in 2..20 {
        replace(&mut db, i)?;
    }
    let history = db.history(1, "v")?;
    assert_eq!(history.len(), 3);
    db.execute("add", &[("a", State(&basis(888)))])?;
    db.execute("del", &[("i", Scalar(Value::Rid(3)))])?;
    db.migration = Migration::Manual;
    db.register(&SCHEMA.replace("stored v:", "stored n:i64 default 3 stored v:"))?;
    assert_eq!(db.migrate_batch(1)?, 1);
    db.memory_budget(32);
    assert_eq!(db.compact_into(&dest), Err(Error::Budget));
    assert!(!dest.exists());
    db.memory_budget(1 << 20);
    db.compact_into(&dest)?;
    assert_eq!(db.compact_into(&dest), Err(Error::Conflict));
    for file in ["delta.wal", "state.seg"] {
        assert!(dest.join(file).metadata()?.len() < p.join(file).metadata()?.len());
    }
    assert!(dest.join("state.seg").metadata()?.len() < 24000);
    assert_eq!(reader.state(1, "v", None)?, basis(0));
    let mut clone = Database::open(&dest)?;
    assert_eq!(clone.pending_migrations(), 1);
    assert_eq!(clone.history(1, "v")?, history);
    assert_eq!(clone.state(1, "v", Some(history[0].0))?, basis(17));
    assert_eq!(clone.state(2, "v", Some(0))?, basis(0));
    assert_eq!(clone.state(1, "v", None)?, basis(19));
    assert_eq!(
        clone.execute_version(1, "hot", &[])?,
        db.execute("hot", &[])?
    );
    assert_eq!(
        clone.execute("add", &[("a", State(&basis(33)))])?,
        Output::Id(4)
    );
    replace(&mut clone, 20)?;
    let h2 = clone.history(1, "v")?;
    assert_eq!(h2[2].1, Some(history[2].0));
    clone.compact_into(&next)?;
    drop(clone);
    let mut db = Database::open(next)?;
    assert_eq!(db.history(1, "v")?, h2);
    assert_eq!(db.state(1, "v", None)?, basis(20));
    assert_eq!(db.state(4, "v", None)?, basis(33));
    assert_eq!(db.state(1, "v", Some(history[2].0))?, basis(19));
    Ok(())
}
#[test]
fn corrupted_source_is_never_published() -> Result<()> {
    use std::io::Write;
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(SCHEMA)?;
    db.execute("add", &[("a", State(&basis(0)))])?;
    std::fs::OpenOptions::new()
        .write(true)
        .open(d.path().join("state.seg"))?
        .write_all(&[3])?;
    let dest = d.path().join("out");
    assert_eq!(db.compact_into(&dest), Err(Error::Corrupt));
    assert!(!dest.exists());
    Ok(())
}
#[test]
fn scoped_payloads_and_attachments() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(
        "table T{stored x:observation<1>} query add(a:observation<1>)=>T.insert(x:a)
 query set(i:rid,a:observation<1>)=>T(i).update(x:a)
 query del(i:rid)=>T(i).delete() query read()=>T when probability(x,|1>)>0.5",
    )?;
    let obs = |i| Observation {
        data: Payload::Counts(1, [(i, 3)].into()),
        truncation: None,
    };
    db.execute("add", &[("a", Input::Observation(&obs(0)))])?;
    db.attach(1, "old", obs(0))?;
    let at = Scope::At(Context::basis("1")?);
    let hidden = Scope::At(Context::basis("0")?);
    db.execute_in(
        at,
        "set",
        &[
            ("i", Scalar(Value::Rid(1))),
            ("a", Input::Observation(&obs(1))),
        ],
    )?;
    db.execute_in(hidden, "del", &[("i", Scalar(Value::Rid(1)))])?;
    let dest = d.path().join("new");
    db.compact_into(&dest)?;
    let mut c = Database::open(dest)?;
    for s in [Scope::Auto, at, hidden] {
        assert_eq!(
            db.execute_in(s, "read", &[])?,
            c.execute_in(s, "read", &[])?
        );
    }
    assert_eq!(c.observation(1, "old", at)?.probability(0)?, 1.);
    assert!(matches!(
        c.observation(1, "old", hidden),
        Err(Error::NotFound)
    ));
    assert_eq!(c.observation_field(1, "x", at)?.probability(1)?, 1.);
    Ok(())
}
#[test]
fn concurrent_snapshots_are_frozen_and_read_only() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(SCHEMA)?;
    db.execute("add", &[("a", State(&basis(0)))])?;
    let shared = SharedDatabase::new(db);
    let mut r = shared.reader()?;
    assert_eq!(replace(&mut r, 5), Err(Error::ForbiddenWrite));
    assert_eq!(r.begin(), Err(Error::ForbiddenWrite));
    assert_eq!(
        r.compact_into(d.path().join("bad")),
        Err(Error::ForbiddenWrite)
    );
    let expected = r.execute("hot", &[])?;
    let barrier = std::sync::Barrier::new(5);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let mut reader = shared.reader().unwrap();
            let b = &barrier;
            let old = &expected;
            scope.spawn(move || {
                reader.configure_cache(0, Eviction::Lru);
                b.wait();
                for _ in 0..50 {
                    assert_eq!(&reader.execute("hot", &[]).unwrap(), old);
                    assert_eq!(reader.state(1, "v", None).unwrap(), basis(0));
                }
            });
        }
        barrier.wait();
        for i in 1..10 {
            shared
                .transaction(Scope::Global, |s| {
                    s.execute(
                        "set",
                        &[("i", Scalar(Value::Rid(1))), ("a", State(&basis(i)))],
                    )
                })
                .unwrap();
        }
    });
    assert_eq!(shared.reader()?.execute("hot", &[])?, Output::Rows(vec![]));
    assert_eq!(r.execute("hot", &[])?, expected);
    Ok(())
}

#[test]
fn observation_limit_and_replay() -> Result<()> {
    let d = tempfile::tempdir()?;
    let obs = |i| Observation {
        data: Payload::Counts(1, [(i, 3)].into()),
        truncation: None,
    };
    let charge = obs(0).memory_charge();
    let mut db = Database::open_with_observation_limit(d.path(), charge * 2)?;
    db.register(
        "table T{stored x:observation<1>} query add(a:observation<1>)=>T.insert(x:a)
 query set(i:rid,a:observation<1>)=>T(i).update(x:a)",
    )?;
    db.execute("add", &[("a", Input::Observation(&obs(0)))])?;
    let frozen = db.reader()?;
    db.begin()?;
    db.attach(1, "tmp", obs(1))?;
    assert_eq!(db.stats().observation_charge, charge * 2);
    db.rollback()?;
    assert_eq!(db.stats().observation_charge, charge);
    for i in 0..12 {
        db.execute(
            "set",
            &[
                ("i", Scalar(Value::Rid(1))),
                ("a", Input::Observation(&obs(i % 2))),
            ],
        )?;
        assert!(db.stats().observation_charge <= charge * 2);
    }
    assert_eq!(
        frozen
            .observation_field(1, "x", Scope::Auto)?
            .probability(0)?,
        1.
    );
    drop(frozen);
    db.attach(1, "ok", obs(0))?;
    let wal = db.stats().wal_bytes;
    assert_eq!(db.attach(1, "extra", obs(1)), Err(Error::Budget));
    assert_eq!(db.stats().wal_bytes, wal);
    drop(db);
    assert!(matches!(
        Database::open_with_observation_limit(d.path(), charge),
        Err(Error::Budget)
    ));
    let db = Database::open_with_observation_limit(d.path(), charge * 2)?;
    assert_eq!(db.stats().observation_charge, charge * 2);
    assert_eq!(
        db.observation_field(1, "x", Scope::Auto)?.probability(1)?,
        1.
    );
    Ok(())
}
#[test]
fn reduced_retention_preserves_active_reader_and_branch() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register(SCHEMA)?;
    db.execute("add", &[("a", State(&basis(0)))])?;
    db.retain(1, 3)?;
    replace(&mut db, 1)?;
    replace(&mut db, 2)?;
    let child = db.branch(1, "v", 0)?;
    let mut frozen = db.reader()?;
    db.retain(1, 0)?;
    assert_eq!(db.state(1, "v", Some(0)), Err(Error::NotFound));
    let dest = d.path().join("new");
    db.compact_into(&dest)?;
    let mut copy = Database::open(dest)?;
    assert_eq!(copy.history(1, "v")?.len(), 1);
    assert_eq!(copy.state(child, "v", None)?, basis(0));
    assert_eq!(frozen.state(1, "v", Some(0))?, basis(0));
    Ok(())
}

#[test]
fn incomplete_checkpoint_and_deleted_reference() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register("table T {stored parent:ref} query add(p:rid)=>T.insert(parent:p) query del(id:rid)=>T(id).delete()")?;
    for i in 1..=3 {
        db.execute_in(Scope::Global, "add", &[("p", Scalar(Value::Rid(i)))])?;
    }
    db.execute_in(Scope::Global, "del", &[("id", Scalar(Value::Rid(2)))])?;
    let dest = d.path().join("new");
    db.compact_into(&dest)?;
    let mut copy = Database::open(&dest)?;
    for engine in [&mut db, &mut copy] {
        assert_eq!(
            engine.execute_in(Scope::Global, "add", &[("p", Scalar(Value::Rid(2)))]),
            Err(Error::Conflict)
        );
    }
    drop(copy);
    let wal = dest.join("delta.wal");
    let saved = std::fs::read(&wal)?;
    let frame = 16 + u32::from_le_bytes(saved[4..8].try_into().unwrap()) as usize;
    for size in [frame, saved.len() - 1] {
        std::fs::write(&wal, &saved[..size])?;
        assert!(matches!(Database::open(&dest), Err(Error::Corrupt)));
        assert_eq!(wal.metadata()?.len(), size as u64);
    }
    std::fs::write(&wal, saved)?;
    let mut db = Database::open(&dest)?;
    assert_eq!(
        db.execute_in(Scope::Global, "add", &[("p", Scalar(Value::Rid(1)))])?,
        Output::Id(4)
    );
    Ok(())
}
