//! Validated, borrowed inputs. No implicit densification.
pub use crate::structured::{Generator, Tensor};
use crate::{
    dense::{Complex128 as C, TOL},
    quantum::Density,
    *,
};
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Precision {
    Complex64,
    Complex128,
    ExactCounts,
    Float64,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Approximation {
    pub discarded_weight: f64,
    pub max_bond: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub precision: Precision,
    pub truncation: Option<Approximation>,
}
impl Default for Metadata {
    fn default() -> Self {
        Self {
            precision: Precision::Complex128,
            truncation: None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Capability {
    Probability,
    Amplitude,
    Purity,
    Entropy,
}
pub trait Representation {
    fn validate(&self) -> Result<()>;
    fn supports(&self, op: Capability) -> bool;
    fn probability(&self, index: u64) -> Result<f64>;
    fn amplitude(&self, _index: u64) -> Result<C> {
        Err(Error::Unsupported)
    }
}
pub enum State<'a> {
    Dense(&'a [C]),
    Stabilizer(&'a [Generator]),
    Network(&'a [Tensor]),
    Sparse(u8, &'a BTreeMap<u64, C>),
    Counts(u8, &'a BTreeMap<u64, u64>),
    Distribution(&'a [f64]),
    Mixed(&'a Density),
    /// One signed Z generator per qubit. General stabilizer tableaux are unsupported.
    ZStabilizer(&'a [bool]),
    /// Qubit 0 first. Each site has a pair of left by right matrices.
    Mps(&'a [[quantum::Matrix; 2]]),
    /// Tensor product network of disconnected normalized factors, least significant first.
    Product(&'a [Vec<C>]),
}
fn dimension(n: u8) -> Result<u64> {
    if !(1..=62).contains(&n) {
        Err(Error::Dimension)
    } else {
        Ok(1 << n)
    }
}
fn size(n: usize) -> Result<u8> {
    if !n.is_power_of_two() || n < 2 {
        return Err(Error::Dimension);
    }
    Ok(n.ilog2() as u8)
}
fn total(m: &BTreeMap<u64, u64>) -> Result<u64> {
    let n = m
        .values()
        .try_fold(0u64, |a, b| a.checked_add(*b).ok_or(Error::Overflow))?;
    if n == 0 {
        Err(Error::Norm)
    } else {
        Ok(n)
    }
}
impl State<'_> {
    fn len_checked(&self) -> Result<u64> {
        match self {
            Self::Sparse(n, _) | Self::Counts(n, _) => dimension(*n),
            Self::Stabilizer(v) => dimension(v.len().try_into().map_err(|_| Error::Dimension)?),
            Self::Network(v) => dimension(v.len().try_into().map_err(|_| Error::Dimension)?),
            Self::Dense(v) => dimension(size(v.len())?),
            Self::Distribution(v) => dimension(size(v.len())?),
            Self::ZStabilizer(v) => dimension(v.len().try_into().map_err(|_| Error::Dimension)?),
            Self::Mixed(m) => Ok(m.dimension() as u64),
            Self::Mps(sites) => dimension(sites.len().try_into().map_err(|_| Error::Dimension)?),
            Self::Product(v) => dimension(v.iter().try_fold(0u8, |n, x| {
                n.checked_add(size(x.len())?).ok_or(Error::Dimension)
            })?),
        }
    }
}
impl Representation for State<'_> {
    fn validate(&self) -> Result<()> {
        let n = self.len_checked()?;
        match self {
            Self::Stabilizer(g) => structured::stabilizer(g, 0).map(|_| ()),
            Self::Network(s) => structured::network(s, None).map(|_| ()),
            Self::Mixed(m) => m.validate(),
            Self::Dense(v) => dense::validate(v, size(v.len())?),
            Self::Sparse(_, m) => {
                if m.keys().any(|i| *i >= n) {
                    return Err(Error::Dimension);
                }
                if m.values().any(|z| !z.is_finite()) {
                    return Err(Error::NonFinite);
                }
                if (m.values().map(|z| z.norm_sqr()).sum::<f64>() - 1.).abs() > TOL {
                    return Err(Error::Norm);
                }
                Ok(())
            }
            Self::Counts(_, m) => {
                if m.keys().any(|i| *i >= n) {
                    return Err(Error::Dimension);
                }
                total(m)?;
                Ok(())
            }
            Self::Distribution(v) => quantum::shannon(v).map(|_| ()),
            Self::Product(v) => {
                for x in *v {
                    dense::validate(x, size(x.len())?)?
                }
                Ok(())
            }
            Self::Mps(sites) => {
                let mut env = quantum::Matrix::identity(1, 1);
                for [a, b] in *sites {
                    if a.shape() != b.shape() || a.nrows() != env.nrows() || a.ncols() == 0 {
                        return Err(Error::Dimension);
                    }
                    if a.ncols() > 512 {
                        return Err(Error::Budget);
                    }
                    if a.iter().chain(b.iter()).any(|x| !x.is_finite()) {
                        return Err(Error::NonFinite);
                    }
                    env = a.adjoint() * &env * a + b.adjoint() * &env * b;
                }
                if env.nrows() != 1
                    || !env[(0, 0)].is_finite()
                    || (env[(0, 0)] - C::from(1.)).norm() > TOL
                {
                    return Err(Error::Norm);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    fn supports(&self, op: Capability) -> bool {
        match op {
            Capability::Probability => true,
            Capability::Amplitude => matches!(
                self,
                Self::Dense(_)
                    | Self::Sparse(..)
                    | Self::Product(_)
                    | Self::Mps(_)
                    | Self::Network(_)
            ),
            _ => !matches!(self, Self::Counts(..) | Self::Distribution(_)),
        }
    }
    fn probability(&self, i: u64) -> Result<f64> {
        if i >= self.len_checked()? {
            return Err(Error::Dimension);
        }
        match self {
            Self::Counts(_, m) => Ok(m.get(&i).copied().unwrap_or(0) as f64 / total(m)? as f64),
            Self::Distribution(v) => Ok(v[i as usize].min(1.)),
            Self::Stabilizer(g) => structured::stabilizer(g, i),
            Self::Mixed(m) => Ok(m.diagonal(i as usize)),
            Self::ZStabilizer(signs) => Ok(
                if signs
                    .iter()
                    .enumerate()
                    .all(|(q, b)| ((i >> q) & 1 == 1) == *b)
                {
                    1.
                } else {
                    0.
                },
            ),
            _ => dense::probability(self.amplitude(i)?),
        }
    }
    fn amplitude(&self, mut i: u64) -> Result<C> {
        if i >= self.len_checked()? {
            return Err(Error::Dimension);
        }
        match self {
            Self::Network(s) => structured::network(s, Some(i)),
            Self::Dense(v) => Ok(v[i as usize]),
            Self::Sparse(_, m) => Ok(m.get(&i).copied().unwrap_or_default()),
            Self::Product(v) => {
                let mut z = C::from(1.);
                for x in *v {
                    z *= x[i as usize % x.len()];
                    i /= x.len() as u64
                }
                Ok(z)
            }
            Self::Mps(sites) => {
                let mut a = quantum::Matrix::identity(1, 1);
                for site in *sites {
                    let b = &site[(i & 1) as usize];
                    if b.nrows() != a.ncols() || b.ncols() == 0 || b.ncols() > 512 {
                        return Err(Error::Dimension);
                    }
                    a *= b;
                    i >>= 1;
                }
                Ok(a[(0, 0)])
            }
            _ => Err(Error::Unsupported),
        }
    }
}

/// Immutable payload for an observation column or a named attachment.
/// Dense primary vectors remain in state.seg.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Payload {
    /// Caller-reported absolute Z probability errors, per outcome. No global bound.
    Reported(Box<Payload>, BTreeMap<u64, f64>),
    Stabilizer(Vec<Generator>),
    Network(Vec<Tensor>),
    Sparse(u8, BTreeMap<u64, C>),
    Counts(u8, BTreeMap<u64, u64>),
    Distribution(Vec<f64>),
    Mixed(Density),
    ZStabilizer(Vec<bool>),
    Mps(Vec<[quantum::Matrix; 2]>),
    Product(Vec<Vec<C>>),
    Single(Vec<num_complex::Complex32>),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    pub data: Payload,
    pub truncation: Option<Approximation>,
}
impl Observation {
    /// Admission charge for resident data. Map slots carry a conservative
    /// allowance for node overhead. Temporary workspace is separate.
    pub fn memory_charge(&self) -> usize {
        let data = match self.payload() {
            Payload::Reported(..) => return usize::MAX,
            Payload::Single(v) => v.len() * 8,
            Payload::Distribution(v) => v.len() * 8,
            Payload::Counts(_, x) => x.len() * 128,
            Payload::Sparse(_, x) => x.len() * 128,
            Payload::Mixed(m) => m.dimension().saturating_pow(2).saturating_mul(16),
            Payload::ZStabilizer(v) => v.len(),
            Payload::Stabilizer(v) => std::mem::size_of_val(v.as_slice()),
            Payload::Mps(v) => {
                std::mem::size_of_val(v.as_slice())
                    + v.iter().flatten().map(|m| m.len() * 16).sum::<usize>()
            }
            Payload::Product(v) => {
                std::mem::size_of_val(v.as_slice()) + v.iter().map(|x| x.len() * 16).sum::<usize>()
            }
            Payload::Network(v) => {
                std::mem::size_of_val(v.as_slice())
                    + v.iter()
                        .map(|x| x.bonds.len() + x.entries.len() * 16)
                        .sum::<usize>()
            }
        };
        data.saturating_add(std::mem::size_of::<Self>() + 128)
            .saturating_add(
                self.estimates()
                    .map_or(0, |m| 128 * m.len() + std::mem::size_of::<Payload>()),
            )
    }
    pub fn payload(&self) -> &Payload {
        match &self.data {
            Payload::Reported(p, _) => p,
            other => other,
        }
    }
    pub fn with_estimates(mut self, estimates: BTreeMap<u64, f64>) -> Result<Self> {
        if matches!(self.data, Payload::Reported(..)) {
            return Err(Error::Type);
        }
        self.data = Payload::Reported(Box::new(self.data), estimates);
        self.validate()?;
        Ok(self)
    }
    pub fn estimates(&self) -> Option<&BTreeMap<u64, f64>> {
        if let Payload::Reported(_, values) = &self.data {
            Some(values)
        } else {
            None
        }
    }
    pub fn kind(&self) -> &'static str {
        match self.payload() {
            Payload::Stabilizer(_) => "stabilizer",
            Payload::ZStabilizer(_) => "z_stabilizer",
            Payload::Network(_) => "network",
            Payload::Mps(_) => "mps",
            Payload::Product(_) => "product",
            Payload::Sparse(..) => "sparse",
            Payload::Single(_) => "single",
            Payload::Counts(..) => "counts",
            Payload::Distribution(_) => "distribution",
            Payload::Mixed(_) => "density",
            Payload::Reported(..) => "invalid",
        }
    }
    pub fn evaluate(&self, op: &quantum::Operation, budget: usize) -> Result<Value> {
        use quantum::{Basis, Operation};
        match op {
            Operation::Marginal(q, Basis::Z, result) => {
                let bits = self.bits()?;
                quantum::check_axes(1usize << bits, q)?;
                if *result >= 1 << q.len() {
                    return Err(Error::Dimension);
                }
                if q.iter().copied().eq(0..bits) {
                    return self.probability(*result as u64).map(Value::Prob);
                }
                let mass = self
                    .masses(budget / 64)?
                    .iter()
                    .filter(|(i, _)| quantum::extract(*i as usize, q) == *result)
                    .map(|p| p.1)
                    .sum::<f64>();
                Ok(Value::Prob(mass.min(1.)))
            }
            Operation::Shannon => {
                let points = self.masses(budget / 64)?;
                let total = points.iter().map(|x| x.1).sum::<f64>();
                if total <= 0. || !total.is_finite() {
                    return Err(Error::Norm);
                }
                let p = points.iter().map(|x| x.1 / total).collect::<Vec<_>>();
                quantum::shannon(&p).map(Value::Float)
            }
            Operation::Entropy | Operation::Purity => {
                let entropy = matches!(op, Operation::Entropy);
                let x = match self.payload() {
                    Payload::Mixed(m) => {
                        if entropy {
                            m.entropy()?
                        } else {
                            m.purity()
                        }
                    }
                    Payload::Distribution(_) | Payload::Counts(..) => {
                        return Err(Error::Unsupported)
                    }
                    _ => {
                        if entropy {
                            0.
                        } else {
                            1.
                        }
                    }
                };
                Ok(Value::Float(x))
            }
            _ => Err(Error::Unsupported),
        }
    }
    /// Positive computational outcomes. Sparse sources never expand to 2^n.
    pub fn masses(&self, limit: usize) -> Result<Vec<(u64, f64)>> {
        let mut points = Vec::new();
        match self.payload() {
            Payload::Counts(_, m) => {
                if m.len() > limit {
                    return Err(Error::Budget);
                }
                let sum = total(m)? as f64;
                points.extend(
                    m.iter()
                        .filter(|(_, x)| **x > 0)
                        .map(|(i, x)| (*i, *x as f64 / sum)),
                );
            }
            Payload::Sparse(_, m) => {
                if m.len() > limit {
                    return Err(Error::Budget);
                }
                for (&i, z) in m {
                    let p = dense::probability(*z)?;
                    if p > 0. {
                        points.push((i, p));
                    }
                }
            }
            Payload::ZStabilizer(signs) => {
                if limit == 0 {
                    return Err(Error::Budget);
                }
                self.bits()?;
                points.push((
                    signs
                        .iter()
                        .enumerate()
                        .fold(0, |i, (q, b)| i | (u64::from(*b) << q)),
                    1.,
                ));
            }
            _ => {
                let n = 1usize
                    .checked_shl(self.bits()?.into())
                    .ok_or(Error::Budget)?;
                if n > limit || n > 1 << 24 {
                    return Err(Error::Budget);
                }
                for i in 0..n {
                    let p = self.probability(i as u64)?;
                    if p > 0. {
                        points.push((i as u64, p));
                    }
                }
            }
        }
        Ok(points)
    }
    pub fn bits(&self) -> Result<u8> {
        match self.payload() {
            Payload::Single(v) => size(v.len()),
            _ => Ok(self.view()?.len_checked()?.ilog2() as u8),
        }
    }
    pub fn metadata(&self) -> Metadata {
        Metadata {
            truncation: self.truncation,
            precision: match self.payload() {
                Payload::Counts(..) => Precision::ExactCounts,
                Payload::Distribution(_) => Precision::Float64,
                Payload::Single(_) => Precision::Complex64,
                _ => Precision::Complex128,
            },
        }
    }
    fn view(&self) -> Result<State<'_>> {
        Ok(match self.payload() {
            Payload::Stabilizer(v) => State::Stabilizer(v),
            Payload::Network(v) => State::Network(v),
            Payload::Sparse(n, x) => State::Sparse(*n, x),
            Payload::Counts(n, x) => State::Counts(*n, x),
            Payload::Distribution(v) => State::Distribution(v),
            Payload::Mixed(m) => State::Mixed(m),
            Payload::ZStabilizer(v) => State::ZStabilizer(v),
            Payload::Mps(m) => State::Mps(m),
            Payload::Product(v) => State::Product(v),
            Payload::Single(_) => return Err(Error::Unsupported),
            Payload::Reported(..) => return Err(Error::Type),
        })
    }
}
impl Representation for Observation {
    fn validate(&self) -> Result<()> {
        if let Some(estimates) = self.estimates() {
            if estimates.is_empty() || matches!(self.payload(), Payload::Reported(..)) {
                return Err(Error::Type);
            }
            let n = dimension(self.bits()?)?;
            for (&i, x) in estimates {
                if i >= n {
                    return Err(Error::Dimension);
                }
                if !(0.0..=1.0).contains(x) {
                    return Err(Error::Probability);
                }
            }
        }
        if let Some(a) = self.truncation {
            if let Payload::Mps(sites) = self.payload() {
                if sites.iter().any(|site| site[0].ncols() > a.max_bond) {
                    return Err(Error::Dimension);
                }
            }
            if !matches!(self.payload(), Payload::Mps(_))
                || !(0.0..=1.).contains(&a.discarded_weight)
                || a.max_bond == 0
            {
                return Err(Error::Type);
            }
        }
        if let Payload::Single(v) = self.payload() {
            size(v.len())?;
            if v.iter().any(|z| !z.is_finite()) {
                return Err(Error::NonFinite);
            }
            let s = v
                .iter()
                .map(|x| (x.re as f64).powi(2) + (x.im as f64).powi(2))
                .sum::<f64>();
            if (s - 1.).abs() > 1e-6 {
                return Err(Error::Norm);
            }
            return Ok(());
        }
        self.view()?.validate()
    }
    fn supports(&self, op: Capability) -> bool {
        if matches!(self.payload(), Payload::Single(_)) {
            true
        } else {
            self.view().is_ok_and(|v| v.supports(op))
        }
    }
    fn probability(&self, i: u64) -> Result<f64> {
        if matches!(self.payload(), Payload::Single(_)) {
            return Ok(self.amplitude(i)?.norm_sqr().min(1.));
        }
        self.view()?.probability(i)
    }
    fn amplitude(&self, i: u64) -> Result<C> {
        if let Payload::Single(v) = self.payload() {
            let z = v
                .get(usize::try_from(i).map_err(|_| Error::Dimension)?)
                .ok_or(Error::Dimension)?;
            return Ok(C::new(z.re.into(), z.im.into()));
        }
        self.view()?.amplitude(i)
    }
}
