use super::*;

/// Lifetime of an expression memo is one visible row and one parameter set.
/// Projected fields and rule arms are pulled only after their guards pass.
pub(super) struct Evaluation<'a> {
    pub version: &'a Version,
    pub row: Row,
    pub args: &'a Row,
    pub store: &'a mut Store,
    pub mode: Mode,
    pub adaptive: &'a mut Adaptive,
    pub admission: usize,
    pub identity: (usize, Rid),
    pub memo: Map<usize, Value>,
}

impl Evaluation<'_> {
    pub fn field(&mut self, k: &str, depth: usize) -> Result<Value> {
        if let Some(x) = self.row.get(k) {
            return Ok(*x);
        }
        let plan = &self.version.plan;
        let root = *plan.graph.fields.get(k).ok_or(Error::Missing)?;
        let mut admission = None;
        if self.version.schema.fields[k].adaptive {
            if self.store.capacity == 0 {
                self.adaptive.note("disabled");
            } else {
                // Do not compute a dependency to build a key. It can be lazy.
                let deps: Option<Vec<_>> = plan.fields[k]
                    .reads()
                    .iter()
                    .map(|key| self.row.get(key).copied())
                    .collect();
                if let Some(deps) = deps {
                    let key = serde_json::to_vec(&(self.identity, k, self.row.get("#context")))
                        .map_err(|_| Error::Type)?;
                    let signature = serde_json::to_vec(&deps).map_err(|_| Error::Type)?;
                    let (value, candidate) = self.adaptive.lookup(key, signature);
                    if let Some(x) = value {
                        self.store.adaptive_hits += 1;
                        self.row.insert(k.to_owned(), x);
                        return Ok(x);
                    }
                    admission = candidate;
                } else {
                    self.adaptive.note("lazy_dependency");
                }
            }
        }
        let x = self.eval(root, depth + 1)?;
        if let Some(c) = admission {
            self.adaptive
                .finish(c, x, self.store.capacity, self.admission);
        }
        self.row.insert(k.to_owned(), x);
        Ok(x)
    }
    pub fn eval(&mut self, i: usize, depth: usize) -> Result<Value> {
        if depth > 128 {
            return Err(Error::Budget);
        }
        let (op, t) = &self.version.plan.graph.nodes[i];
        let next = depth + 1;
        if let Some(x) = self.memo.get(&i) {
            self.store.reused += 1;
            return Ok(*x);
        }
        if let Op::Field(k) = op {
            return self.field(k, next);
        }
        if let Op::Param(k) = op {
            return self.args.get(k).copied().ok_or(Error::Missing);
        }
        if let Op::Constant(x) = op {
            return Ok(*x);
        }

        let v = match op {
            Op::Logic(any, terms, proof) => {
                let mut result = !*any;
                let order = if self.mode == Mode::Vm && depth <= 126 {
                    self.version.orders.get(&i)
                } else {
                    None
                };
                for position in 0..terms.len() {
                    let j = order.map_or(position, |o| o[position]);
                    let id = terms[j];
                    if result == *any {
                        self.store.skipped += (terms.len() - position) as u64;
                        break;
                    }
                    if self.mode == Mode::Vm {
                        if let Some(p) = proof
                            .get(j)
                            .and_then(Option::as_ref)
                            .filter(|p| p.applies(&self.row, self.store))
                        {
                            self.store.skipped += 1;
                            result = p.proof.result;
                            continue;
                        }
                    }
                    if position > 0 {
                        self.store.evaluated += 1;
                    }
                    result = self.eval(id, next)? == Value::Bool(true);
                }
                Value::Bool(result)
            }
            Op::Bit(m) => Value::Bool(m.matches(vm::context(&self.row)?)?),
            Op::Pick(arms) => self.eval(vm::pick(&self.row, arms)?, next)?,
            Op::Compare(op, a, b) => vm::compare(op, self.eval(*a, next)?, self.eval(*b, next)?)?,
            Op::Ge(a, b) => vm::compare(">=", self.eval(*a, next)?, self.eval(*b, next)?)?,
            Op::Math(j, op) => {
                let x = self.eval(*j, next)?;
                self.store.math(x, op)?
            }
            Op::Probability(j, k) => {
                let x = self.eval(*j, next)?;
                vm::prob(self.store, x, *k)?
            }
            _ => unreachable!(),
        }
        .check(*t)?;
        if self.mode == Mode::Vm {
            self.memo.insert(i, v);
        }
        Ok(v)
    }
}
