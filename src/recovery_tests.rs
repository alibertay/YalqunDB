//! Only built into the Rust unit test harness, never into a library or wheel.
use super::*;
use std::{cell::RefCell, process::Command};

// A concurrent fork can retain another test's WAL lock until exec, even with
// close-on-exec. Keep child launches and close/reopen sequences disjoint.
pub(super) static RECOVERY_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

thread_local! {static POINT:RefCell<String>=const{RefCell::new(String::new())};}
fn at(name: &str) -> bool {
    POINT.with(|x| x.borrow().as_str() == name)
}
pub(super) fn hit(name: &str) {
    if at(name) {
        std::process::exit(86)
    }
}
pub(super) struct FaultWriter<'a>(pub &'a mut File, pub bool);
impl Write for FaultWriter<'_> {
    fn write(&mut self, frame: &[u8]) -> std::io::Result<usize> {
        if !self.1 {
            hit("before_write");
            self.1 = true;
            if at("short") || at("partial") || at("enospc") || at("eio") {
                let size = frame.len() / 2;
                self.0.write_all(&frame[..size])?;
                return Ok(size);
            }
        } else {
            hit("partial");
            if at("enospc") {
                return Err(std::io::Error::from_raw_os_error(if cfg!(windows) {
                    112
                } else {
                    28
                }));
            }
            if at("eio") {
                return Err(std::io::Error::from_raw_os_error(if cfg!(windows) {
                    1117
                } else {
                    5
                }));
            }
        }
        self.0.write(frame)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}
impl FaultWriter<'_> {
    pub fn sync_all(&self) -> std::io::Result<()> {
        self.0.sync_all()
    }
}
pub(super) fn sync_point() -> std::io::Result<()> {
    hit("before_sync");
    if at("sync_error") {
        return Err(std::io::Error::other("injected sync failure"));
    }
    Ok(())
}
fn ack(i: usize) {
    println!("YQ_ACK_{i}");
    std::io::stdout().flush().unwrap()
}
fn child(path: &Path, name: &str) -> Result<()> {
    let mut db = Database::open(path.join("src"))?;
    db.register(include_str!("../examples/experiment.yql"))?;
    let add = |db: &mut Database, i: usize| {
        let mut state = [Complex128::default(); 4];
        state[i] = 1.0.into();
        db.execute(
            "save",
            &[
                ("state", Input::State(&state)),
                ("threshold", Input::Scalar(Value::Prob(0.5))),
            ],
        )
    };
    add(&mut db, 0)?;
    ack(1);
    POINT.with(|x| *x.borrow_mut() = name.into());
    if name.starts_with("snapshot") {
        db.snapshot(path.join("out"))?;
    } else if name.starts_with("manifest")
        || name.starts_with("checkpoint")
        || name.contains("rename")
        || name == "staging_released"
    {
        db.compact_into(path.join("out"))?;
    } else {
        let result = db.transaction(|db| {
            add(db, 1)?;
            add(db, 0)?;
            Ok(())
        });
        if matches!(name, "enospc" | "eio" | "sync_error") {
            assert_eq!(result, Err(Error::CommitUnknown));
            assert_eq!(add(&mut db, 0), Err(Error::CommitUnknown));
            return Ok(());
        }
        result?;
        hit("before_ack");
        ack(2);
        hit("after_ack");
    }
    Ok(())
}
fn verify(path: &Path) -> Result<usize> {
    let mut db = Database::open(path)?;
    let rows = |db: &mut Database, x| {
        db.execute("by_probability", &[("min", Input::Scalar(Value::Prob(x)))])
    };
    let Output::Rows(all) = rows(&mut db, 0.)? else {
        panic!()
    };
    let count = all.len();
    assert!(count == 1 || count == 3);
    let indexed = rows(&mut db, 0.5)?;
    db.scan = true;
    assert_eq!(indexed, rows(&mut db, 0.5)?);
    let expected: Vec<_> = if count == 1 { vec![1] } else { vec![1, 3] };
    assert_eq!(
        indexed,
        Output::Rows(
            expected
                .into_iter()
                .map(|i| Row::from([("@rid".into(), Value::Rid(i))]))
                .collect()
        )
    );
    for i in 1..=count {
        assert_eq!(
            db.amplitude(i as u64, "state", u64::from(i == 2))?,
            1.0.into()
        );
    }
    Ok(count)
}

#[test]
fn process_matrix() -> Result<()> {
    let _guard = RECOVERY_TEST.lock().unwrap();
    if let Ok(name) = std::env::var("YQ_UNIT_CHILD") {
        // Only use an empty sandbox provisioned by our parent test.
        let dir = std::env::current_dir()?;
        assert!(dir.join("sandbox.marker").is_file() && !dir.join("src").exists());
        return child(&dir, &name);
    }
    for point in [
        "segment_synced",
        "before_write",
        "partial",
        "before_sync",
        "synced",
        "before_ack",
        "after_ack",
        "short",
        "enospc",
        "eio",
        "sync_error",
        "snapshot_ready",
        "snapshot_published",
        "manifest_ready",
        "manifest_published",
        "checkpoint_written",
        "checkpoint_synced",
        "before_rename",
        "after_rename",
        "staging_released",
    ] {
        let tmp = tempfile::tempdir()?;
        File::create_new(tmp.path().join("sandbox.marker"))?;
        let out = Command::new(std::env::current_exe()?)
            .current_dir(tmp.path())
            .args(["--exact", "storage::faults::process_matrix", "--nocapture"])
            .env("YQ_UNIT_CHILD", point)
            .output()?;
        let log = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            out.status.code(),
            Some(
                if matches!(point, "short" | "enospc" | "eio" | "sync_error") {
                    0
                } else {
                    86
                }
            ),
            "{point} {log} {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(log.contains("YQ_ACK_1"));
        let ack = log.contains("YQ_ACK_2");
        let src = tmp.path().join("src");
        let n = verify(&src)?;
        assert_eq!(verify(&src)?, n);
        if ack || matches!(point, "synced" | "before_ack") {
            assert_eq!(n, 3)
        }
        if matches!(
            point,
            "before_write" | "partial" | "enospc" | "eio" | "segment_synced"
        ) {
            assert_eq!(n, 1)
        }
        let dest = tmp.path().join("out");
        assert_eq!(
            dest.exists(),
            matches!(
                point,
                "after_rename" | "staging_released" | "snapshot_published"
            )
        );
        if dest.exists() {
            assert_eq!(verify(&dest)?, 1);
            assert_eq!(verify(&dest)?, 1)
        }
        println!(
            "point={point} confirmed={} recovered={n} published={}",
            if ack { 3 } else { 1 },
            dest.exists()
        );
    }
    Ok(())
}

#[test]
fn sampled_update_replays_recorded_context() -> Result<()> {
    let _guard = RECOVERY_TEST.lock().unwrap();
    let tmp = tempfile::tempdir()?;
    let path = tmp.path();
    let mut db = Database::open(path)?;
    db.register(include_str!("../examples/experiment.yql"))?;
    let state = [Complex128::new(0.5, 0.); 4];
    db.execute(
        "save",
        &[
            ("state", Input::State(&state)),
            ("threshold", Input::Scalar(Value::Prob(0.5))),
        ],
    )?;
    let wal = path.join("delta.wal");
    drop(db);
    let before = std::fs::read(&wal)?;
    let mut db = Database::open(path)?;
    db.sample_context(1, "state", 7)?;
    drop(db);
    assert_eq!(std::fs::read(&wal)?, before);
    let mut db = Database::open(path)?;
    let (ctx, _) = db.when_sample(
        1,
        "state",
        "change_threshold",
        &[
            ("id", Input::Scalar(Value::Rid(1))),
            ("value", Input::Scalar(Value::Prob(0.1))),
        ],
        19,
    )?;
    drop(db);
    let committed = std::fs::read(&wal)?;
    assert_ne!(committed, before);
    for _ in 0..2 {
        let (_, image) = Store::open(path)?;
        assert_eq!(image.rows[&1]["#sample:state"], Value::Rid(ctx.index));
        let mut db = Database::open(path)?;
        for label in ["00", "01", "10", "11"] {
            let result = db.execute_in(Scope::At(Context::basis(label)?), "selected_runs", &[])?;
            let Output::Rows(rows) = result else { panic!() };
            assert_eq!(rows.len(), usize::from(ctx.label() == label));
        }
        drop(db);
        assert_eq!(std::fs::read(&wal)?, committed);
    }
    Ok(())
}

#[test]
fn interrupted_legacy_conversion() -> Result<()> {
    let _guard = RECOVERY_TEST.lock().unwrap();
    if std::env::var_os("YQ_LEGACY_CHILD").is_some() {
        let dir = std::env::current_dir()?;
        assert!(dir.join("sandbox.marker").is_file() && !dir.join("out").exists());
        let mut db = Database::open(dir.join("legacy"))?;
        POINT.with(|x| *x.borrow_mut() = "checkpoint_synced".into());
        db.compact_into(dir.join("out"))?;
        panic!("expected process exit");
    }
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let src = dir.join("legacy");
    std::fs::create_dir(&src)?;
    File::create_new(dir.join("sandbox.marker"))?;
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../tests/fixtures/phase2.json")).unwrap();
    let files = ["delta.wal", "state.seg"].map(|name| {
        (
            src.join(name),
            serde_json::from_value::<Vec<u8>>(fixture["files"][name].clone()).unwrap(),
        )
    });
    for (path, bytes) in &files {
        std::fs::write(path, bytes)?;
    }
    let status = Command::new(std::env::current_exe()?)
        .current_dir(dir)
        .args(["--exact", "storage::faults::interrupted_legacy_conversion"])
        .env("YQ_LEGACY_CHILD", "1")
        .status()?;
    assert_eq!(status.code(), Some(86));
    assert!(!dir.join("out").exists());
    for _ in 0..2 {
        let mut db = Database::open(&src)?;
        assert_eq!(db.amplitude(1, "v", 1)?, Complex128::i());
    }
    let dest = dir.join("retry");
    Database::open(&src)?.compact_into(&dest)?;
    assert!(dest.join("yalqun.manifest").is_file());
    assert_eq!(Database::open(dest)?.amplitude(1, "v", 1)?, Complex128::i());
    assert!(!src.join("yalqun.manifest").exists());
    for (path, bytes) in files {
        assert_eq!(std::fs::read(path)?, bytes);
    }
    Ok(())
}
