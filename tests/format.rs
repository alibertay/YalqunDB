use std::fs;
use yalqun::*;
#[test]
fn reject_before_modifying_files() -> Result<()> {
    let d = tempfile::tempdir()?;
    let p = d.path();
    let mut db = Database::open(p)?;
    db.register_file("examples/bell.yql")?;
    drop(db);
    let manifest = p.join("yalqun.manifest");
    let wal = p.join("delta.wal");
    let original = fs::read(&manifest)?;
    let mut log = fs::read(&wal)?;
    log.extend(b"YQ");
    fs::write(&wal, &log)?;
    for i in [4, 6, 8, 10, 12, 16] {
        let mut bad = original.clone();
        bad[i] ^= 8;
        let crc = crc32fast::hash(&bad[..20]);
        bad[20..].copy_from_slice(&crc.to_le_bytes());
        fs::write(&manifest, &bad)?;
        assert!(matches!(Database::open(p), Err(Error::Unsupported)));
        assert_eq!(fs::read(&wal)?, log);
        assert_eq!(fs::read(&manifest)?, bad);
    }
    for n in [0, 4, 23, 24, 25] {
        let mut bad = original.clone();
        bad[20] ^= 1;
        bad.resize(n, 0);
        fs::write(&manifest, &bad)?;
        assert!(matches!(Database::open(p), Err(Error::Corrupt)));
    }
    fs::remove_file(&manifest)?;
    assert!(matches!(Database::open(p), Err(Error::Corrupt)));
    fs::write(manifest, original)?;
    assert_eq!(Database::open(p)?.version(), 1);
    assert_eq!(fs::metadata(&wal)?.len(), log.len() as u64 - 2);
    Ok(())
}
#[test]
fn length_and_crc_fail_closed() -> Result<()> {
    let d = tempfile::tempdir()?;
    let p = d.path();
    let mut db = Database::open(p)?;
    for _ in 0..3 {
        db.register_file("examples/bell.yql")?;
    }
    drop(db);
    let wal = p.join("delta.wal");
    let log = fs::read(&wal)?;
    for j in [8, log.len() / 2, log.len() - 1] {
        let mut bad = log.clone();
        bad[j] ^= 8;
        fs::write(&wal, &bad)?;
        assert!(matches!(Database::open(p), Err(Error::Corrupt)));
        assert_eq!(fs::read(&wal)?, bad);
    }
    let mut bad = log;
    bad[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    let crc = crc32fast::hash(&bad[..8]);
    bad[8..12].copy_from_slice(&crc.to_le_bytes());
    fs::write(&wal, &bad)?;
    assert!(matches!(Database::open(p), Err(Error::Corrupt)));
    assert_eq!(fs::read(&wal)?, bad);
    Ok(())
}

#[test]
fn partial_header_must_be_a_possible_prefix() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut db = Database::open(d.path())?;
    db.register_file("examples/bell.yql")?;
    drop(db);
    let path = d.path().join("delta.wal");
    let wal = fs::read(&path)?;
    for n in 8..12 {
        let mut bytes = wal.clone();
        bytes.extend(&wal[..n]);
        let last = bytes.last_mut().unwrap();
        *last ^= 128;
        fs::write(&path, &bytes)?;
        assert!(matches!(Database::open(d.path()), Err(Error::Corrupt)));
        assert_eq!(fs::read(&path)?, bytes);
    }
    Ok(())
}
