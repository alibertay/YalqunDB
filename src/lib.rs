use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq)]
pub enum Error {
    Missing,
    Null,
    Overflow,
    Probability,
    Type,
    Syntax(String),
    Unknown(String),
    Duplicate(String),
    Cycle,
    ForbiddenWrite,
    Conflict,
    Context,
    Unsupported,
    Budget,
    NonHermitian,
    InvalidBasis,
    Dimension,
    NonFinite,
    Norm,
    BitOrder,
    NotFound,
    Busy,
    Corrupt,
    CommitUnknown,
    SchemaChange,
    Io(String),
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
pub type Rid = u64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Prob,
    Rid,
    Bool,
    State(u8),
    Observation(u8),
    Unit,
    I64,
    F64,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Null,
    Int(i64),
    Float(f64),
    Prob(f64),
    Rid(Rid),
    Bool(bool),
    Block { offset: u64, bits: u8 },
    Observed { token: u64, bits: u8 },
}
impl Value {
    pub fn check(self, t: Type) -> Result<Self> {
        match (self, t) {
            (Self::Null, _) => Err(Error::Null),
            (Self::Prob(x), Type::Prob) if !(0.0..=1.0).contains(&x) => Err(Error::Probability),
            (Self::Float(x), Type::F64) if x.is_finite() => Ok(self),
            (Self::Int(_), Type::I64)
            | (Self::Bool(_), Type::Bool)
            | (Self::Prob(_), Type::Prob)
            | (Self::Rid(_), Type::Rid) => Ok(self),
            (Self::Observed { bits, .. }, Type::Observation(n))
            | (Self::Block { bits, .. }, Type::State(n))
                if bits == n =>
            {
                Ok(self)
            }
            _ => Err(Error::Type),
        }
    }
    pub fn rid(n: u128) -> Result<Self> {
        Ok(Self::Rid(n.try_into().map_err(|_| Error::Overflow)?))
    }
}
#[test]
fn distinct_errors() {
    let check = |x: Option<Value>| x.ok_or(Error::Missing)?.check(Type::Prob);
    assert_eq!(check(None), Err(Error::Missing));
    assert_eq!(check(Some(Value::Null)), Err(Error::Null));
    assert_eq!(Value::rid(u128::MAX), Err(Error::Overflow));
    for x in [f64::NAN, 1.1, -0.1] {
        assert_eq!(check(Some(Value::Prob(x))), Err(Error::Probability))
    }
}
mod db;
pub mod dense;
pub mod ir;
pub mod parser;
mod storage;
pub use storage::stream::{Ranked, Ranking};
pub mod vm;
pub use db::*;

pub mod context;
pub use context::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Eviction {
    Lru,
    Fifo,
}

pub mod quantum;
pub mod telemetry;

pub mod predicate;
pub use predicate::Strategy;

pub mod representation;
pub mod structured;

type ObservationMap =
    std::collections::BTreeMap<(Rid, String), std::sync::Arc<representation::Observation>>;
