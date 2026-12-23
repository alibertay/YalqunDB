#[global_allocator]
static ALLOCATOR: yalqun::telemetry::TrackingAllocator = yalqun::telemetry::TrackingAllocator;
use std::time::Instant;
use yalqun::{
    dense::Complex128 as C,
    representation::{Representation, State as Repr},
    *,
};
fn bench(name: &str, n: usize, mut f: impl FnMut()) {
    let mut t = Vec::with_capacity(n);
    let devices = telemetry::devices();
    let mark = telemetry::Allocations::current();
    for _ in 0..n {
        let start = Instant::now();
        f();
        t.push(start.elapsed().as_nanos() as u64)
    }
    let alloc = telemetry::Allocations::since(mark).expect("installed tracking allocator");
    let traffic = telemetry::delta(&devices, telemetry::devices())
        .into_iter()
        .map(|(device, v)| format!("{device}:{}:{}", v.read_bytes, v.write_bytes))
        .collect::<Vec<_>>()
        .join("|");
    t.sort_unstable();
    let p = |k: usize| t[(n * k).div_ceil(1000) - 1];
    println!(
        "{name},{n},{},{},{},{},{},{},{},{traffic}",
        p(500),
        p(950),
        p(990),
        p(999),
        n as f64 * 1e9 / t.iter().sum::<u64>() as f64,
        alloc.calls,
        alloc.bytes
    );
}
fn main() -> Result<()> {
    println!("workload,n,p50_ns,p95_ns,p99_ns,p999_ns,ops_s,allocation_calls,allocated_bytes,devices_read_write");
    let mut d = vec![C::default(); 65536];
    d[55555] = 1.0.into();
    let sparse = [(55555, C::from(1.))].into();
    for (name, r) in [
        ("dense", Repr::Dense(&d)),
        ("sparse", Repr::Sparse(16, &sparse)),
    ] {
        r.validate()?;
        bench(name, 2000, || {
            for _ in 0..256 {
                std::hint::black_box(r.probability(std::hint::black_box(55555)).unwrap());
            }
        })
    }
    let dir = tempfile::tempdir()?;
    let mut db = Database::open(dir.path())?;
    db.register(&format!(
        "{} query ten()=>Experiment when probability(state,|10>)>=0.2",
        include_str!("experiment.yql")
    ))?;
    for _ in 0..256 {
        db.execute(
            "save",
            &[
                ("state", Input::State(&[0.5.into(); 4])),
                ("threshold", Input::Scalar(Value::Prob(0.2))),
            ],
        )?;
    }
    for (name, size) in [("uncached", 0), ("warm", 512)] {
        db.configure_cache(size, Eviction::Lru);
        db.execute("ten", &[])?;
        bench(name, 1000, || {
            std::hint::black_box(db.execute("ten", &[]).unwrap());
        });
    }
    Ok(())
}
