use yalqun::{dense::Complex128 as C, quantum::*, *};
const SRC: &str = "table T{stored v:statevector<4>} query add(a:statevector<4>)=>T.insert(v:a)";
fn data() -> Vec<C> {
    let mut v: Vec<_> = (0..16)
        .map(|i| C::new((i as f64).cos(), (i as f64 + 0.35).sin()))
        .collect();
    let n = norm(&v);
    for z in &mut v {
        *z /= n;
    }
    v
}
fn compare(a: Value, b: Value) {
    match (a, b) {
        (Value::Prob(x), Value::Prob(y)) | (Value::Float(x), Value::Float(y)) => {
            assert!((x - y).abs() < 1e-12, "{a:?} {b:?}")
        }
        _ => panic!(),
    }
}
#[test]
fn all_subsets_and_permuted_axes_read_each_block_once() -> Result<()> {
    let v = data();
    for width in [1, 2, 4, 8, 16] {
        let tmp = tempfile::tempdir()?;
        let mut db = Database::open(tmp.path())?;
        db.block_size(width)?;
        db.memory_budget(32 * width + 8);
        db.configure_cache(0, Eviction::Lru);
        db.register(SRC)?;
        db.insert_stream(Scope::Global, "add", v.iter().copied())?;
        let c = C::from(0.6);
        let s = C::new(0., 0.8);
        for mask in 0..16 {
            let axes: Vec<_> = [3, 1, 0, 2]
                .into_iter()
                .filter(|q| mask & (1 << q) != 0)
                .collect();
            for basis in [Basis::X, Basis::Y, Basis::Custom([[c, s], [s, c]])] {
                for result in 0..1 << axes.len() {
                    let op = Operation::Marginal(axes.clone(), basis, result);
                    let before = db.stats().state_reads;
                    compare(db.inspect(1, "v", &op)?, op.evaluate(&v)?);
                    assert_eq!(db.stats().state_reads - before, (16 / width) as u64);
                }
            }
        }
        for (axes, outcome, e) in [
            (vec![2, 2], 0, Error::BitOrder),
            (vec![0, 4], 0, Error::BitOrder),
            (vec![0, 2], 4, Error::Dimension),
        ] {
            assert_eq!(
                db.inspect(1, "v", &Operation::Marginal(axes, Basis::X, outcome)),
                Err(e)
            );
        }
        db.memory_budget(32 * width + 3);
        assert_eq!(
            db.inspect(1, "v", &Operation::Marginal(vec![0, 3], Basis::X, 1)),
            Err(Error::Budget)
        );
    }
    Ok(())
}

#[test]
fn streamed_observable_variance_and_input_validation() -> Result<()> {
    let v = data();
    let m = Matrix::from_fn(16, 16, |i, j| {
        C::new((i + j) as f64 / 16., (i as f64 - j as f64) / 16.)
    });
    let row_major = m.transpose();
    let p = Observable::Sum(vec![
        (0.75, vec![(0, Pauli::Y), (2, Pauli::X)]),
        (-0.9, vec![(3, Pauli::Y), (1, Pauli::Y)]),
        (1.5, vec![(2, Pauli::Z)]),
    ]);
    for width in [1, 4, 16] {
        let tmp = tempfile::tempdir()?;
        let mut db = Database::open(tmp.path())?;
        db.block_size(width)?;
        db.register(SRC)?;
        db.insert_stream(Scope::Global, "add", v.iter().copied())?;
        db.memory_budget(32 * width + 8);
        assert_eq!(db.state(1, "v", None), Err(Error::Budget));
        for variance in [true, false] {
            for obs in [p.clone(), Observable::Hermitian(m.clone())] {
                let op = Operation::Moment(obs, variance);
                compare(db.inspect(1, "v", &op)?, op.evaluate(&v)?);
            }
            let y = db.hermitian_row_major(1, "v", 16, row_major.as_slice(), variance)?;
            compare(
                Value::Float(y),
                Operation::Moment(Observable::Hermitian(m.clone()), variance).evaluate(&v)?,
            );
        }
        let mut bad = m.clone();
        bad[(0, 2)] += C::i();
        assert_eq!(
            db.inspect(
                1,
                "v",
                &Operation::Moment(Observable::Hermitian(bad), false)
            ),
            Err(Error::NonHermitian)
        );
        db.memory_budget(32 * width + 3);
        assert_eq!(
            db.hermitian_row_major(1, "v", 16, row_major.as_slice(), true),
            Err(Error::Budget)
        );
    }
    Ok(())
}
