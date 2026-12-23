use crate::{ir::Program, parser::Expr, *};
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Strategy {
    #[default]
    Auto,
    Mask,
    Bdd,
    Expression,
}
#[derive(Clone, Debug)]
pub enum Bits {
    Mask(Mask),
    Bdd {
        nodes: Vec<(u8, usize, usize)>,
        root: usize,
        required: u64,
    },
    Expression,
}
impl Bits {
    pub fn compile(terms: &[Mask], any: bool, choice: Strategy, budget: usize) -> Self {
        if choice == Strategy::Expression
            || terms.is_empty()
            || terms.iter().any(|x| x.width.is_some())
        {
            return Self::Expression;
        }
        let required = terms.iter().fold(0, |x, m| x | m.mask);
        if choice != Strategy::Bdd && (!any || terms.len() == 1) {
            let mut out = Mask {
                mask: 0,
                value: 0,
                width: None,
            };
            for m in terms {
                if (out.value ^ m.value) & out.mask & m.mask != 0 {
                    return Self::Expression;
                }
                out.mask |= m.mask;
                out.value |= m.value;
            }
            return Self::Mask(out);
        }
        if choice == Strategy::Mask || terms.iter().any(|m| m.mask.count_ones() != 1) {
            return Self::Expression;
        }
        // A reduced ordered chain for a disjunction or conjunction of single-bit literals.
        let mut nodes = vec![];
        let mut root = usize::from(!any);
        for bit in (0..40).rev() {
            let mut lo = root;
            let mut hi = root;
            for m in terms.iter().filter(|m| m.mask == 1 << bit) {
                if (m.value == 0) == any {
                    lo = usize::from(any)
                } else {
                    hi = usize::from(any)
                }
            }
            if lo == hi {
                root = lo;
                continue;
            }
            if nodes.len() >= budget {
                return Self::Expression;
            }
            nodes.push((bit, lo, hi));
            root = nodes.len() + 1;
        }
        Self::Bdd {
            nodes,
            root,
            required,
        }
    }
    pub fn test(&self, c: Option<Context>) -> Result<Option<bool>> {
        match self {
            Self::Expression => Ok(None),
            Self::Mask(m) => Ok(m.matches(c.ok_or(Error::Context)?).ok()),
            Self::Bdd {
                nodes,
                root,
                required,
            } => {
                let c = c.ok_or(Error::Context)?;
                if required >> c.width != 0 {
                    return Ok(None);
                }
                let mut i = *root;
                while i > 1 {
                    let (q, l, h) = nodes[i - 2];
                    i = if c.bit(q)? { h } else { l }
                }
                Ok(Some(i == 1))
            }
        }
    }
}
#[derive(Debug, Clone)]
pub struct Extra {
    pub programs: Vec<Program>,
    pub any: bool,
    pub masks: Vec<Mask>,
    pub proof: Option<Proof>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Proof {
    pub reason: &'static str,
    pub result: bool,
}
struct Bound<'a> {
    field: &'a str,
    axes: Option<&'a [u8]>,
    basis: quantum::Basis,
    width: usize,
    outcome: usize,
    x: f64,
    lower: bool,
    strict: bool,
}
fn bound(e: &Expr) -> Option<Bound<'_>> {
    let (a, b, op) = match e {
        Expr::Ge(a, b) => (a, b, ">="),
        Expr::Compare(op, a, b) => (a, b, op.as_str()),
        _ => return None,
    };
    if !matches!(op, ">=" | ">" | "<" | "<=") {
        return None;
    }
    let (field, axes, basis, width, outcome) = match &**a {
        Expr::Call(k, args) if k == "probability" => {
            let [Expr::Name(field), Expr::Bits(bits)] = args.as_slice() else {
                return None;
            };
            (
                field,
                None,
                quantum::Basis::Z,
                bits.len(),
                usize::from_str_radix(bits, 2).ok()?,
            )
        }
        Expr::Math(state, quantum::Operation::Marginal(q, b, r)) => {
            let Expr::Name(field) = &**state else {
                return None;
            };
            (field, Some(q.as_slice()), *b, q.len(), *r)
        }
        _ => return None,
    };
    let x = match &**b {
        Expr::Literal(Value::Float(x)) => *x,
        Expr::Literal(Value::Int(x)) if x.unsigned_abs() <= 1 << 53 => *x as f64,
        _ => return None,
    };
    Some(Bound {
        field,
        axes,
        basis,
        width,
        outcome,
        x,
        lower: op.starts_with('>'),
        strict: op.len() == 1,
    })
}
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub proof: Proof,
    // The gap left after all compatible facts. Only structural proofs omit it.
    pub observation: Option<(String, f64)>,
}
impl Step {
    pub(crate) fn applies(&self, row: &vm::Row, store: &storage::Store) -> bool {
        let Some((field, gap)) = &self.observation else {
            return true;
        };
        let Some(Value::Observed { token, .. }) = row.get(field) else {
            return false;
        };
        let Some(data) = store.payloads.get(token) else {
            return false;
        };
        use representation::Payload;
        // An estimate can only make the test stricter. The numeric bound comes
        // from validation of the stored values, never from a caller assertion.
        let allowance = match data.payload() {
            Payload::Counts(..) | Payload::Distribution(_) => 8. * dense::TOL,
            Payload::Single(v) => 1e-6 + 8. * f64::EPSILON * v.len() as f64,
            _ => return false,
        };
        let reported = data.estimates().map_or(0., |m| m.values().sum::<f64>());
        *gap > allowance + reported
    }
}

fn infer(previous: &[Expr], target: &Expr, any: bool, observed: bool) -> Option<Step> {
    let b = bound(target)?;
    let simple = |reason, result| {
        Some(Step {
            proof: Proof { reason, result },
            observation: None,
        })
    };
    let mut lower = BTreeMap::<usize, f64>::new();
    let mut upper = BTreeMap::<usize, f64>::new();
    let mut compatible = false;
    for mut a in previous.iter().filter_map(bound) {
        if a.field != b.field || a.axes != b.axes || a.basis != b.basis || a.width != b.width {
            continue;
        }
        // Reaching this term means all earlier AND terms were true, or all
        // earlier OR terms false. Negation flips both direction and equality.
        if any {
            a.lower = !a.lower;
            a.strict = !a.strict;
        }
        if a.outcome == b.outcome {
            let stronger = if a.lower { a.x > b.x } else { a.x < b.x };
            if a.lower == b.lower && (stronger || a.x == b.x && (a.strict || !b.strict)) {
                return simple("threshold implication", true);
            }
            if a.lower != b.lower && (stronger || a.x == b.x && (a.strict || b.strict)) {
                return simple("inconsistent thresholds", false);
            }
        }
        if observed && b.axes.is_some() {
            continue;
        }
        compatible = true;
        if a.outcome != b.outcome && (0.0..=1.0).contains(&a.x) {
            if a.lower {
                let x = lower.entry(a.outcome).or_insert(0.);
                *x = x.max(a.x);
            } else {
                let x = upper.entry(a.outcome).or_insert(1.);
                *x = x.min(a.x);
            }
        }
    }
    if !compatible || b.basis != quantum::Basis::Z {
        return None;
    }
    let y = b.x;
    if b.lower && (y > 1. || y == 1. && b.strict) || !b.lower && (y < 0. || y == 0. && b.strict) {
        return (!observed)
            .then(|| simple("probability range", false))
            .flatten();
    }
    if b.lower && (y < 0. || y == 0. && !b.strict) || !b.lower && (y > 1. || y == 1. && !b.strict) {
        return (!observed)
            .then(|| simple("probability range", true))
            .flatten();
    }
    let margin = 8. * dense::TOL + 8. * f64::EPSILON * (previous.len() + 1) as f64;
    let make = |reason, result, gap| Step {
        proof: Proof { reason, result },
        observation: observed.then(|| (b.field.to_owned(), gap)),
    };
    let excess = lower.values().sum::<f64>() + y - 1.;
    if !lower.is_empty() && excess > margin {
        return Some(make("exclusive Z outcomes", !b.lower, excess - margin));
    }
    if upper.len() + 1 == 1usize.checked_shl(b.width.try_into().ok()?)? {
        let gap = 1. - upper.values().sum::<f64>() - y;
        if gap > margin {
            return Some(make("complementary Z outcomes", b.lower, gap - margin));
        }
    }
    None
}

pub fn proof(a: &Expr, b: &Expr) -> Option<Proof> {
    infer(std::slice::from_ref(a), b, false, false).map(|step| step.proof)
}
pub(crate) fn chain(
    terms: &[Expr],
    any: bool,
    s: &parser::Schema,
    env: &BTreeMap<String, usize>,
) -> Vec<Option<Step>> {
    terms
        .iter()
        .enumerate()
        .map(|(j, target)| {
            let b = bound(target)?;
            if env.contains_key(b.field) {
                return None;
            }
            let ty = s.fields.get(b.field)?.ty;
            infer(&terms[..j], target, any, matches!(ty, Type::Observation(_)))
        })
        .collect()
}

use crate::ir::{Graph, Op};
use std::collections::BTreeMap;

#[derive(Default)]
struct Builder {
    nodes: Vec<(u8, usize, usize)>,
    unique: BTreeMap<(u8, usize, usize), usize>,
    applied: BTreeMap<(bool, usize, usize), usize>,
    budget: usize,
    required: u64,
}
impl Builder {
    fn node(&mut self, q: u8, l: usize, h: usize) -> Option<usize> {
        if l == h {
            return Some(l);
        }
        let key = (q, l, h);
        if let Some(i) = self.unique.get(&key) {
            return Some(*i);
        }
        if self.nodes.len() >= self.budget {
            return None;
        }
        self.nodes.push(key);
        let id = self.nodes.len() + 1;
        self.unique.insert(key, id);
        Some(id)
    }
    fn apply(&mut self, any: bool, x: usize, y: usize) -> Option<usize> {
        let (a, b) = (x.min(y), x.max(y));
        if a == b || a == usize::from(any) {
            return Some(a);
        }
        if a < 2 {
            return Some(b);
        }
        let key = (any, a, b);
        if let Some(i) = self.applied.get(&key) {
            return Some(*i);
        }
        if self.applied.len() >= self.budget.saturating_mul(4) {
            return None;
        }
        let (qa, la, ha) = self.nodes[a - 2];
        let (qb, lb, hb) = self.nodes[b - 2];
        let q = qa.min(qb);
        let l = self.apply(
            any,
            if q == qa { la } else { a },
            if q == qb { lb } else { b },
        )?;
        let h = self.apply(
            any,
            if q == qa { ha } else { a },
            if q == qb { hb } else { b },
        )?;
        let id = self.node(q, l, h)?;
        self.applied.insert(key, id);
        Some(id)
    }
    fn build(&mut self, g: &Graph, i: usize, depth: usize) -> Option<usize> {
        if depth > 64 {
            return None;
        }
        match &g.nodes[i].0 {
            Op::Bit(m) if m.width.is_none() && m.mask.count_ones() == 1 => {
                self.required |= m.mask;
                let h = usize::from(m.value != 0);
                self.node(m.mask.trailing_zeros() as u8, 1 - h, h)
            }
            Op::Logic(any, terms, _) => {
                let mut root = usize::from(!any);
                for &term in terms {
                    let rhs = self.build(g, term, depth + 1)?;
                    root = self.apply(*any, root, rhs)?;
                }
                Some(root)
            }
            _ => None,
        }
    }
}
impl Bits {
    pub fn plan(g: &Graph, i: usize, choice: Strategy, budget: usize) -> Self {
        if choice == Strategy::Expression {
            return Self::Expression;
        }
        let (any, terms) = match &g.nodes[i].0 {
            Op::Logic(any, terms, _) => (*any, terms.as_slice()),
            Op::Bit(_) => (false, std::slice::from_ref(&i)),
            _ => return Self::Expression,
        };
        let masks: Option<Vec<_>> = terms
            .iter()
            .map(|j| match &g.nodes[*j].0 {
                Op::Bit(m) => Some(*m),
                _ => None,
            })
            .collect();
        if let Some(masks) = masks {
            let flat = Self::compile(&masks, any, choice, budget);
            if !matches!(flat, Self::Expression) {
                return flat;
            }
        }
        if choice == Strategy::Mask {
            return Self::Expression;
        }
        let mut b = Builder {
            budget,
            ..Default::default()
        };
        match b.build(g, i, 0) {
            Some(root) => Self::Bdd {
                nodes: b.nodes,
                root,
                required: b.required,
            },
            None => Self::Expression,
        }
    }
}
