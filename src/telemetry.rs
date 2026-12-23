//! Allocation traffic on the calling thread and system-wide block device traffic.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    collections::BTreeMap,
};

#[derive(Clone, Copy, Default, Debug)]
pub struct Allocations {
    pub calls: u64,
    pub bytes: u64,
}
thread_local! {
    static LARGEST:Cell<usize>=const{Cell::new(0)};
    static TOTAL: Cell<Option<Allocations>> = const { Cell::new(None) };
}
/// Install in the final executable with #[global_allocator] to enable accounting.
pub struct TrackingAllocator;
fn record(p: *mut u8, size: usize) -> *mut u8 {
    if !p.is_null() {
        let _ = LARGEST.try_with(|x| x.set(x.get().max(size)));
        let _ = TOTAL.try_with(|c| {
            let old = c.get().unwrap_or_default();
            c.set(Some(Allocations {
                calls: old.calls.saturating_add(1),
                bytes: old.bytes.saturating_add(size as u64),
            }));
        });
    }
    p
}
// SAFETY: all operations forward the original pointer and layout unmodified to
// System. Counter updates use only constant-initialized, non-dropping TLS.
unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        record(unsafe { System.alloc(l) }, l.size())
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        record(unsafe { System.alloc_zeroed(l) }, l.size())
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        record(unsafe { System.realloc(p, l, n) }, n)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
impl Allocations {
    /// Largest individual request since the previous call on this thread.
    pub fn take_largest() -> usize {
        LARGEST.try_with(|v| v.replace(0)).unwrap_or_default()
    }
    pub fn current() -> Option<Self> {
        TOTAL.try_with(Cell::get).ok().flatten()
    }
    pub fn since(before: Option<Self>) -> Option<Self> {
        let old = before.unwrap_or_default();
        let new = Self::current()?;
        Some(Self {
            calls: new.calls.checked_sub(old.calls)?,
            bytes: new.bytes.checked_sub(old.bytes)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Traffic {
    pub read_bytes: u64,
    pub write_bytes: u64,
}
pub type Devices = BTreeMap<String, Traffic>;
/// Exclude missing devices and reset counters. Never sum layered devices.
pub fn delta(before: &Devices, after: Devices) -> Devices {
    after
        .into_iter()
        .filter_map(|(name, new)| {
            let old = before.get(&name)?;
            Some((
                name,
                Traffic {
                    read_bytes: new.read_bytes.checked_sub(old.read_bytes)?,
                    write_bytes: new.write_bytes.checked_sub(old.write_bytes)?,
                },
            ))
        })
        .collect()
}
#[cfg(windows)]
pub fn devices() -> Devices {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::System::{
        Ioctl::{DISK_PERFORMANCE, IOCTL_DISK_PERFORMANCE},
        IO::DeviceIoControl,
    };
    (0..32)
        .filter_map(|id| {
            let name = format!("PhysicalDrive{id}");
            let file = std::fs::OpenOptions::new()
                .access_mode(0)
                .share_mode(3)
                .open(format!(r"\\.\{name}"))
                .ok()?;
            // SAFETY: DISK_PERFORMANCE contains only integers and integer arrays.
            let mut perf: DISK_PERFORMANCE = unsafe { std::mem::zeroed() };
            let len = std::mem::size_of_val(&perf) as u32;
            let mut returned = 0;
            // SAFETY: synchronous metadata query, live file and exclusive typed output buffer.
            let ok = unsafe {
                DeviceIoControl(
                    file.as_raw_handle(),
                    IOCTL_DISK_PERFORMANCE,
                    std::ptr::null(),
                    0,
                    std::ptr::from_mut(&mut perf).cast(),
                    len,
                    &mut returned,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 || returned < len {
                return None;
            }
            Some((
                name,
                Traffic {
                    read_bytes: perf.BytesRead.try_into().ok()?,
                    write_bytes: perf.BytesWritten.try_into().ok()?,
                },
            ))
        })
        .collect()
}
#[cfg(target_os = "linux")]
pub fn devices() -> Devices {
    std::fs::read_to_string("/proc/diskstats")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let name = fields.nth(2)?;
            let read_bytes = fields.nth(2)?.parse::<u64>().ok()?.checked_mul(512)?;
            let write_bytes = fields.nth(3)?.parse::<u64>().ok()?.checked_mul(512)?;
            Some((
                name.to_owned(),
                Traffic {
                    read_bytes,
                    write_bytes,
                },
            ))
        })
        .collect()
}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn devices() -> Devices {
    Devices::new()
}
