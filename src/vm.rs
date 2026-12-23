use super::{ir::*, *};
use std::collections::BTreeMap;
pub type Row = BTreeMap<String, Value>;
pub trait Reader {
    fn observed(&mut self, _token: u64, _index: u64) -> Result<f64> {
        Err(Error::Unsupported)
    }
    fn math(&mut self, _state: Value, _op: &quantum::Operation) -> Result<Value> {
        Err(Error::Unsupported)
    }
    fn probability(&mut self, offset: u64, bits: u8, index: u64) -> Result<f64>;
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Vm,
    Reference,
}
pub(crate) fn prob(r: &mut impl Reader, state: Value, i: u64) -> Result<Value> {
    if let Value::Observed { token, .. } = state {
        return Value::Prob(r.observed(token, i)?).check(Type::Prob);
    }
    let Value::Block { offset, bits } = state else {
        return Err(Error::Type);
    };
    Value::Prob(r.probability(offset, bits, i)?).check(Type::Prob)
}
pub(crate) fn compare(op: &str, a: Value, b: Value) -> Result<Value> {
    let num = |v| match v {
        Value::Prob(x) | Value::Float(x) => Ok(x),
        Value::Int(x) if x.unsigned_abs() <= 1 << 53 => Ok(x as f64),
        _ => Err(Error::Type),
    };
    let ord = match (a, b) {
        (Value::Int(x), Value::Int(y)) => x.cmp(&y),
        _ => num(a)?.partial_cmp(&num(b)?).ok_or(Error::NonFinite)?,
    };
    Ok(Value::Bool(match op {
        ">" => ord.is_gt(),
        "<" => ord.is_lt(),
        "<=" => ord.is_le(),
        "==" => ord.is_eq(),
        _ => ord.is_ge(),
    }))
}
fn ge(a: Value, b: Value) -> Result<Value> {
    compare(">=", a, b)
}
pub(crate) fn context(row: &Row) -> Result<Context> {
    let Some(Value::Rid(x)) = row.get("#context") else {
        return Err(Error::Context);
    };
    let width = x.ilog2() as u8;
    Ok(Context {
        width,
        index: x ^ (1 << width),
        sampled: false,
    })
}
pub(crate) fn pick(row: &Row, arms: &[(Mask, usize)]) -> Result<usize> {
    let c = context(row)?;
    for (m, i) in arms {
        if m.matches(c)? {
            return Ok(*i);
        }
    }
    Err(Error::Context)
}
fn load(row: &Row, k: &str) -> Result<Value> {
    row.get(k).copied().ok_or(Error::Missing)
}
impl Program {
    pub fn run(&self, mode: Mode, row: &Row, args: &Row, r: &mut impl Reader) -> Result<Value> {
        if mode == Mode::Reference
            || self
                .0
                .iter()
                .any(|(op, _)| matches!(op, Op::Logic(..) | Op::Pick(_)))
        {
            return self.reference(
                self.0.len().checked_sub(1).ok_or(Error::Missing)?,
                row,
                args,
                r,
            );
        }
        let mut reg = Vec::with_capacity(self.0.len());
        for (op, t) in &self.0 {
            let v = match op {
                Op::Logic(..) => unreachable!(),
                Op::Constant(v) => *v,
                Op::Bit(m) => Value::Bool(m.matches(context(row)?)?),
                Op::Pick(a) => reg[pick(row, a)?],
                Op::Compare(o, a, b) => compare(o, reg[*a], reg[*b])?,
                Op::Param(k) => load(args, k)?,
                Op::Field(k) => load(row, k)?,
                Op::Ge(a, b) => ge(reg[*a], reg[*b])?,
                Op::Math(i, op) => r.math(reg[*i], op)?,
                Op::Probability(a, i) => prob(r, reg[*a], *i)?,
            };
            reg.push(v.check(*t)?);
        }
        reg.pop().ok_or(Error::Missing)
    }
    fn reference(&self, i: usize, row: &Row, args: &Row, r: &mut impl Reader) -> Result<Value> {
        let (op, t) = &self.0[i];
        let v = match op {
            Op::Constant(v) => *v,
            Op::Bit(m) => Value::Bool(m.matches(context(row)?)?),
            Op::Logic(any, terms, _) => {
                for j in terms {
                    if self.reference(*j, row, args, r)? == Value::Bool(*any) {
                        return Ok(Value::Bool(*any));
                    }
                }
                Value::Bool(!*any)
            }
            Op::Pick(a) => self.reference(pick(row, a)?, row, args, r)?,
            Op::Compare(o, a, b) => compare(
                o,
                self.reference(*a, row, args, r)?,
                self.reference(*b, row, args, r)?,
            )?,
            Op::Param(k) => load(args, k)?,
            Op::Field(k) => load(row, k)?,
            Op::Ge(a, b) => ge(
                self.reference(*a, row, args, r)?,
                self.reference(*b, row, args, r)?,
            )?,
            Op::Math(i, op) => {
                let state = self.reference(*i, row, args, r)?;
                r.math(state, op)?
            }
            Op::Probability(a, j) => {
                let state = self.reference(*a, row, args, r)?;
                prob(r, state, *j)?
            }
        };
        v.check(*t)
    }
}
#[derive(Default, Clone, Copy)]
pub enum Policy {
    #[default]
    First,
    All,
}
/// All guards see the input row. Publish the staged row only after all actions succeed.
pub fn branches<T: Clone, A>(
    row: &mut T,
    policy: Policy,
    guards: &[(bool, A)],
    otherwise: Option<&A>,
    mut apply: impl FnMut(&mut T, &A) -> Result<()>,
) -> Result<()> {
    let mut tmp = row.clone();
    let mut matched = false;
    for (yes, action) in guards {
        if *yes {
            apply(&mut tmp, action)?;
            matched = true;
            if matches!(policy, Policy::First) {
                break;
            }
        }
    }
    if !matched {
        if let Some(a) = otherwise {
            apply(&mut tmp, a)?
        }
    }
    *row = tmp;
    Ok(())
}
#[test]
fn atomic_branches() {
    let mut x = 0;
    let add = |x: &mut i32, n: &i32| {
        *x += n;
        if *n < 0 {
            Err(Error::Type)
        } else {
            Ok(())
        }
    };
    let g = [(true, 1), (false, 7), (true, 2)];
    branches(&mut x, Policy::default(), &g, None, add).unwrap();
    assert_eq!(x, 1);
    branches(&mut x, Policy::All, &g, None, add).unwrap();
    assert_eq!(x, 4);
    branches(&mut x, Policy::All, &[], Some(&5), add).unwrap();
    assert_eq!(x, 9);
    assert!(branches(&mut x, Policy::All, &[(true, 8), (true, -1)], None, add).is_err());
    assert_eq!(x, 9);
}
