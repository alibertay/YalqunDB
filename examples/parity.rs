//! File-format and transaction fixture for tests/test_interop.py.
use yalqun::{
    dense::Complex128 as C,
    quantum::{Basis, Operation},
    representation::{Observation, Payload, Representation},
    *,
};
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or(Error::Missing)?;
    let mut db = Database::open(path)?;
    let a = std::f64::consts::FRAC_1_SQRT_2;
    let v = [C::from(a), 0.0.into(), 0.0.into(), C::new(0., a)];
    match args.next().as_deref() {
        Some("create") => {
            db.register_file("examples/bell.yql")?;
            db.execute_in(Scope::Global, "add", &[("v", Input::State(&v))])?;
            db.retain(1, 3)?;
            let draws = db.sample(1, "state", &[0, 1], Basis::Z, 64, 2026)?;
            println!("{}", serde_json::to_string(&draws).unwrap());
        }
        Some("backfill") => {
            assert_eq!(db.version(), 3);
            assert_eq!(db.pending_migrations(), 0);
            assert_eq!(
                db.execute("read", &[("min", Input::Scalar(Value::Prob(0.95)))])?,
                Output::Rows(vec![vm::Row::from([
                    ("@rid".into(), Value::Rid(20)),
                    ("p".into(), Value::Prob(1.))
                ])])
            );
            assert_eq!(
                db.execute("read", &[("min", Input::Scalar(Value::Prob(2.)))]),
                Err(Error::Probability)
            );
            assert_eq!(
                db.execute("read", &[("min", Input::Scalar(Value::Bool(true)))]),
                Err(Error::Type)
            );
            assert_eq!(
                db.execute("read", &[("min", Input::Scalar(Value::Null))]),
                Err(Error::Null)
            );
        }
        Some("metadata") => {
            use yalqun::representation::{Capability, Precision};
            let obs = db.observation_field(1, "x", Scope::Global)?;
            assert_eq!(obs.kind(), "mps");
            assert_eq!(obs.metadata().precision, Precision::Complex128);
            assert_eq!(obs.metadata().truncation.ok_or(Error::Missing)?.max_bond, 2);
            assert_eq!(obs.estimates().ok_or(Error::Missing)?[&3], 0.03);
            assert!(obs.supports(Capability::Amplitude));
            assert!((obs.probability(3)? - 0.5).abs() < 1e-12);
            assert_eq!(
                db.observation_field(2, "x", Scope::Global)?.kind(),
                "network"
            );
        }
        Some("verify") => {
            let bit: u64 = args
                .next()
                .ok_or(Error::Missing)?
                .parse()
                .map_err(|_| Error::Type)?;
            assert_eq!(db.outcome(1, "state"), Some(bit));
            assert_eq!(db.state(1, "state", Some(0))?, v);
            assert_eq!(
                db.inspect(
                    1,
                    "state",
                    &Operation::Marginal(vec![1], Basis::Z, bit as usize)
                )?,
                Value::Prob(1.)
            );
            assert_eq!(
                db.observation(1, "shots", Scope::Global)?.probability(3)?,
                0.75
            );
            assert!(db.observation(1, "discarded", Scope::Global).is_err());
            assert_eq!(db.execute("read", &[]), Err(Error::Context));
            db.attach(
                1,
                "from_rust",
                Observation {
                    data: Payload::Sparse(2, [(2, C::i())].into()),
                    truncation: None,
                },
            )?;
        }
        _ => return Err(Error::Type),
    }
    Ok(())
}
