use yalqun::{telemetry::*, *};
#[global_allocator]
static ALLOCATOR: TrackingAllocator = TrackingAllocator;
#[test]
fn profile_distinguishes_bytes_and_resets() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    db.register(
        "table T{stored x:i64} query add(a:i64)=>T.insert(x:a) query read()=>T when true select x",
    )?;
    db.execute("add", &[("a", Input::Scalar(Value::Int(7)))])?;
    let (_, profile) = db.profile(Scope::Auto, "read", &[])?;
    let alloc = profile.allocations.unwrap();
    assert!(alloc.calls > 0 && alloc.bytes > 0);
    assert_eq!(profile.bytes_read, 0);
    eprintln!("{profile:?}");
    let sample = |r| {
        Devices::from([(
            "demo".into(),
            Traffic {
                read_bytes: r,
                write_bytes: 1,
            },
        )])
    };
    assert!(delta(&sample(3), sample(1)).is_empty());
    assert_eq!(delta(&sample(3), sample(4))["demo"].read_bytes, 1);
    assert!(delta(&sample(1), Devices::new()).is_empty());
    Ok(())
}
#[test]
fn allocation_counts_are_local() {
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|s| {
        s.spawn(|| {
            barrier.wait();
            std::hint::black_box(vec![42u8; 1 << 20]);
            barrier.wait();
        });
        let mark = Allocations::current();
        barrier.wait();
        barrier.wait();
        assert!(Allocations::since(mark).unwrap().bytes < 1 << 20);
    });
}
