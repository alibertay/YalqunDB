//! Dense reductions over one input block and one complex scratch block.
use super::*;
use quantum::{Basis, Pauli};

pub(super) struct Word {
    pub(super) flip: u64,
    sign: u64,
    phase: Complex128,
}

impl Word {
    pub(super) fn new(bits: u8, weight: f64, ops: &[(u8, Pauli)]) -> Result<Self> {
        if !weight.is_finite() {
            return Err(Error::NonFinite);
        }
        let mut seen = 0u64;
        let mut word = Self {
            flip: 0,
            sign: 0,
            phase: weight.into(),
        };
        for &(q, p) in ops {
            if q >= bits || seen & (1 << q) != 0 {
                return Err(Error::BitOrder);
            }
            seen |= 1 << q;
            if matches!(p, Pauli::X | Pauli::Y) {
                word.flip |= 1 << q;
            }
            if matches!(p, Pauli::Y | Pauli::Z) {
                word.sign |= 1 << q;
            }
            if p == Pauli::Y {
                word.phase *= Complex128::i();
            }
        }
        Ok(word)
    }
    pub(super) fn coefficient(&self, input: u64) -> Complex128 {
        if (self.sign & input).count_ones() % 2 == 0 {
            self.phase
        } else {
            -self.phase
        }
    }
}

impl Store {
    fn scratch(&self, bits: u8) -> Result<Vec<Complex128>> {
        let width = self.size.min(1usize << bits);
        if 32 * width + 4 > self.budget {
            return Err(Error::Budget);
        }
        Ok(vec![Complex128::default(); width])
    }

    // A single requested outcome needs one projection per assignment of
    // the unmeasured bits. Group blocks by the unmeasured high bits.
    pub(in crate::storage) fn projection(
        &mut self,
        offset: u64,
        bits: u8,
        axes: &[u8],
        basis: Basis,
        result: usize,
    ) -> Result<Value> {
        let n = 1usize << bits;
        let mask = quantum::check_axes(n, axes)?;
        if result >= 1usize << axes.len() {
            return Err(Error::Dimension);
        }
        if axes.is_empty() {
            return self.empty_projection(offset, bits);
        }
        let cols = basis.columns()?;
        let mut partial = self.scratch(bits)?;
        let width = partial.len();
        let outer = mask & !(width - 1);
        let inner = mask & (width - 1);
        let mut sum = Sum::default();
        for base in (0..n).step_by(width).filter(|b| b & outer == 0) {
            partial.fill(Complex128::default());
            let mut subset = 0;
            loop {
                let start = base | subset;
                let block = self.block(offset, bits, start as u64)?;
                for (j, bytes) in block.chunks_exact(16).enumerate() {
                    let mut z = decode(bytes);
                    for (k, &q) in axes.iter().enumerate() {
                        z *= cols[(result >> k) & 1][((start + j) >> q) & 1].conj();
                    }
                    partial[j & !inner] += z;
                }
                if subset == outer {
                    break;
                }
                subset = subset.wrapping_sub(outer) & outer;
            }
            for z in &partial {
                sum.add(z.norm_sqr());
            }
        }
        if !sum.0.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(Value::Prob(sum.0.min(1.)))
    }

    fn empty_projection(&mut self, offset: u64, bits: u8) -> Result<Value> {
        let mut sum = Sum::default();
        for i in (0..1u64 << bits).step_by(self.size) {
            for z in self.block(offset, bits, i)?.chunks_exact(16) {
                sum.add(decode(z).norm_sqr());
            }
        }
        Ok(Value::Prob(sum.0.min(1.)))
    }

    // Sum |Av - mean*v|² in a second pass. Subtracting two moments would
    // lose precision for nearly deterministic observables.
    fn reduce_moment(
        &mut self,
        offset: u64,
        bits: u8,
        variance: bool,
        apply: impl Fn(&mut Self, usize, &mut [Complex128]) -> Result<()>,
    ) -> Result<f64> {
        let mut out = self.scratch(bits)?;
        let mut mean = 0.;
        for residual in [false, true] {
            let mut sum = Sum::default();
            for base in (0..1usize << bits).step_by(out.len()) {
                out.fill(Complex128::default());
                apply(self, base, &mut out)?;
                let input = self.block(offset, bits, base as u64)?;
                for (&y, b) in out.iter().zip(input.chunks_exact(16)) {
                    if !y.is_finite() {
                        return Err(Error::NonFinite);
                    }
                    let x = decode(b);
                    sum.add(if residual {
                        (y - x * mean).norm_sqr()
                    } else {
                        (x.conj() * y).re
                    });
                }
            }
            if !sum.0.is_finite() {
                return Err(Error::NonFinite);
            }
            if !variance || residual {
                return Ok(sum.0);
            }
            mean = sum.0;
        }
        unreachable!()
    }

    pub(in crate::storage) fn pauli_variance(
        &mut self,
        offset: u64,
        bits: u8,
        terms: &[(f64, Vec<(u8, Pauli)>)],
    ) -> Result<Value> {
        self.reduce_moment(offset, bits, true, |store, base, out| {
            let low = out.len() - 1;
            for (weight, ops) in terms {
                let word = Word::new(bits, *weight, ops)?;
                let source = base ^ (word.flip as usize & !low);
                let block = store.block(offset, bits, source as u64)?;
                for (j, b) in block.chunks_exact(16).enumerate() {
                    let k = j ^ (word.flip as usize & low);
                    out[k] += word.coefficient((source + j) as u64) * decode(b);
                }
            }
            Ok(())
        })
        .map(Value::Float)
    }

    pub(crate) fn dense_moment(
        &mut self,
        state: Value,
        n: usize,
        variance: bool,
        at: impl Fn(usize, usize) -> Complex128,
    ) -> Result<f64> {
        let Value::Block { offset, bits } = state else {
            return Err(Error::Unsupported);
        };
        if n != 1usize << bits {
            return Err(Error::Dimension);
        }
        // Validate before accessing state, even for rows with zero weight.
        for i in 0..n {
            for j in 0..=i {
                let (x, y) = (at(i, j), at(j, i));
                if !x.is_finite() || !y.is_finite() {
                    return Err(Error::NonFinite);
                }
                if (x - y.conj()).norm() > TOL {
                    return Err(Error::NonHermitian);
                }
            }
        }
        self.reduce_moment(offset, bits, variance, |store, base, out| {
            for start in (0..n).step_by(out.len()) {
                let input = store.block(offset, bits, start as u64)?;
                for (i, y) in out.iter_mut().enumerate() {
                    for (j, b) in input.chunks_exact(16).enumerate() {
                        *y += at(base + i, start + j) * decode(b);
                    }
                }
            }
            Ok(())
        })
    }
}
