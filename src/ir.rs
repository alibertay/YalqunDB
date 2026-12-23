use super::{parser::*, *};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Constant(Value),
    Logic(bool, Vec<usize>, Vec<Option<predicate::Step>>),
    Bit(Mask),
    Pick(Vec<(Mask, usize)>),
    Compare(String, usize, usize),
    Field(String),
    Param(String),
    Ge(usize, usize),
    Probability(usize, u64),
    Math(usize, quantum::Operation),
}
#[derive(Debug, Default, Clone)]
pub struct Program(pub Vec<(Op, Type)>);
impl Program {
    pub fn reads(&self) -> Set<String> {
        self.0
            .iter()
            .filter_map(|(op, _)| match op {
                Op::Field(k) => Some(k.clone()),
                _ => None,
            })
            .collect()
    }
    fn emit(&mut self, op: Op, ty: Type) -> Result<usize> {
        if matches!(
            op,
            Op::Probability(..)
                | Op::Math(..)
                | Op::Field(_)
                | Op::Param(_)
                | Op::Ge(..)
                | Op::Compare(..)
        ) {
            if let Some(i) = self.0.iter().position(|(x, t)| *t == ty && *x == op) {
                return Ok(i);
            }
        }
        if self.0.len() >= 1024 {
            return Err(Error::Overflow);
        }
        self.0.push((op, ty));
        Ok(self.0.len() - 1)
    }
    fn lower(
        &mut self,
        s: &Schema,
        e: &Expr,
        env: &Map<String, usize>,
        scope: Namespace,
        stack: &mut Vec<String>,
    ) -> Result<usize> {
        match e {
            Expr::Logic(any, terms) => {
                let mut ids = vec![];
                for term in terms {
                    let i = self.lower(s, term, env, scope, stack)?;
                    if self.0[i].1 != Type::Bool {
                        return Err(Error::Type);
                    }
                    ids.push(i);
                }
                let proof = if matches!(scope, Namespace::Row) {
                    predicate::chain(terms, *any, s, env)
                } else {
                    Vec::new()
                };
                self.emit(Op::Logic(*any, ids, proof), Type::Bool)
            }
            Expr::Literal(v) => self.emit(
                Op::Constant(*v),
                match v {
                    Value::Int(_) => Type::I64,
                    Value::Float(_) => Type::F64,
                    Value::Bool(_) => Type::Bool,
                    _ => return Err(Error::Type),
                },
            ),
            Expr::Bit(m) => self.emit(Op::Bit(*m), Type::Bool),
            Expr::Case(arms) => {
                let mut out = vec![];
                let mut ty = None;
                for (mask, e) in arms {
                    let i = self.lower(s, e, env, scope, stack)?;
                    let t = self.0[i].1;
                    if ty.replace(t).is_some_and(|a| a != t) {
                        return Err(Error::Type);
                    }
                    out.push((*mask, i));
                }
                self.emit(Op::Pick(out), ty.ok_or(Error::Missing)?)
            }
            Expr::Math(x, op) => {
                let i = self.lower(s, x, env, scope, stack)?;
                let (Type::State(n) | Type::Observation(n)) = self.0[i].1 else {
                    return Err(Error::Type);
                };
                let t = if let quantum::Operation::Marginal(a, _, r) = op {
                    if a.iter().collect::<Set<_>>().len() != a.len()
                        || a.len() > n as usize
                        || a.iter().any(|q| *q >= n)
                        || *r >= 1 << a.len()
                    {
                        return Err(Error::BitOrder);
                    }
                    Type::Prob
                } else {
                    if let quantum::Operation::Moment(quantum::Observable::Sum(terms), _) = op {
                        for (_, factors) in terms {
                            let mut axes = Set::new();
                            if factors.iter().any(|(q, _)| *q >= n || !axes.insert(*q)) {
                                return Err(Error::BitOrder);
                            }
                        }
                    }
                    Type::F64
                };
                self.emit(Op::Math(i, op.clone()), t)
            }
            Expr::Call(k, args)
                if matches!(k.as_str(), "norm" | "shannon" | "purity" | "entropy") =>
            {
                let [x] = args.as_slice() else {
                    return Err(Error::Type);
                };
                self.lower(
                    s,
                    &Expr::Math(
                        Box::new(x.clone()),
                        match k.as_str() {
                            "norm" => quantum::Operation::Norm,
                            "purity" => quantum::Operation::Purity,
                            "entropy" => quantum::Operation::Entropy,
                            _ => quantum::Operation::Shannon,
                        },
                    ),
                    env,
                    scope,
                    stack,
                )
            }
            Expr::Name(k) => {
                if let Some(i) = env.get(k) {
                    return Ok(*i);
                }
                let name = match scope {
                    Namespace::New => k.strip_prefix("new.").ok_or(Error::Type)?,
                    Namespace::Row => k,
                    _ => return Err(Error::Unknown(k.clone())),
                };
                let t = s
                    .fields
                    .get(name)
                    .ok_or_else(|| Error::Unknown(k.clone()))?
                    .ty;
                self.emit(Op::Field(name.into()), t)
            }
            Expr::Ge(a, b) | Expr::Compare(_, a, b) => {
                let a = self.lower(s, a, env, scope, stack)?;
                let b = self.lower(s, b, env, scope, stack)?;
                let pair = (self.0[a].1, self.0[b].1);
                if !matches!(
                    pair,
                    (
                        Type::Prob | Type::F64 | Type::I64,
                        Type::Prob | Type::F64 | Type::I64
                    )
                ) {
                    return Err(Error::Type);
                }
                if let Expr::Compare(op, _, _) = e {
                    self.emit(Op::Compare(op.clone(), a, b), Type::Bool)
                } else {
                    self.emit(Op::Ge(a, b), Type::Bool)
                }
            }
            Expr::Call(k, args) if k == "probability" => {
                let [x, Expr::Bits(bits)] = args.as_slice() else {
                    return Err(Error::Type);
                };
                let i = self.lower(s, x, env, scope, stack)?;
                let (Type::State(n) | Type::Observation(n)) = self.0[i].1 else {
                    return Err(Error::Type);
                };
                if bits.len() != n as usize || !bits.bytes().all(|b| matches!(b, b'0' | b'1')) {
                    return Err(Error::BitOrder);
                }
                self.emit(
                    Op::Probability(
                        i,
                        u64::from_str_radix(bits, 2).map_err(|_| Error::BitOrder)?,
                    ),
                    Type::Prob,
                )
            }
            Expr::Call(k, args) => {
                let (params, body) = s
                    .conditions
                    .get(k)
                    .ok_or_else(|| Error::Unknown(k.clone()))?;
                if args.len() != params.len() {
                    return Err(Error::Type);
                }
                let mut inner = Map::new();
                for ((p, t), arg) in params.iter().zip(args) {
                    let i = self.lower(s, arg, env, scope, stack)?;
                    if self.0[i].1 != *t {
                        return Err(Error::Type);
                    }
                    inner.insert(p.clone(), i);
                }
                if stack.contains(k) || stack.len() >= 32 {
                    return Err(Error::Cycle);
                }
                stack.push(k.clone());
                let i = self.lower(s, body, &inner, Namespace::Pure, stack)?;
                stack.pop();
                if self.0[i].1 != s.returns[k] {
                    return Err(Error::Type);
                }
                Ok(i)
            }
            _ => Err(Error::Type),
        }
    }
    fn build(
        s: &Schema,
        e: &Expr,
        args: &Params,
        scope: Namespace,
        expected: Type,
    ) -> Result<Self> {
        let mut code = Self::default();
        let mut env = Map::new();
        for (k, t) in args {
            let i = code.emit(Op::Param(k.clone()), *t)?;
            env.insert(k.clone(), i);
        }
        let out = code.lower(s, e, &env, scope, &mut vec![])?;
        if code.0[out].1 != expected {
            return Err(Error::Type);
        }
        code.0.truncate(out + 1);
        Ok(code)
    }
}
#[derive(Clone, Copy)]
enum Namespace {
    Pure,
    New,
    Row,
}
#[derive(Debug, Default)]
pub struct Access {
    pub reads: Set<String>,
    pub writes: Set<String>,
    pub indexes: Set<String>,
}
#[derive(Debug, Default)]
pub struct Plan {
    pub order: Vec<String>,
    pub graph: Graph,
    pub fields: Map<String, Program>,
    pub extra: Map<String, predicate::Extra>,
    pub stages: Map<String, Vec<Vec<String>>>,
    pub filters: Map<String, Program>,
    pub guards: Map<String, Vec<Program>>,
    pub access: Map<String, Access>,
    pub ranges: Map<String, (String, String)>,
}
pub fn compile(s: &Schema) -> Result<Plan> {
    let mut plan = Plan::default();
    for (k, (args, e)) in &s.conditions {
        if matches!(
            k.as_str(),
            "probability"
                | "marginal_probability"
                | "shannon"
                | "norm"
                | "sample"
                | "purity"
                | "entropy"
                | "expectation"
                | "variance"
        ) {
            return Err(Error::Duplicate(k.clone()));
        }
        Program::build(s, e, args, Namespace::Pure, s.returns[k])?;
    }
    for (k, f) in &s.fields {
        if let Some(e) = &f.expr {
            let code = Program::build(s, e, &vec![], Namespace::New, f.ty)?;
            if !f.virtual_
                && (code.reads().iter().any(|x| s.fields[x].virtual_)
                    || code
                        .0
                        .iter()
                        .any(|(op, _)| matches!(op, Op::Bit(_) | Op::Pick(_))))
            {
                return Err(Error::Type);
            }
            plan.fields.insert(k.clone(), code);
        } else if f.virtual_ {
            return Err(Error::Missing);
        }
    }
    let mut pending: Set<_> = plan.fields.keys().cloned().collect();
    while !pending.is_empty() {
        let next = pending
            .iter()
            .find(|k| plan.fields[*k].reads().is_disjoint(&pending))
            .cloned()
            .ok_or(Error::Cycle)?;
        pending.remove(&next);
        plan.order.push(next);
    }
    for (name, q) in &s.queries {
        let args: Map<_, _> = q.args.iter().cloned().collect();
        if matches!(q.action, Action::Select(..))
            && args
                .values()
                .any(|t| matches!(t, Type::State(_) | Type::Observation(_)))
        {
            return Err(Error::Type);
        }
        let mut a = Access::default();
        match &q.action {
            Action::Delete(id) => {
                if args.get(id) != Some(&Type::Rid) {
                    return Err(Error::Type);
                }
                a.writes.insert("#deleted".into());
            }
            Action::Select(e, cols) => {
                let code = Program::build(s, e, &q.args, Namespace::Row, Type::Bool)?;
                a.reads = code.reads();
                if let Some(sample) = s.samples.get(name) {
                    if args.get(&sample.id) != Some(&Type::Rid)
                        || sample
                            .seed
                            .as_ref()
                            .is_some_and(|k| args.get(k) != Some(&Type::I64))
                        || !s.fields.get(&sample.field).is_some_and(|f| {
                            !f.virtual_ && matches!(f.ty, Type::State(_) | Type::Observation(_))
                        })
                    {
                        return Err(Error::Type);
                    }
                    a.reads.insert(sample.field.clone());
                }
                for k in cols {
                    if k != "@rid" {
                        if !s.fields.contains_key(k) {
                            return Err(Error::Unknown(k.clone()));
                        }
                        a.reads.insert(k.clone());
                    }
                }
                for k in plan.order.iter().rev() {
                    if s.fields[k].virtual_ && a.reads.contains(k) {
                        a.reads.extend(plan.fields[k].reads())
                    }
                }
                let first = match e {
                    Expr::Logic(false, terms) => &terms[0],
                    _ => e,
                };
                if let Expr::Ge(l, r) = first {
                    if let (Expr::Name(k), Expr::Name(p)) = (&**l, &**r) {
                        if s.index[name] != "none"
                            && !args.contains_key(k)
                            && args.contains_key(p)
                            && !s.fields[k].virtual_
                            && s.fields[k].ty == Type::Prob
                            && args[p] == Type::Prob
                        {
                            plan.ranges.insert(name.clone(), (k.clone(), p.clone()));
                        }
                    }
                }
                let mut stages = vec![code.reads()];
                if let Some(x) = plan.extra.get(name) {
                    stages.extend(x.programs.iter().map(Program::reads));
                }
                stages.push(cols.iter().cloned().collect());
                let stages = stages
                    .into_iter()
                    .map(|mut needed| {
                        for key in plan.order.iter().rev() {
                            if needed.contains(key) {
                                needed.extend(plan.fields[key].reads())
                            }
                        }
                        plan.order
                            .iter()
                            .filter(|k| needed.contains(*k))
                            .cloned()
                            .collect()
                    })
                    .collect();
                plan.stages.insert(name.clone(), stages);
                plan.filters.insert(name.clone(), code);
            }
            Action::Update(_, m, _) | Action::Insert(m) => {
                let mut sets = vec![m];
                if let Action::Update(id, _, choice) = &q.action {
                    if let Some(choice) = choice {
                        let mut guards = vec![];
                        for (e, b) in &choice.arms {
                            let code = Program::build(s, e, &q.args, Namespace::Row, Type::Bool)?;
                            a.reads.extend(code.reads());
                            guards.push(code);
                            sets.push(b);
                        }
                        sets.extend(choice.otherwise.iter());
                        plan.guards.insert(name.clone(), guards);
                    }
                    if args.get(id) != Some(&Type::Rid) {
                        return Err(Error::Type);
                    }
                }
                for (key, param) in sets.into_iter().flatten() {
                    let f = s
                        .fields
                        .get(key)
                        .ok_or_else(|| Error::Unknown(key.clone()))?;
                    if f.expr.is_some() {
                        return Err(Error::ForbiddenWrite);
                    }
                    if args.get(param) != Some(&f.ty) {
                        return Err(Error::Type);
                    }
                    a.writes.insert(key.clone());
                }
                if matches!(q.action, Action::Insert(_))
                    && s.fields.iter().any(|(k, f)| {
                        f.expr.is_none() && !m.contains_key(k) && !s.defaults.contains_key(k)
                    })
                {
                    return Err(Error::Missing);
                }
                if matches!(q.action, Action::Insert(_)) {
                    a.writes.extend(s.defaults.keys().cloned());
                }
                for k in &plan.order {
                    let deps = plan.fields[k].reads();
                    if !s.fields[k].virtual_ && !deps.is_disjoint(&a.writes) {
                        a.reads.extend(deps.difference(&a.writes).cloned());
                        a.writes.insert(k.clone());
                    }
                }
            }
        }
        plan.access.insert(name.clone(), a);
    }
    for a in plan.access.values_mut() {
        for (k, _) in plan.ranges.values() {
            if a.writes.contains(k) {
                a.indexes.insert(k.clone());
            }
        }
    }
    plan.graph = Graph::compile(&plan, s)?;
    Ok(plan)
}
#[test]
fn dependencies() {
    let src = include_str!("../examples/experiment.yql");
    let s = parse(src).unwrap();
    let p = compile(&s).unwrap();
    let a = &p.access["change_threshold"];
    assert!(a.reads.is_empty() && a.indexes.is_empty());
    assert_eq!(a.writes.len(), 1);
    for (x, y, err) in [
        (
            "dominant(new.p00, new.threshold)",
            "new.selected",
            Error::Cycle,
        ),
        ("update(threshold:", "update(p00:", Error::ForbiddenWrite),
        ("p >= min", "dominant(p,min)", Error::Cycle),
    ] {
        assert_eq!(
            compile(&parse(&src.replace(x, y)).unwrap()).unwrap_err(),
            err
        )
    }
}

/// Canonical typed node numbers are local to a catalog version. A row evaluation
/// shares these numbers across projections, filters, inlined functions and guards.
#[derive(Debug, Default)]
pub struct Graph {
    pub nodes: Vec<(Op, Type)>,
    pub fields: Map<String, usize>,
    pub filters: Map<String, usize>,
    pub guards: Map<String, Vec<usize>>,
    pub eliminated: usize,
    pub partial: Map<usize, String>,
}
impl Graph {
    pub fn index_root(&self, root: usize) -> Option<usize> {
        if self.partial.contains_key(&root) {
            return Some(root);
        }
        if let Op::Logic(false, terms, _) = &self.nodes[root].0 {
            if self.partial.contains_key(&terms[0]) {
                return Some(terms[0]);
            }
        }
        None
    }
    fn compile(plan: &Plan, s: &Schema) -> Result<Self> {
        let mut g = Self::default();
        let mut intern = Map::new();
        let mut add = |p: &Program| -> Result<usize> {
            let mut ids = vec![];
            for (op, t) in &p.0 {
                let mut op = op.clone();
                match &mut op {
                    Op::Ge(i, j) | Op::Compare(_, i, j) => {
                        *i = ids[*i];
                        *j = ids[*j];
                    }
                    Op::Probability(i, _) | Op::Math(i, _) => *i = ids[*i],
                    Op::Pick(a) => {
                        for (_, i) in a {
                            *i = ids[*i];
                        }
                    }
                    Op::Logic(_, a, _) => {
                        for i in a {
                            *i = ids[*i];
                        }
                    }
                    _ => {}
                }
                // No algebraic reordering. Debug literals preserve the sign of zero.
                let key = format!("{t:?}/{op:?}");
                let id = *intern.entry(key).or_insert_with(|| {
                    g.nodes.push((op, *t));
                    g.nodes.len() - 1
                });
                ids.push(id);
            }
            g.eliminated += ids.len();
            ids.last().copied().ok_or(Error::Missing)
        };
        for (name, p) in &plan.fields {
            g.fields.insert(name.clone(), add(p)?);
        }
        for (name, p) in &plan.filters {
            g.filters.insert(name.clone(), add(p)?);
        }
        for (name, ps) in &plan.guards {
            g.guards.insert(
                name.clone(),
                ps.iter().map(&mut add).collect::<Result<_>>()?,
            );
        }
        for (name, e) in &s.partial {
            let p = Program::build(s, e, &vec![], Namespace::Row, Type::Bool)?;
            g.partial.entry(add(&p)?).or_insert_with(|| name.clone());
        }
        g.eliminated -= g.nodes.len();
        Ok(g)
    }
}

impl Graph {
    /// Only reorder a prefix of total scalar predicates. In particular a
    /// mixed integer/float comparison, a hidden field, any I/O, and lazy
    /// evaluation all constitute barriers. Original graph IDs stay intact.
    pub(crate) fn cheap_first(&self, s: &Schema) -> Map<usize, Vec<usize>> {
        let plain = |id: usize| match &self.nodes[id].0 {
            Op::Constant(_) | Op::Param(_) => true,
            Op::Field(k) => s.fields.get(k).is_some_and(|f| {
                f.expr.is_none() && !f.conditional && f.hidden.is_none() && !f.virtual_
            }),
            _ => false,
        };
        let mut orders = Map::new();
        for (root, (op, _)) in self.nodes.iter().enumerate() {
            let Op::Logic(_, terms, _) = op else { continue };
            let mut cmp = vec![];
            let mut direct = vec![];
            for (j, &id) in terms.iter().enumerate() {
                match self.nodes[id].0 {
                    Op::Compare(_, a, b) | Op::Ge(a, b)
                        if plain(a)
                            && plain(b)
                            && (self.nodes[a].1 == Type::I64) == (self.nodes[b].1 == Type::I64) =>
                    {
                        cmp.push(j)
                    }
                    _ if plain(id) => direct.push(j),
                    _ => break,
                }
            }
            if matches!((cmp.first(),direct.last()),(Some(c),Some(d)) if c<d) {
                direct.extend(cmp);
                direct.extend(direct.len()..terms.len());
                orders.insert(root, direct);
            }
        }
        orders
    }
}
