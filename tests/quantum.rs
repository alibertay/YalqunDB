use yalqun::{dense::Complex128 as C, quantum::*, *};
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-11, "{a} != {b}")
}
#[test]
fn phases() -> Result<()> {
    let p = tempfile::tempdir()?;
    let mut db = Database::open(p.path())?;
    db.register(&format!("{} query phase()=>Experiment when probability(state,q[1],basis:X,result:+)>0.90 select @rid
query pair(min:f64)=>Experiment when expectation(state,Z(0)*Z(1))>=min select @rid",include_str!("../examples/experiment.yql")))?;
    for sign in [1., -1.] {
        let v = [
            0.5.into(),
            0.5.into(),
            (sign * 0.5).into(),
            (sign * 0.5).into(),
        ];
        db.execute(
            "save",
            &[
                ("state", Input::State(&v)),
                ("threshold", Input::Scalar(Value::Prob(0.))),
            ],
        )?;
        assert_eq!(distribution(&v, &[0, 1], Basis::Z)?, vec![0.25; 4]);
        for n in 0..2 {
            near(
                marginal_probability(&v, &[1], Basis::X, n)?,
                if (sign == 1.) == (n == 0) { 1. } else { 0. },
            );
        }
    }
    let out = db.execute("phase", &[])?;
    assert_eq!(
        out,
        Output::Rows(vec![vm::Row::from([("@rid".into(), Value::Rid(1))])])
    );
    let a = std::f64::consts::FRAC_1_SQRT_2;
    let y = [a.into(), C::new(0., a)];
    near(marginal_probability(&y, &[0], Basis::Y, 0)?, 1.);
    near(
        marginal_probability(&y, &[0], Basis::Custom(Basis::Y.columns()?), 0)?,
        1.,
    );
    assert_eq!(Basis::Custom([y, y]).columns(), Err(Error::InvalidBasis));
    near(
        Observable::Sum(vec![(1., vec![(0, Pauli::Y)])]).expectation(&y)?,
        1.,
    );
    Ok(())
}
#[test]
fn bell() -> Result<()> {
    let a = std::f64::consts::FRAC_1_SQRT_2;
    let v = [a.into(), 0.0.into(), 0.0.into(), a.into()];
    let rho = Density::new(partial_trace(&v, &[0])?, 1e-12)?;
    near(rho.entropy()?, 1.);
    near(rho.purity(), 0.5);
    near(rho.fidelity(&rho)?, 1.);
    near(entanglement(&v, &[1])?, 1.);
    near(fidelity(&v, &v)?, 1.);
    let z = |q| Observable::Sum(vec![(1., vec![(q, Pauli::Z)])]);
    near(correlation(&v, &z(0), &z(1))?, 1.);
    near(z(0).variance(&v)?, 1.);
    let (r, w) = measure(&v, &[1], Basis::Z, 42)?;
    near(w[r * 3].norm(), 1.);
    let shots = sample(&[0.5, 0.5], 10000, 42)?;
    assert!((shots.iter().sum::<usize>() as i64 - 5000).abs() < 250);
    Ok(())
}

#[test]
fn invalid_and_weighted() -> Result<()> {
    let v = [1.0.into(), C::default()];
    let mut m = Matrix::identity(2, 2);
    m[(0, 1)] = 1.0.into();
    assert_eq!(
        Observable::Hermitian(m.clone()).expectation(&v),
        Err(Error::NonHermitian)
    );
    m[(1, 0)] = 1.0.into();
    near(Observable::Hermitian(m).expectation(&v)?, 1.);
    let w = Observable::Sum(vec![(0.5, vec![(0, Pauli::Z)]), (1., vec![(0, Pauli::X)])]);
    near(w.expectation(&v)?, 0.5);
    near(w.variance(&v)?, 1.);
    assert_eq!(sample(&[0., -0.1, 1.1], 1, 4), Err(Error::Probability));
    assert_eq!(distribution(&v, &[0, 0], Basis::Z), Err(Error::BitOrder));
    let (plus, post) = measure(&v, &[0], Basis::X, 7)?;
    near(marginal_probability(&post, &[0], Basis::X, plus)?, 1.);
    let v = [C::new(f64::NAN, 0.), C::default()];
    assert_eq!(distribution(&v, &[0], Basis::Y), Err(Error::NonFinite));
    Ok(())
}
