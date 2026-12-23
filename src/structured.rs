//! Direct probability evaluation for supplied stabilizer generators and tensor data.
use crate::{
    dense::{Complex128 as C, TOL},
    *,
};

/// (-1)^negative i^popcount(x & z) X^x Z^z, qubit zero in the low bit.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Generator {
    pub x: u64,
    pub z: u64,
    pub negative: bool,
}
impl Generator {
    fn phase(self) -> u32 {
        (self.x & self.z).count_ones() + 2 * u32::from(self.negative)
    }
    fn multiply(self, b: Self) -> Self {
        let mut out = Self {
            x: self.x ^ b.x,
            z: self.z ^ b.z,
            negative: false,
        };
        let phase = self.phase() + b.phase() + 2 * (self.z & b.x).count_ones();
        out.negative = phase.wrapping_sub(out.phase()) % 4 == 2;
        out
    }
}
/// Eliminate X columns first. The remaining Z-only generators constrain the
/// computational support, which is uniform over the resulting affine subspace.
pub(crate) fn stabilizer(g: &[Generator], index: u64) -> Result<f64> {
    let n = g.len();
    if !(1..=62).contains(&n) || index >= 1 << n {
        return Err(Error::Dimension);
    }
    for (i, a) in g.iter().enumerate() {
        if (a.x | a.z) >> n != 0 {
            return Err(Error::BitOrder);
        }
        for b in &g[..i] {
            if ((a.x & b.z) ^ (a.z & b.x)).count_ones() % 2 != 0 {
                return Err(Error::Type);
            }
        }
    }
    let mut rows = g.to_vec();
    let mut rank = 0;
    let mut x_rank = 0;
    for x in [true, false] {
        for q in 0..n {
            let set = |r: Generator| (if x { r.x } else { r.z }) & (1 << q) != 0;
            let Some(p) = (rank..n).find(|&j| set(rows[j])) else {
                continue;
            };
            rows.swap(rank, p);
            let pivot = rows[rank];
            for r in &mut rows[rank + 1..] {
                if set(*r) {
                    *r = r.multiply(pivot);
                }
            }
            rank += 1;
        }
        if x {
            x_rank = rank;
        }
    }
    if rank != n {
        return Err(Error::Dimension);
    }
    if rows[x_rank..]
        .iter()
        .any(|r| ((index & r.z).count_ones() % 2 == 1) != r.negative)
    {
        return Ok(0.);
    }
    Ok(2f64.powi(-(x_rank as i32)))
}

/// A site owns one physical qubit. Its binary bond indices follow the physical
/// bit in the flattened tensor, in the order listed by bonds.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tensor {
    pub bonds: Vec<u8>,
    pub entries: Vec<C>,
}
pub(crate) fn network(sites: &[Tensor], index: Option<u64>) -> Result<C> {
    let n = sites.len();
    if !(1..=62).contains(&n) || index.is_some_and(|i| i >= 1 << n) {
        return Err(Error::Dimension);
    }
    let mut counts = [0usize; 64];
    for site in sites {
        if site.bonds.len() >= 24 || site.entries.len() != 2 << site.bonds.len() {
            return Err(Error::Dimension);
        }
        if site.entries.iter().any(|z| !z.is_finite()) {
            return Err(Error::NonFinite);
        }
        let mut used = 0u64;
        for &b in &site.bonds {
            if b >= 64 || used & (1 << b) != 0 {
                return Err(Error::Dimension);
            }
            used |= 1 << b;
            counts[b as usize] += 1;
        }
    }
    let edges = counts.iter().take_while(|x| **x == 2).count();
    if counts[edges..].iter().any(|x| *x != 0) {
        return Err(Error::Dimension);
    }
    if edges + n > 22 {
        return Err(Error::Budget);
    }
    let amplitude = |i: u64| -> Result<C> {
        let mut sum = C::default();
        for assignment in 0u64..1 << edges {
            let mut product = C::from(1.);
            for (q, site) in sites.iter().enumerate() {
                let mut j = (i >> q) & 1;
                for (k, b) in site.bonds.iter().enumerate() {
                    j |= ((assignment >> b) & 1) << (k + 1);
                }
                product *= site.entries[j as usize];
            }
            sum += product;
        }
        if !sum.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(sum)
    };
    if let Some(i) = index {
        return amplitude(i);
    }
    let mut sum = 0.;
    let mut correction = 0.;
    for i in 0..1 << n {
        let x = amplitude(i)?.norm_sqr() - correction;
        let t = sum + x;
        correction = (t - sum) - x;
        sum = t;
    }
    if !sum.is_finite() || (sum - 1.).abs() > TOL {
        return Err(Error::Norm);
    }
    Ok(C::from(sum))
}
