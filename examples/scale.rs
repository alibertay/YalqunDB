//! Synthetic state source. The engine receives only an iterator of amplitudes.
use rand::{rngs::StdRng, Rng, SeedableRng};
use serde_json::json;
use std::time::Instant;
use yalqun::{
    dense::Complex128 as C,
    quantum::{Basis, Observable, Operation, Pauli},
    telemetry::*,
    *,
};
#[global_allocator]
static ALLOC: TrackingAllocator = TrackingAllocator;
const BLOCK: usize = 4096;
const BUDGET: usize = 2 * (16 * BLOCK + 4);
fn values(seed: u64, n: usize) -> impl Iterator<Item = C> {
    let mut rng = StdRng::seed_from_u64(seed);
    (0..n).map(move |_| C::new(rng.gen_range(-1.0..1.), rng.gen_range(-1.0..1.)))
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let dir = &args[1];
    let q: u8 = args[2].parse().unwrap();
    if ![20, 24, 26].contains(&q) {
        return Err(Error::Dimension);
    }
    let op = &args[3];
    let seed: u64 = args[4].parse().unwrap();
    let n = 1usize << q;
    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    let io_open = devices();
    Allocations::take_largest();
    let mark_open = Allocations::current();
    let clock = Instant::now();
    let mut db = Database::open(dir)?;
    let open_ns = clock.elapsed().as_nanos() as u64;
    db.configure_cache(0, Eviction::Lru);
    db.memory_budget(BUDGET);
    let (before, mark) = if op == "open" {
        (io_open, mark_open)
    } else {
        let before = devices();
        Allocations::take_largest();
        (before, Allocations::current())
    };
    let start = Instant::now();
    let mut z_reference = None;
    let result = match op.as_str() {
        "generate" => {
            if db.version() != 0 {
                return Err(Error::Conflict);
            }
            db.block_size(BLOCK)?;
            db.register(&format!(
                "table T{{stored v:statevector<{q}>}} query add(a:statevector<{q}>)=>T.insert(v:a)"
            ))?;
            let mut norm = 0.;
            let mut carry = 0.;
            let mut first_half = 0.;
            for (i, x) in values(seed, n).enumerate() {
                let y = x.norm_sqr() - carry;
                let next = norm + y;
                carry = (next - norm) - y;
                norm = next;
                if i == n / 2 - 1 {
                    first_half = norm;
                }
            }
            z_reference = Some(2. * first_half / norm - 1.);
            let norm = norm.sqrt();
            db.insert_stream(Scope::Global, "add", values(seed, n).map(|z| z / norm))?;
            json!(norm)
        }
        "open" => json!(db.version()),
        "amplitude" => json!(db.amplitude(1, "v", (n / 3) as u64)?),
        "point" => json!(db.inspect(
            1,
            "v",
            &Operation::Marginal((0..q).collect(), Basis::Z, n / 3)
        )?),
        "X" | "Y" => json!(db.inspect(
            1,
            "v",
            &Operation::Marginal(vec![q - 1], if op == "X" { Basis::X } else { Basis::Y }, 0)
        )?),
        "pauli" => json!(db.inspect(
            1,
            "v",
            &Operation::Moment(Observable::Sum(vec![(1., vec![(q - 1, Pauli::X)])]), false)
        )?),
        "yy0" | "yy1" | "yy2" | "yy3" => json!(db.inspect(
            1,
            "v",
            &Operation::Marginal(
                vec![q - 1, 0],
                Basis::Y,
                usize::from(op.as_bytes()[2] - b'0')
            )
        )?),
        "variance" => json!(db.inspect(
            1,
            "v",
            &Operation::Moment(Observable::Sum(vec![(1., vec![(q - 1, Pauli::X)])]), true)
        )?),
        "diagonal" => json!(db.expectation_hermitian_stream(
            1,
            "v",
            n as u64,
            (0..n as u64).map(|i| Ok((i, i, C::from(if i < n as u64 / 2 { 1. } else { -1. }))))
        )?),
        "scan" => json!(db.inspect(1, "v", &Operation::Norm)?),
        _ => return Err(Error::Type),
    };
    let elapsed = start.elapsed().as_nanos() as u64;
    let largest = Allocations::take_largest();
    let alloc = Allocations::since(mark).unwrap();
    let io: std::collections::BTreeMap<_, _> = delta(&before, devices())
        .into_iter()
        .map(|(k, v)| (k, json!({"read":v.read_bytes,"write":v.write_bytes})))
        .collect();
    let stats = db.stats();
    println!(
        "{}",
        json!({"z_reference":z_reference,"operation":op,"qubits":q,"seed":seed,"block_amplitudes":BLOCK,"buffer_budget":BUDGET,"open_ns":open_ns,"duration_ns":if op=="open"{open_ns}else{elapsed},"value":result,"blocks":stats.state_reads,"segment_bytes":stats.bytes_read,"max_request":largest,"allocation_traffic":alloc.bytes,"device_io":io})
    );
    std::io::stdin().read_line(&mut input)?;
    Ok(())
}
