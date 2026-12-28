use super::*;
use quantum::{Basis, Pauli};
#[path = "block_math.rs"]
mod block_math;
#[path = "ranking.rs"]
mod ranking;
pub use ranking::{Ranked, Ranking};

#[derive(Default)]
struct Sum(f64, f64);
impl Sum {
    fn add(&mut self, x: f64) {
        let y = x - self.1;
        let next = self.0 + y;
        self.1 = (next - self.0) - y;
        self.0 = next;
    }
}

impl Store {
    pub fn append_stream(
        &mut self,
        bits: u8,
        mut items: impl Iterator<Item = Complex128>,
    ) -> Result<Value> {
        self.writable()?;
        if !(1..=40).contains(&bits) {
            return Err(Error::Dimension);
        }
        let n = 1u64 << bits;
        let width = n.min(self.size as u64) as usize;
        if width * 16 + 4 > self.budget {
            return Err(Error::Budget);
        }
        let start = self.segment.seek(SeekFrom::End(0))?;
        let offset = self.addresses.allocate(start)?;
        let mut block = Vec::with_capacity(width * 16 + 4);
        let mut sum = Sum::default();
        for _ in 0..n / width as u64 {
            block.clear();
            for _ in 0..width {
                let z = items.next().ok_or(Error::Dimension)?;
                if !z.is_finite() {
                    return Err(Error::NonFinite);
                }
                sum.add(z.norm_sqr());
                block.extend(z.re.to_le_bytes());
                block.extend(z.im.to_le_bytes());
            }
            block.extend(crc32fast::hash(&block).to_le_bytes());
            self.segment.write_all(&block)?;
        }
        if items.next().is_some() {
            return Err(Error::Dimension);
        }
        if !sum.0.is_finite() || (sum.0 - 1.).abs() > TOL {
            return Err(Error::Norm);
        }
        self.segment.sync_all()?;
        Ok(Value::Block { offset, bits })
    }

    // A Pauli product permutes basis labels by XOR. Process an unordered
    // pair only once, and fetch at most two checksummed blocks together.
    fn pairs(
        &mut self,
        offset: u64,
        bits: u8,
        flip: u64,
        term: impl Fn(u64, Complex128, Complex128) -> f64,
    ) -> Result<f64> {
        let n = 1u64 << bits;
        let width = n.min(self.size as u64);
        let outer = flip & !(width - 1);
        let inner = flip & (width - 1);
        let required = (width as usize * 16 + 4) * if outer == 0 { 1 } else { 2 };
        if required > self.budget {
            return Err(Error::Budget);
        }
        let mut sum = Sum::default();
        for base in (0..n).step_by(width as usize) {
            if base > (base ^ outer) {
                continue;
            }
            let a = self.block(offset, bits, base)?;
            let other = if outer == 0 {
                None
            } else {
                Some(self.block(offset, bits, base ^ outer)?)
            };
            let b = other.as_ref().unwrap_or(&a);
            for j in 0..width {
                if outer == 0 && j > (j ^ inner) {
                    continue;
                }
                let x = decode(&a[j as usize * 16..]);
                let y = decode(&b[(j ^ inner) as usize * 16..]);
                sum.add(term(base + j, x, y));
            }
        }
        if !sum.0.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(sum.0)
    }
    pub(super) fn single_axis(
        &mut self,
        offset: u64,
        bits: u8,
        q: u8,
        b: Basis,
        result: usize,
    ) -> Result<Value> {
        if q >= bits {
            return Err(Error::BitOrder);
        }
        let columns = b.columns()?;
        let [a, c] = *columns.get(result).ok_or(Error::Dimension)?;
        let p = self.pairs(offset, bits, 1 << q, |_, x, y| {
            (a.conj() * x + c.conj() * y).norm_sqr()
        })?;
        Ok(Value::Prob(p.min(1.)))
    }
    pub(super) fn pauli_sum(
        &mut self,
        offset: u64,
        bits: u8,
        terms: &[(f64, Vec<(u8, Pauli)>)],
    ) -> Result<Value> {
        let mut total = Sum::default();
        for (w, ops) in terms {
            let word = block_math::Word::new(bits, *w, ops)?;
            let flip = word.flip;
            let v = self.pairs(offset, bits, flip, |i, x, y| {
                let value = (y.conj() * word.coefficient(i) * x).re;
                if flip == 0 {
                    value
                } else {
                    2. * value
                }
            })?;
            total.add(v)
        }
        if !total.0.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(Value::Float(total.0))
    }
}

#[derive(Default)]
struct Window {
    base: Option<u64>,
    bytes: Vec<u8>,
}
impl Window {
    fn get(&mut self, store: &mut Store, offset: u64, bits: u8, index: u64) -> Result<Complex128> {
        let local = index as usize % store.size;
        let base = index - local as u64;
        if self.base != Some(base) {
            // Release the old block before allocating its replacement.
            self.bytes = Vec::new();
            self.bytes = store.block(offset, bits, index)?;
            self.base = Some(base);
        }
        Ok(decode(&self.bytes[local * 16..]))
    }
}
impl Store {
    pub(crate) fn hermitian_stream(
        &mut self,
        offset: u64,
        bits: u8,
        entries: impl Iterator<Item = Result<(u64, u64, Complex128)>>,
    ) -> Result<f64> {
        let n = 1u64 << bits;
        let width = n.min(self.size as u64);
        let mut row = Window::default();
        let mut col = Window::default();
        let mut last = None;
        let mut sum = Sum::default();
        for item in entries {
            let (i, j, z) = item?;
            if i >= n || j > i || last.is_some_and(|prev| prev >= (i, j)) {
                return Err(Error::Dimension);
            }
            last = Some((i, j));
            if !z.is_finite() {
                return Err(Error::NonFinite);
            }
            if i == j && z.im != 0. {
                return Err(Error::NonHermitian);
            }
            if z == Complex128::default() {
                continue;
            }
            let a = row.get(self, offset, bits, i)?;
            if i == j {
                sum.add(z.re * a.norm_sqr());
            } else {
                let b = if i / width == j / width {
                    row.get(self, offset, bits, j)?
                } else {
                    if self.budget < 2 * (16 * width as usize + 4) {
                        return Err(Error::Budget);
                    }
                    col.get(self, offset, bits, j)?
                };
                sum.add(2. * (a.conj() * z * b).re);
            }
        }
        if !sum.0.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(sum.0)
    }
}
