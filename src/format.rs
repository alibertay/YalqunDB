//! Immutable file contract. A catalog revision is independent of these versions.
use super::*;
pub(super) const CURRENT: [u8; 4] = *b"YQ02";
pub(super) const LEGACY: [u8; 4] = *b"YQ01";
const NAME: &str = "yalqun.manifest";
const LENGTH: usize = 24;
fn bytes() -> [u8; LENGTH] {
    let mut b = [0; LENGTH];
    b[..4].copy_from_slice(b"YQMF");
    for (chunk, x) in b[4..16]
        .chunks_exact_mut(2)
        .zip([1u16, 2, 1, 1, 0x4c45, LENGTH as u16])
    {
        chunk.copy_from_slice(&x.to_le_bytes());
    }
    b[16..20].copy_from_slice(&1u32.to_le_bytes());
    let crc = crc32fast::hash(&b[..20]);
    b[20..].copy_from_slice(&crc.to_le_bytes());
    b
}
pub(super) fn sync_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(if path.as_os_str().is_empty() {
        Path::new(".")
    } else {
        path
    })?
    .sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}
pub(super) fn publish(dir: &Path) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(&bytes())?;
    f.as_file().sync_all()?;

    #[cfg(test)]
    super::faults::hit("manifest_ready");
    #[cfg(not(windows))]
    f.persist_noclobber(dir.join(NAME)).map_err(|e| e.error)?;
    #[cfg(windows)]
    {
        // Clear the temporary attribute and close the handle before publication.
        let path = f.into_temp_path().keep().map_err(|e| e.error)?;
        if let Err(e) = publish_path(&path, &dir.join(NAME)) {
            let _ = std::fs::remove_file(path);
            return Err(e);
        }
    }
    #[cfg(test)]
    super::faults::hit("manifest_published");

    sync_dir(dir)
}
pub(super) fn inspect(dir: &Path) -> Result<Option<[u8; 4]>> {
    let manifest = dir.join(NAME);
    let wal = dir.join("delta.wal").try_exists()?;
    let seg = dir.join("state.seg").try_exists()?;
    if manifest.try_exists()? {
        let mut f = File::open(manifest)?;
        if f.metadata()?.len() != LENGTH as u64 {
            return Err(Error::Corrupt);
        }
        let mut b = [0; LENGTH];
        f.read_exact(&mut b)?;
        if &b[..4] != b"YQMF" || crc32fast::hash(&b[..20]).to_le_bytes() != b[20..] {
            return Err(Error::Corrupt);
        }
        if b != bytes() {
            return Err(Error::Unsupported);
        }
        if !wal || !seg {
            return Err(Error::Corrupt);
        }
        return Ok(Some(CURRENT));
    }
    match (wal, seg) {
        (true, true) => Ok(Some(LEGACY)),
        (false, false) => Ok(None),
        _ => Err(Error::Corrupt),
    }
}
/// Avoid constructing a potentially unbounded serialized batch before checking it.
#[derive(Default)]
pub(super) struct Payload(pub Vec<u8>);
impl Write for Payload {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > MAX_FRAME - self.0.len() {
            return Err(std::io::Error::other("frame capacity"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Publish within the same parent. Never request cross-volume copying.
#[cfg(windows)]
pub(super) fn publish_path(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};
    let wide = |path: &Path| -> Result<Vec<u16>> {
        let mut s: Vec<_> = path.as_os_str().encode_wide().collect();
        if s.contains(&0) {
            return Err(Error::Type);
        }
        s.push(0);
        Ok(s)
    };
    let (old, new) = (wide(from)?, wide(to)?);
    // SAFETY: both buffers are live, NUL terminated UTF-16 for this synchronous call.
    if unsafe { MoveFileExW(old.as_ptr(), new.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
        let error = std::io::Error::last_os_error();
        if to.try_exists()? {
            return Err(Error::Conflict);
        }
        return Err(error.into());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub(super) fn publish_path(from: &Path, to: &Path) -> Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE).map_err(|e| {
        if e == rustix::io::Errno::EXIST {
            Error::Conflict
        } else {
            std::io::Error::from(e).into()
        }
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(super) fn publish_path(from: &Path, to: &Path) -> Result<()> {
    if to.try_exists()? {
        return Err(Error::Conflict);
    }
    std::fs::rename(from, to)?;
    Ok(())
}

#[test]
fn competing_destination_survives() -> Result<()> {
    let d = tempfile::tempdir()?;
    let source = d.path().join("Yalqun-çalışma");
    let dest = d.path().join("çıktı");
    std::fs::create_dir(&source)?;
    std::fs::create_dir(&dest)?;
    std::fs::write(source.join("marker"), b"test")?;
    assert_eq!(publish_path(&source, &dest), Err(Error::Conflict));
    assert!(source.join("marker").exists());
    assert!(!dest.join("marker").exists());
    Ok(())
}
