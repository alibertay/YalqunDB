//! Pure-state operations use little-endian qubit indices. Basis columns are kets.
use crate::{
    dense::{Complex128 as C, TOL},
    *,
};
use nalgebra::{linalg::SymmetricEigen, DMatrix};
use rand::{rngs::StdRng, Rng, SeedableRng};
pub type Matrix = DMatrix<C>;
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Basis {
    Z,
    X,
    Y,
    Custom([[C; 2]; 2]),
}
impl Basis {
    pub fn columns(self) -> Result<[[C; 2]; 2]> {
        let a = C::new(std::f64::consts::FRAC_1_SQRT_2, 0.);
        let i = C::i() * a;
        let m = match self {
            Self::Z => [[1.0.into(), 0.0.into()], [0.0.into(), 1.0.into()]],
            Self::X => [[a, a], [a, -a]],
            Self::Y => [[a, i], [a, -i]],
            Self::Custom(m) => m,
        };
        if m.iter().flatten().any(|z| !z.is_finite())
            || m.iter().any(|r| (norm(r) - 1.).abs() > TOL)
            || dot(&m[0], &m[1]).norm() > TOL
        {
            return Err(Error::InvalidBasis);
        }
        Ok(m)
    }
}
pub fn norm(v: &[C]) -> f64 {
    v.iter().map(|z| z.norm_sqr()).sum::<f64>().sqrt()
}
fn dot(a: &[C], b: &[C]) -> C {
    a.iter().zip(b).map(|(x, y)| x.conj() * y).sum()
}
fn valid(v: &[C]) -> Result<()> {
    if !v.len().is_power_of_two() {
        return Err(Error::Dimension);
    }
    dense::validate(v, v.len().ilog2() as u8)
}
pub fn inner_product(a: &[C], b: &[C]) -> Result<C> {
    if a.len() != b.len() {
        return Err(Error::Dimension);
    }
    valid(a)?;
    valid(b)?;
    Ok(dot(a, b))
}
pub fn fidelity(a: &[C], b: &[C]) -> Result<f64> {
    dense::probability(inner_product(a, b)?)
}
pub(crate) fn check_axes(n: usize, axes: &[u8]) -> Result<usize> {
    let mut mask = 0;
    for &q in axes {
        if u32::from(q) >= n.ilog2() || mask & (1 << q) != 0 {
            return Err(Error::BitOrder);
        }
        mask |= 1 << q;
    }
    Ok(mask)
}
pub(crate) fn extract(i: usize, axes: &[u8]) -> usize {
    axes.iter()
        .enumerate()
        .fold(0, |acc, (j, q)| acc | (((i >> q) & 1) << j))
}
fn rotate(v: &mut [C], q: u8, b: Basis, inverse: bool) -> Result<()> {
    let m = b.columns()?;
    let step = 1 << q;
    for pair in v.chunks_exact_mut(step * 2) {
        for i in 0..step {
            let (x, y) = (pair[i], pair[i + step]);
            for j in 0..2 {
                pair[i + j * step] = if inverse {
                    m[0][j] * x + m[1][j] * y
                } else {
                    m[j][0].conj() * x + m[j][1].conj() * y
                };
            }
        }
    }
    Ok(())
}
fn projected(v: &[C], axes: &[u8], b: Basis) -> Result<Vec<C>> {
    valid(v)?;
    check_axes(v.len(), axes)?;
    if v.len() > 1 << 24 {
        return Err(Error::Budget);
    }
    let mut w = v.to_vec();
    for &q in axes {
        rotate(&mut w, q, b, false)?
    }
    Ok(w)
}
pub fn marginal_probability(v: &[C], axes: &[u8], b: Basis, result: usize) -> Result<f64> {
    let w = projected(v, axes, b)?;
    if result >= 1 << axes.len() {
        return Err(Error::Dimension);
    }
    Ok(w.iter()
        .enumerate()
        .filter(|(i, _)| extract(*i, axes) == result)
        .map(|(_, z)| z.norm_sqr())
        .sum::<f64>()
        .min(1.))
}
pub fn distribution(v: &[C], axes: &[u8], b: Basis) -> Result<Vec<f64>> {
    let w = projected(v, axes, b)?;
    let mut p = vec![0.; 1 << axes.len()];
    for (i, z) in w.iter().enumerate() {
        p[extract(i, axes)] += z.norm_sqr()
    }
    Ok(p)
}
pub fn sample(p: &[f64], shots: usize, seed: u64) -> Result<Vec<usize>> {
    if p.len() > 1 << 24 || shots > 1 << 24 {
        return Err(Error::Budget);
    }
    if p.iter().any(|x| !x.is_finite() || *x < 0.) {
        return Err(Error::Probability);
    }
    let mut sum = 0.;
    let mut correction = 0.;
    let cdf: Vec<_> = p
        .iter()
        .map(|x| {
            if *x > 0. {
                let term = x - correction;
                let next = sum + term;
                correction = (next - sum) - term;
                sum = next;
            }
            sum
        })
        .collect();
    if (sum - 1.).abs() > TOL {
        return Err(Error::Norm);
    }
    let mut rng = StdRng::seed_from_u64(seed);
    Ok((0..shots)
        .map(|_| {
            let u = (rng.gen::<f64>() * sum).min(f64::from_bits(sum.to_bits() - 1));
            cdf.partition_point(|x| *x <= u).min(p.len() - 1)
        })
        .collect())
}
pub fn measure(v: &[C], axes: &[u8], b: Basis, seed: u64) -> Result<(usize, Vec<C>)> {
    let p = distribution(v, axes, b)?;
    let result = sample(&p, 1, seed)?[0];
    let mut w = projected(v, axes, b)?;
    for (i, z) in w.iter_mut().enumerate() {
        if extract(i, axes) == result {
            *z /= p[result].sqrt()
        } else {
            *z = C::default()
        }
    }
    for &q in axes.iter().rev() {
        rotate(&mut w, q, b, true)?
    }
    valid(&w)?;
    Ok((result, w))
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pauli {
    I,
    X,
    Y,
    Z,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Observable {
    Sum(Vec<(f64, Vec<(u8, Pauli)>)>),
    Hermitian(Matrix),
}
fn hermitian(m: &Matrix, tol: f64) -> Result<()> {
    if !tol.is_finite() || !(0.0..=1e-6).contains(&tol) {
        return Err(Error::Type);
    }
    if !m.is_square() || !m.nrows().is_power_of_two() {
        return Err(Error::Dimension);
    }
    if m.iter().any(|x| !x.is_finite()) {
        return Err(Error::NonFinite);
    }
    for i in 0..m.nrows() {
        for j in 0..=i {
            if (m[(i, j)] - m[(j, i)].conj()).norm() > tol {
                return Err(Error::NonHermitian);
            }
        }
    }
    Ok(())
}
impl Observable {
    pub fn apply(&self, v: &[C]) -> Result<Vec<C>> {
        valid(v)?;
        if v.len() > 1 << 24 {
            return Err(Error::Budget);
        }
        let mut out = vec![C::default(); v.len()];
        match self {
            Self::Hermitian(m) => {
                hermitian(m, TOL)?;
                if m.nrows() != v.len() {
                    return Err(Error::Dimension);
                }
                for (i, y) in out.iter_mut().enumerate() {
                    *y = (0..v.len()).map(|j| m[(i, j)] * v[j]).sum()
                }
            }
            Self::Sum(terms) => {
                for (weight, ops) in terms {
                    if !weight.is_finite() {
                        return Err(Error::NonFinite);
                    }
                    check_axes(v.len(), &ops.iter().map(|p| p.0).collect::<Vec<_>>())?;
                    for (i, &z) in v.iter().enumerate() {
                        let mut j = i;
                        let mut a = z * weight;
                        for &(q, p) in ops {
                            let bit = 1 << q;
                            if matches!(p, Pauli::X | Pauli::Y) {
                                j ^= bit
                            }
                            if matches!(p, Pauli::Z | Pauli::Y) && i & bit != 0 {
                                a = -a
                            }
                            if p == Pauli::Y {
                                a *= C::i()
                            }
                        }
                        out[j] += a;
                    }
                }
            }
        }
        if out.iter().any(|x| !x.is_finite()) {
            return Err(Error::NonFinite);
        }
        Ok(out)
    }
    pub fn expectation(&self, v: &[C]) -> Result<f64> {
        finite(dot(v, &self.apply(v)?).re)
    }
    pub fn variance(&self, v: &[C]) -> Result<f64> {
        let w = self.apply(v)?;
        let e = dot(v, &w).re;
        finite(w.iter().zip(v).map(|(x, y)| (*x - e * y).norm_sqr()).sum())
    }
}
fn finite(x: f64) -> Result<f64> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(Error::NonFinite)
    }
}
pub fn correlation(v: &[C], a: &Observable, b: &Observable) -> Result<f64> {
    let av = a.apply(v)?;
    let bv = b.apply(v)?;
    finite(dot(&av, &bv).re - dot(v, &av).re * dot(v, &bv).re)
}
pub fn shannon(p: &[f64]) -> Result<f64> {
    sample(p, 0, 0)?;
    Ok(entropy(p))
}
fn entropy(p: &[f64]) -> f64 {
    -p.iter()
        .filter(|x| **x > 0.)
        .map(|x| x * x.log2())
        .sum::<f64>()
}
pub fn partial_trace(v: &[C], keep: &[u8]) -> Result<Matrix> {
    valid(v)?;
    let mask = check_axes(v.len(), keep)?;
    let d = 1 << keep.len();
    if d > 1024 || v.len() > 1 << 24 {
        return Err(Error::Budget);
    }
    let other: Vec<_> = (0..v.len().ilog2() as u8)
        .filter(|q| mask & (1 << q) == 0)
        .collect();
    let mut a = Matrix::zeros(d, v.len() / d);
    for (i, z) in v.iter().enumerate() {
        a[(extract(i, keep), extract(i, &other))] = *z;
    }
    Ok(&a * a.adjoint())
}
fn spectrum(m: &Matrix, tol: f64) -> Result<SymmetricEigen<C, nalgebra::Dyn>> {
    if m.nrows() > 1024 {
        return Err(Error::Budget);
    }
    hermitian(m, tol)?;
    let eigen = SymmetricEigen::try_new(m.clone(), f64::EPSILON, 100_000).ok_or(Error::Norm)?;
    if eigen
        .eigenvalues
        .iter()
        .any(|x| !x.is_finite() || *x < -tol)
    {
        return Err(Error::Norm);
    }
    Ok(eigen)
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Density {
    matrix: Matrix,
    tol: f64,
}
impl Density {
    pub fn validate(&self) -> Result<()> {
        Self::new(self.matrix.clone(), self.tol).map(|_| ())
    }
    pub fn dimension(&self) -> usize {
        self.matrix.nrows()
    }
    pub(crate) fn diagonal(&self, i: usize) -> f64 {
        self.matrix[(i, i)].re.clamp(0., 1.)
    }
    pub fn new(matrix: Matrix, tol: f64) -> Result<Self> {
        let e = spectrum(&matrix, tol)?;
        if (e.eigenvalues.sum() - 1.).abs() > tol {
            return Err(Error::Norm);
        }
        Ok(Self { matrix, tol })
    }
    pub fn purity(&self) -> f64 {
        self.matrix.norm_squared()
    }
    pub fn entropy(&self) -> Result<f64> {
        Ok(entropy(
            spectrum(&self.matrix, self.tol)?.eigenvalues.as_slice(),
        ))
    }
    pub fn fidelity(&self, other: &Self) -> Result<f64> {
        if self.matrix.shape() != other.matrix.shape() {
            return Err(Error::Dimension);
        }
        let e = spectrum(&self.matrix, self.tol)?;
        let sq = &e.eigenvectors
            * Matrix::from_diagonal(&e.eigenvalues.map(|x| C::from(x.max(0.).sqrt())))
            * e.eigenvectors.adjoint();
        let z = spectrum(&(&sq * &other.matrix * &sq), self.tol)?;
        Ok(z.eigenvalues
            .iter()
            .map(|x| x.max(0.).sqrt())
            .sum::<f64>()
            .powi(2)
            .min(1.))
    }
}
pub fn entanglement(v: &[C], keep: &[u8]) -> Result<f64> {
    Density::new(partial_trace(v, keep)?, TOL)?.entropy()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Operation {
    Purity,
    Entropy,
    Marginal(Vec<u8>, Basis, usize),
    Moment(Observable, bool),
    Norm,
    Shannon,
}
impl Operation {
    pub fn evaluate(&self, v: &[C]) -> Result<Value> {
        valid(v)?;
        Ok(match self {
            Self::Marginal(q, b, n) => Value::Prob(marginal_probability(v, q, *b, *n)?),
            Self::Moment(o, var) => Value::Float(if *var {
                o.variance(v)?
            } else {
                o.expectation(v)?
            }),
            Self::Purity => Value::Float(1.),
            Self::Entropy => Value::Float(0.),
            Self::Norm => Value::Float(norm(v)),
            Self::Shannon => Value::Float(shannon(
                &v.iter().map(|z| z.norm_sqr()).collect::<Vec<_>>(),
            )?),
        })
    }
}
