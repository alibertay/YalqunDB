use super::*;
pub use num_complex::Complex64 as Complex128;
pub const TOL: f64 = 1e-12;
pub fn validate(v: &[Complex128], bits: u8) -> Result<()> {
    validate_with_tolerance(v, bits, TOL)
}
pub fn validate_with_tolerance(v: &[Complex128], bits: u8, tolerance: f64) -> Result<()> {
    if !(0.0..=1e-6).contains(&tolerance) {
        return Err(Error::Type);
    }
    if bits == 0 || 1usize.checked_shl(bits.into()) != Some(v.len()) {
        return Err(Error::Dimension);
    }
    let (mut sum, mut carry) = (0., 0.);
    for z in v {
        if !z.is_finite() {
            return Err(Error::NonFinite);
        }
        let term = z.norm_sqr() - carry;
        let next = sum + term;
        carry = (next - sum) - term;
        sum = next;
    }
    if !sum.is_finite() || (sum - 1.).abs() > tolerance {
        return Err(Error::Norm);
    }
    Ok(())
}
pub fn probability(z: Complex128) -> Result<f64> {
    let p = z.norm_sqr();
    if !p.is_finite() || p > 1. + TOL {
        return Err(Error::Probability);
    }
    Ok(p.min(1.))
}
#[cfg(test)]
mod tests {
    use super::*;
    use vm::{Mode, Reader, Row};
    struct Dense(Vec<Complex128>);
    impl Reader for Dense {
        fn probability(&mut self, _: u64, _: u8, i: u64) -> Result<f64> {
            probability(self.0[i as usize])
        }
    }
    #[test]
    fn basis() {
        let mut v = Dense(vec![
            0.0.into(),
            Complex128::new(0., 0.6),
            0.8.into(),
            0.0.into(),
        ]);
        assert_eq!(validate(&v.0, 2), Ok(()));
        assert_eq!(validate(&v.0, 1), Err(Error::Dimension));
        let row = Row::from([("state".into(), Value::Block { offset: 0, bits: 2 })]);
        for (b, p) in [("01", 0.6f64.powi(2)), ("10", 0.8f64.powi(2))] {
            let s = parser::parse(
                &include_str!("../examples/experiment.yql").replace("|00>", &format!("|{b}>")),
            )
            .unwrap();
            let plan = ir::compile(&s).unwrap();
            for m in [Mode::Vm, Mode::Reference] {
                assert_eq!(
                    plan.fields["p00"].run(m, &row, &Row::new(), &mut v),
                    Ok(Value::Prob(p))
                )
            }
        }
        v.0[1] = 0.0.into();
        assert_eq!(validate(&v.0, 2), Err(Error::Norm));
        v.0[1] = f64::INFINITY.into();
        assert_eq!(validate(&v.0, 2), Err(Error::NonFinite));
    }
}
