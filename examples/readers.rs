//! Controlled reader groups. Each sample starts with an empty local cache.
use rand::{rngs::StdRng, Rng, SeedableRng};
use serde_json::json;
use std::{sync::Barrier, time::Instant};
use yalqun::{
    dense::Complex128 as C,
    quantum::{Basis, Operation},
    telemetry::*,
    *,
};
#[global_allocator]
static ALLOC: TrackingAllocator = TrackingAllocator;
const N: usize = 1 << 20;
const BUDGET: usize = 2 * (4096 * 16 + 4);
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    let mut db = Database::open(&args[1])?;
    db.memory_budget(BUDGET);
    if args[2] == "prepare" {
        if db.version() != 0 {
            return Err(Error::Conflict);
        }
        db.block_size(4096)?;
        db.register(
            "table T{stored v:statevector<20>} query add(a:statevector<20>)=>T.insert(v:a)",
        )?;
        for id in 1..=8u64 {
            let half = |phase: f64| {
                let mut rng = StdRng::seed_from_u64(20261222 + id);
                (0..N / 2).map(move |_| C::from_polar(1. / 1024., rng.gen_range(-3.0..3.0) + phase))
            };
            db.insert_stream(Scope::Global, "add", half(0.).chain(half(id as f64 / 4.)))?;
        }
        println!("{}", json!({"records":8,"bytes_each":N*16}));
    } else {
        let count: usize = args[2].parse().unwrap();
        let same = args[3] == "same";
        let rounds = if args[4] == "total" { 32 / count } else { 8 };
        let gate = Barrier::new(count);
        Allocations::take_largest();
        let start = Instant::now();
        let readers = (0..count)
            .map(|_| db.reader())
            .collect::<Result<Vec<_>>>()?;
        let setup = start.elapsed().as_nanos() as u64;
        let setup_max = Allocations::take_largest();
        let start = Instant::now();
        let mut times = vec![];
        let mut reads = 0;
        let mut coalesced = 0;
        let mut allocations = vec![];
        std::thread::scope(|s| {
            let mut tasks = vec![];
            for (i, mut reader) in readers.into_iter().enumerate() {
                let id = if same { 1 } else { i as u64 + 1 };
                let b = &gate;
                tasks.push(s.spawn(move || {
                    Allocations::take_largest();
                    let mark = Allocations::current();
                    let op = Operation::Marginal(vec![19], Basis::X, 0);
                    let mut samples = Vec::with_capacity(rounds);
                    for _ in 0..rounds {
                        reader.configure_cache(128, Eviction::Lru);
                        b.wait();
                        let now = Instant::now();
                        let value = reader.inspect(id, "v", &op);
                        samples.push((now.elapsed().as_nanos() as u64, value));
                    }
                    let largest = Allocations::take_largest();
                    let bytes = Allocations::since(mark).unwrap().bytes;
                    let times: Vec<_> = samples
                        .into_iter()
                        .map(|(ns, v)| {
                            let Value::Prob(p) = v.unwrap() else { panic!() };
                            assert!((p - (1. + (id as f64 / 4.).cos()) / 2.).abs() < 1e-12);
                            ns
                        })
                        .collect();
                    (times, reader.stats(), largest, bytes)
                }));
            }
            for task in tasks {
                let (samples, stats, largest, bytes) = task.join().unwrap();
                assert!(largest < N * 16);
                times.extend(samples);
                reads += stats.state_reads;
                coalesced += stats.coalesced;
                allocations.push(json!({"max_request":largest,"traffic":bytes}));
            }
        });
        let elapsed = start.elapsed().as_secs_f64();
        times.sort_unstable();
        assert_eq!(reads, (times.len() as u64 - coalesced) * 256);
        if !same {
            assert_eq!(coalesced, 0)
        }
        println!(
            "{}",
            json!({"readers":count,"records":args[3],"work":args[4],"operations":times.len(),"reader_setup_ns":setup,"setup_max_request":setup_max,"wall_s":elapsed,"ops_s":times.len() as f64/elapsed,"p50_ns":times[(times.len()-1)/2],"p99_ns":times[(99*times.len()).div_ceil(100)-1],"samples_ns":times,"blocks":reads,"coalesced":coalesced,"allocations":allocations,"buffer_budget_per_reader":BUDGET})
        );
    }
    std::io::stdin().read_line(&mut input)?;
    Ok(())
}
