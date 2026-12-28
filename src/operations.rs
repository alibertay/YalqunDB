use crate::quantum::{self, Basis};
impl Database {
    fn patch_meta(&mut self, id: Rid, row: Row) -> Result<()> {
        if !self.rows.contains_key(&id) {
            return Err(Error::NotFound);
        }
        self.store.commit(&Delta::Patch(id, row.clone()))?;
        self.rows.get_mut(&id).unwrap().extend(row);
        Ok(())
    }
    pub fn retain(&mut self, id: Rid, parents: usize) -> Result<()> {
        let row = self
            .rows
            .get(&id)
            .filter(|row| !row.contains_key("#deleted"))
            .ok_or(Error::NotFound)?;
        let mut patch = Row::from([("#keep".into(), Value::Rid(parents as u64))]);
        let mut kept = Map::new();
        for (k, v) in row.iter().rev() {
            if let (Some((field, _)), Value::Block { offset, .. }) =
                (k.strip_prefix("#v:").and_then(|s| s.split_once(':')), v)
            {
                let count = kept.entry(field).or_insert(0usize);
                if *count >= parents {
                    patch.insert(k.clone(), Value::Null);
                    patch.insert(format!("#p:{field}:{offset}"), Value::Null);
                }
                *count += 1;
            }
        }
        self.patch_meta(id, patch)
    }
    fn handle(&self, id: Rid, field: &str) -> Result<Value> {
        let row = self.rows.get(&id).ok_or(Error::NotFound)?;
        if field.starts_with('#') || row.contains_key("#deleted") {
            return Err(Error::NotFound);
        }
        match row.get(field) {
            Some(&v @ (Value::Block { .. } | Value::Observed { .. })) => Ok(v),
            _ => Err(Error::Type),
        }
    }
    /// Seek in a single field's ordered version keys, then merge the active version.
    pub fn history_page(
        &self,
        id: Rid,
        field: &str,
        after: Option<u64>,
        limit: usize,
    ) -> Result<Vec<(u64, Option<u64>)>> {
        if !(1..=1024).contains(&limit) {
            return Err(Error::Budget);
        }
        let Value::Block { offset: active, .. } = self.handle(id, field)? else {
            return Err(Error::Unsupported);
        };
        let row = &self.rows[&id];
        let prefix = format!("#v:{field}:");
        let mut keys: Vec<u64> = row
            .range(format!("{prefix}{:020}", after.unwrap_or_default())..)
            .take_while(|(k, _)| k.starts_with(&prefix))
            .filter_map(|(_, v)| match *v {
                Value::Block { offset, .. } if after.is_none_or(|a| offset > a) => Some(offset),
                _ => None,
            })
            .take(limit)
            .collect();
        if after.is_none_or(|a| active > a) {
            keys.push(active)
        }
        keys.sort_unstable();
        keys.dedup();
        Ok(keys
            .into_iter()
            .take(limit)
            .map(|offset| {
                let parent = match row.get(&format!("#p:{field}:{offset}")) {
                    Some(Value::Rid(p)) => Some(*p),
                    _ => None,
                };
                (offset, parent)
            })
            .collect())
    }
    pub fn history(&self, id: Rid, field: &str) -> Result<Vec<(u64, Option<u64>)>> {
        if !matches!(self.handle(id, field)?, Value::Block { .. }) {
            return Err(Error::Unsupported);
        }
        let row = &self.rows[&id];
        let mut versions = vec![];
        for (k, v) in row {
            if k == field || k.starts_with(&format!("#v:{field}:")) {
                if let Value::Block { offset, .. } = v {
                    let parent = match row.get(&format!("#p:{field}:{offset}")) {
                        Some(Value::Rid(p)) => Some(*p),
                        _ => None,
                    };
                    versions.push((*offset, parent))
                }
            }
        }
        versions.sort_unstable();
        Ok(versions)
    }
    /// Size of a budget-checked dense little-endian complex128 transfer.
    pub fn state_byte_len(&self, id: Rid, field: &str) -> Result<usize> {
        let Value::Block { bits, .. } = self.handle(id, field)? else {
            return Err(Error::Unsupported);
        };
        self.store.transfer_len(bits)
    }

    /// Verify block checksums while filling a caller-provided buffer. Discard on error.
    pub fn copy_state_into(&mut self, id: Rid, field: &str, dest: &mut [u8]) -> Result<()> {
        let Value::Block { bits, offset } = self.handle(id, field)? else {
            return Err(Error::Unsupported);
        };
        self.store.copy_blocks(offset, bits, dest)
    }

    pub fn state(&mut self, id: Rid, field: &str, version: Option<u64>) -> Result<Vec<Complex128>> {
        let mut h = self.handle(id, field)?;
        if matches!(h, Value::Observed { .. }) {
            return Err(Error::Unsupported);
        }
        if let Some(n) = version {
            if !matches!(h,Value::Block{offset,..} if offset==n) {
                h = *self.rows[&id]
                    .get(&format!("#v:{field}:{n:020}"))
                    .filter(|x| **x != Value::Null)
                    .ok_or(Error::NotFound)?;
            }
        }
        self.store.vector(h)
    }
    pub fn sample(
        &mut self,
        id: Rid,
        field: &str,
        axes: &[u8],
        basis: Basis,
        shots: usize,
        seed: u64,
    ) -> Result<Vec<usize>> {
        if shots > self.store.budget / 8 {
            return Err(Error::Budget);
        }
        if let Value::Observed { token, bits } = self.handle(id, field)? {
            if basis != Basis::Z {
                return Err(Error::Unsupported);
            }
            quantum::check_axes(1usize << bits, axes)?;
            let points = self
                .store
                .payloads
                .get(&token)
                .ok_or(Error::Corrupt)?
                .masses(self.store.budget / 64)?;
            let mass: f64 = points.iter().map(|p| p.1).sum();
            if mass <= 0. || !mass.is_finite() {
                return Err(Error::Norm);
            }
            let p = points.iter().map(|p| p.1 / mass).collect::<Vec<_>>();
            return Ok(quantum::sample(&p, shots, seed)?
                .into_iter()
                .map(|i| quantum::extract(points[i].0 as usize, axes))
                .collect());
        }
        let v = self.state(id, field, None)?;
        quantum::sample(&quantum::distribution(&v, axes, basis)?, shots, seed)
    }
    pub fn measure(
        &mut self,
        query: &str,
        id: Rid,
        field: &str,
        axes: &[u8],
        basis: Basis,
        seed: u64,
    ) -> Result<usize> {
        let q = self
            .versions
            .last()
            .and_then(|v| v.schema.queries.get(query))
            .ok_or(Error::NotFound)?;
        let Action::Update(param, bindings, None) = &q.action else {
            return Err(Error::ForbiddenWrite);
        };
        if bindings.len() != 1 || axes.is_empty() {
            return Err(Error::Type);
        }
        let id_arg = param.clone();
        let arg = bindings.get(field).ok_or(Error::Type)?.clone();
        let v = self.state(id, field, None)?;
        let (result, w) = quantum::measure(&v, axes, basis, seed)?;
        let run = |db: &mut Self| {
            db.execute_in(
                Scope::Global,
                query,
                &[
                    (&id_arg, Input::Scalar(Value::Rid(id))),
                    (&arg, Input::State(&w)),
                ],
            )?;
            db.patch_meta(
                id,
                Row::from([(format!("#outcome:{field}"), Value::Rid(result as u64))]),
            )?;
            Ok(result)
        };
        if self.backup.is_some() {
            run(self)
        } else {
            self.transaction(run)
        }
    }
    pub fn outcome(&self, id: Rid, field: &str) -> Option<u64> {
        if self.rows.get(&id)?.contains_key("#deleted") {
            return None;
        }
        if let Value::Rid(n) = self.rows.get(&id)?.get(&format!("#outcome:{field}"))? {
            Some(*n)
        } else {
            None
        }
    }
    pub fn existence_probability(&mut self, id: Rid, state: &str) -> Result<f64> {
        let (width, points) = self.mass_points(id, state, 64)?;
        let s = &self.versions.last().ok_or(Error::NotFound)?.schema;
        let mut sum = 0.;
        for (index, p) in points {
            let c = Context {
                index,
                width,
                sampled: false,
            };
            if context::visible(&self.rows[&id], Some(c), s)? {
                sum += p
            }
        }
        Ok(sum.min(1.))
    }
    fn mass_points(&mut self, id: Rid, field: &str, per: usize) -> Result<(u8, Vec<(u64, f64)>)> {
        let limit = self.store.budget / per;
        match self.handle(id, field)? {
            Value::Observed { bits, token } => Ok((
                bits,
                self.store
                    .payloads
                    .get(&token)
                    .ok_or(Error::Corrupt)?
                    .masses(limit)?,
            )),
            h @ Value::Block { bits, .. } => {
                if 1usize << bits > limit {
                    return Err(Error::Budget);
                }
                let v = self.store.vector(h)?;
                Ok((
                    bits,
                    v.iter()
                        .enumerate()
                        .filter_map(|(i, z)| {
                            let p = z.norm_sqr();
                            (p > 0.).then_some((i as u64, p))
                        })
                        .collect(),
                ))
            }
            _ => Err(Error::Type),
        }
    }
    pub fn conditional(
        &mut self,
        query: &str,
        id: Rid,
        state: &str,
    ) -> Result<Vec<(Context, Row, f64)>> {
        let q = self
            .versions
            .last()
            .and_then(|v| v.schema.queries.get(query))
            .ok_or(Error::NotFound)?;
        if !matches!(&q.action, Action::Select(..)) {
            return Err(Error::Type);
        }
        let (width, points) = self.mass_points(id, state, 1024)?;
        let mut out = vec![];
        for (index, p) in points {
            let c = Context {
                index,
                width,
                sampled: false,
            };
            if let Output::Rows(rows) =
                self.run_selected(self.version(), Scope::At(c), query, &[], Some(id))?
            {
                if let Some(row) = rows.into_iter().next() {
                    out.push((c, row, p))
                }
            }
        }
        Ok(out)
    }
    pub fn sample_rows(
        &mut self,
        query: &str,
        id: Rid,
        state: &str,
        shots: usize,
        seed: u64,
    ) -> Result<Vec<(Context, Row)>> {
        let rows = self.conditional(query, id, state)?;
        let total: f64 = rows.iter().map(|r| r.2).sum();
        if total <= 0. {
            return Err(Error::Probability);
        }
        let p = rows.iter().map(|r| r.2 / total).collect::<Vec<_>>();
        if shots > self.store.budget / 1024 {
            return Err(Error::Budget);
        }
        Ok(quantum::sample(&p, shots, seed)?
            .into_iter()
            .map(|i| {
                let (mut c, r, _) = rows[i].clone();
                c.sampled = true;
                (c, r)
            })
            .collect())
    }
    pub fn all_values(
        &mut self,
        query: &str,
        id: Rid,
        state: &str,
        field: &str,
    ) -> Result<Map<i64, f64>> {
        let mut dist = Map::new();
        for (_, r, p) in self.conditional(query, id, state)? {
            let Some(Value::Int(n)) = r.get(field) else {
                return Err(Error::Type);
            };
            *dist.entry(*n).or_default() += p;
        }
        Ok(dist)
    }
    /// Aggregate equal visible scalar values. Keep the original unnormalized mass.
    pub fn distribution(
        &mut self,
        query: &str,
        id: Rid,
        state: &str,
        field: &str,
    ) -> Result<Vec<(Value, f64)>> {
        let mut values = Map::new();
        for (_, row, p) in self.conditional(query, id, state)? {
            let value = *row.get(field).ok_or(Error::Type)?;
            // One projected column has a fixed type. Signed zero is one outcome.
            let key = match value {
                Value::Int(i) => i as u64 ^ (1 << 63),
                Value::Bool(b) => u64::from(b),
                Value::Rid(i) => i,
                Value::Prob(x) | Value::Float(x) => {
                    let bits = if x == 0. { 0 } else { x.to_bits() };
                    if bits >> 63 == 1 {
                        !bits
                    } else {
                        bits ^ (1 << 63)
                    }
                }
                _ => return Err(Error::Type),
            };
            values.entry(key).or_insert((value, 0.)).1 += p;
        }
        Ok(values.into_values().collect())
    }
    pub fn expected_value(
        &mut self,
        query: &str,
        id: Rid,
        state: &str,
        field: &str,
    ) -> Result<f64> {
        let d = self.distribution(query, id, state, field)?;
        let mass: f64 = d.iter().map(|(_, p)| p).sum();
        if mass <= 0. {
            return Err(Error::Probability);
        }
        let mut mean = 0.;
        for (x, p) in d {
            let x = match x {
                Value::Int(i) => i as f64,
                Value::Bool(b) => f64::from(b),
                Value::Float(x) | Value::Prob(x) => x,
                _ => return Err(Error::Type),
            };
            mean += x * (p / mass);
        }
        if !mean.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(mean)
    }
}

impl Database {
    pub fn explain(&self, name: &str) -> Result<String> {
        let v = self.versions.last().ok_or(Error::NotFound)?;
        let a = v.plan.access.get(name).ok_or(Error::NotFound)?;
        let bits = v
            .plan
            .graph
            .filters
            .get(name)
            .map(|i| predicate::Bits::plan(&v.plan.graph, *i, self.strategy, self.bdd_budget));
        let partial = v
            .plan
            .graph
            .filters
            .get(name)
            .and_then(|i| v.plan.graph.index_root(*i))
            .and_then(|id| v.plan.graph.partial.get(&id));
        let sample = v.schema.samples.get(name);
        let cheap_first = v.plan.graph.filters.get(name).and_then(|i| v.orders.get(i));
        Ok(format!("cheap_first={cheap_first:?} sample={sample:?} partial={partial:?} version={} query={} reads={:?} writes={:?} dependencies={:?} order={:?} borrow={} index={} range={:?} predicate={:?} strategy={:?} catalog_eliminated={}",self.version(),name,a.reads,a.writes,v.plan.fields,v.plan.order,if a.writes.is_empty(){"shared"}else{"exclusive"},v.schema.index[name],v.plan.ranges.get(name),v.plan.filters.get(name),bits,v.plan.graph.eliminated))
    }
}

impl Database {
    pub fn block_size(&mut self, n: usize) -> Result<()> {
        if !self.rows.is_empty() || self.backup.is_some() || !n.is_power_of_two() || n > 65536 {
            return Err(Error::Dimension);
        }
        self.store.commit(&Delta::Layout(n))?;
        self.store.size = n;
        Ok(())
    }
    pub fn top_k(&mut self, id: Rid, field: &str, request: Ranking) -> Result<Ranked> {
        let Value::Block { offset, bits } = self.handle(id, field)? else {
            return Err(Error::Unsupported);
        };
        self.store.rank(offset, bits, request)
    }
    pub fn records_page(&self, after: Option<Rid>, limit: usize) -> Result<Vec<Rid>> {
        use std::ops::Bound::{Excluded, Unbounded};
        if !(1..=1024).contains(&limit) {
            return Err(Error::Budget);
        }
        Ok(self
            .rows
            .range((after.map_or(Unbounded, Excluded), Unbounded))
            .filter(|(_, row)| !row.contains_key("#deleted"))
            .take(limit)
            .map(|(rid, _)| *rid)
            .collect())
    }
    pub fn catalog_page(
        &self,
        kind: &str,
        v: usize,
        after: &str,
        limit: usize,
    ) -> Result<Vec<(String, String)>> {
        if !(1..=1024).contains(&limit) {
            return Err(Error::Budget);
        }
        let schema = &self.get(v)?.schema;
        match kind {
            "queries" => Ok(schema
                .queries
                .keys()
                .filter(|s| s.as_str() > after)
                .take(limit)
                .map(|s| (s.clone(), schema.table.clone()))
                .collect()),
            "fields" => Ok(schema
                .fields
                .iter()
                .filter(|(s, _)| s.as_str() > after)
                .take(limit)
                .map(|(s, f)| (s.clone(), format!("{:?}", f.ty)))
                .collect()),
            _ => Err(Error::Unsupported),
        }
    }
    pub fn amplitude(&mut self, id: Rid, field: &str, index: u64) -> Result<Complex128> {
        let h = self.handle(id, field)?;
        if let Value::Observed { token, .. } = h {
            use representation::Representation;
            return self
                .store
                .payloads
                .get(&token)
                .ok_or(Error::Corrupt)?
                .amplitude(index);
        }
        let Value::Block { offset, bits } = h else {
            return Err(Error::Type);
        };
        self.store.amplitude(offset, bits, index)
    }
    /// Borrow a contiguous row-major operator without materializing a second matrix.
    pub fn hermitian_row_major(
        &mut self,
        id: Rid,
        field: &str,
        dimension: usize,
        coefficients: &[Complex128],
        variance: bool,
    ) -> Result<f64> {
        if dimension.checked_mul(dimension) != Some(coefficients.len()) {
            return Err(Error::Dimension);
        }
        let state = self.handle(id, field)?;
        self.store.dense_moment(state, dimension, variance, |i, j| {
            coefficients[i * dimension + j]
        })
    }
    /// Evaluate a Hermitian operator supplied as a strictly row-ordered
    /// stream of lower-triangle entries. Missing coefficients are zero.
    /// The upper triangle is the conjugate transpose of the lower one.
    /// The stream may be backed by an external reader. No result is cached.
    pub fn expectation_hermitian_stream(
        &mut self,
        id: Rid,
        field: &str,
        dimension: u64,
        entries: impl IntoIterator<Item = Result<(u64, u64, Complex128)>>,
    ) -> Result<f64> {
        let Value::Block { offset, bits } = self.handle(id, field)? else {
            return Err(Error::Unsupported);
        };
        if dimension != 1u64 << bits {
            return Err(Error::Dimension);
        }
        self.store
            .hermitian_stream(offset, bits, entries.into_iter())
    }
    pub fn inspect(&mut self, id: Rid, field: &str, op: &quantum::Operation) -> Result<Value> {
        let state = self.handle(id, field)?;
        self.store.math(state, op)
    }
    pub fn branch(&mut self, id: Rid, field: &str, version: u64) -> Result<Rid> {
        let current = self.handle(id, field)?;
        if matches!(current, Value::Observed { .. }) {
            return Err(Error::Unsupported);
        }
        let mut row = self.rows[&id].clone();
        if context::has_views(&row) {
            return Err(Error::Unsupported);
        }
        let selected = if matches!(current,Value::Block{offset,..}if offset==version) {
            current
        } else {
            *row.get(&format!("#v:{field}:{version:020}"))
                .filter(|v| **v != Value::Null)
                .ok_or(Error::NotFound)?
        };
        row.retain(|k, _| !k.starts_with('#') || k == "#keep");
        apply_defaults(
            &mut row,
            &self.versions.last().ok_or(Error::NotFound)?.schema,
            &mut Row::new(),
        );
        row.insert(field.into(), selected);
        row.insert("#parent".into(), Value::Rid(id));
        let v = self.versions.last().ok_or(Error::NotFound)?;
        for k in &v.plan.order {
            if !v.schema.fields[k].virtual_ {
                let value = v.plan.fields[k].run(self.mode, &row, &Row::new(), &mut self.store)?;
                row.insert(k.clone(), value);
            }
        }
        let child = self
            .rows
            .last_key_value()
            .unwrap()
            .0
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        self.store.commit(&Delta::Patch(child, row.clone()))?;
        for (k, idx) in &mut self.indexes {
            if let Some(&x) = row.get(k) {
                update_index(idx, child, None, x)
            }
        }
        self.rows.insert(child, row);
        self.bitmaps.clear();
        Ok(child)
    }
}

impl Database {
    pub fn migration_ticket(&self, batch: usize) -> Result<usize> {
        if batch == 0 {
            return Err(Error::Dimension);
        }
        if self.migration != Migration::Background || self.backup.is_some() || self.version() == 0 {
            return Err(Error::Conflict);
        }
        Ok(self.version())
    }
    pub fn migrate_background_batch(&mut self, ticket: usize, batch: usize) -> Result<usize> {
        if self.migration_ticket(batch)? != ticket {
            return Err(Error::Conflict);
        }
        self.migrate_batch(batch)
    }
}
#[derive(Clone)]
pub struct SharedDatabase(std::sync::Arc<std::sync::Mutex<Database>>);
impl SharedDatabase {
    pub fn reader(&self) -> Result<Database> {
        self.0.lock().map_err(|_| Error::Conflict)?.reader()
    }
    pub fn new(db: Database) -> Self {
        Self(std::sync::Arc::new(std::sync::Mutex::new(db)))
    }
    /// Drain a background migration without holding the engine lock between batches.
    pub fn migrate_background(
        &self,
        batch: usize,
    ) -> Result<std::thread::JoinHandle<Result<usize>>> {
        let db = self.clone();
        let version =
            db.0.lock()
                .map_err(|_| Error::Conflict)?
                .migration_ticket(batch)?;
        Ok(std::thread::Builder::new()
            .name("yalqun-migration".into())
            .spawn(move || {
                let mut total = 0;
                loop {
                    let mut guard = db.0.lock().map_err(|_| Error::Conflict)?;
                    let n = guard.migrate_background_batch(version, batch)?;
                    total += n;
                    if n == 0 {
                        return Ok(total);
                    }
                    drop(guard);
                    std::thread::yield_now();
                }
            })?)
    }
    pub fn transaction<T>(
        &self,
        scope: Scope,
        f: impl FnOnce(&mut Session<'_>) -> Result<T>,
    ) -> Result<T> {
        self.0
            .lock()
            .map_err(|_| Error::Conflict)?
            .transaction(|db| f(&mut Session { db, scope }))
    }
}
pub struct Session<'a> {
    db: &'a mut Database,
    scope: Scope,
}
impl Session<'_> {
    pub fn execute(&mut self, name: &str, params: &[(&str, Input<'_>)]) -> Result<Output> {
        self.db.execute_in(self.scope, name, params)
    }
}

impl Database {
    pub fn sample_context(&mut self, id: Rid, field: &str, seed: u64) -> Result<Context> {
        let (Value::Block { bits, .. } | Value::Observed { bits, .. }) = self.handle(id, field)?
        else {
            return Err(Error::Type);
        };
        let index =
            self.sample(id, field, &(0..bits).collect::<Vec<_>>(), Basis::Z, 1, seed)?[0] as u64;
        Ok(Context {
            index,
            width: bits,
            sampled: true,
        })
    }
    pub fn transaction_in<T>(
        &mut self,
        scope: Scope,
        f: impl FnOnce(&mut Session<'_>) -> Result<T>,
    ) -> Result<T> {
        self.transaction(|db| f(&mut Session { db, scope }))
    }
    pub fn sampled_transaction<T>(
        &mut self,
        id: Rid,
        field: &str,
        seed: u64,
        f: impl FnOnce(&mut Session<'_>) -> Result<T>,
    ) -> Result<(Context, T)> {
        let c = self.sample_context(id, field, seed)?;
        Ok((c, self.transaction_in(Scope::At(c), f)?))
    }
    pub fn when_sample(
        &mut self,
        id: Rid,
        field: &str,
        query: &str,
        params: &[(&str, Input<'_>)],
        seed: u64,
    ) -> Result<(Context, Output)> {
        let state = self.handle(id, field)?;
        let c = self.sample_context(id, field, seed)?;
        let run = |db: &mut Self| {
            if db.handle(id, field)? != state {
                return Err(Error::Conflict);
            }
            let output = db.execute_in(Scope::At(c), query, params)?;
            if !matches!(output, Output::Rows(_)) {
                db.patch_meta(
                    id,
                    Row::from([(format!("#sample:{field}"), Value::Rid(c.index))]),
                )?;
            }
            Ok((c, output))
        };
        if self.backup.is_some() {
            run(self)
        } else {
            self.transaction(run)
        }
    }
}

impl Database {
    pub fn observation_field(
        &self,
        id: Rid,
        field: &str,
        scope: Scope,
    ) -> Result<&representation::Observation> {
        let base = self.rows.get(&id).ok_or(Error::NotFound)?;
        let schema = &self.versions.last().ok_or(Error::NotFound)?.schema;
        let c = if let Scope::At(x) = scope {
            Some(x)
        } else {
            None
        };
        if !context::visible(base, c, schema)? {
            return Err(Error::NotFound);
        }
        if let Some(m) = schema.fields.get(field).ok_or(Error::NotFound)?.hidden {
            if !m.matches(c.ok_or(Error::Context)?)? {
                return Err(Error::NotFound);
            }
        }
        let row = context::overlay(base, c);
        let Some(Value::Observed { token, .. }) = row.get(field) else {
            return Err(Error::Type);
        };
        self.store
            .payloads
            .get(token)
            .map(AsRef::as_ref)
            .ok_or(Error::Corrupt)
    }
    pub fn attach(&mut self, id: Rid, name: &str, data: representation::Observation) -> Result<()> {
        use representation::Representation;
        if name.is_empty()
            || self
                .rows
                .get(&id)
                .is_none_or(|r| r.contains_key("#deleted"))
        {
            return Err(Error::NotFound);
        }
        self.reserve_observations(data.memory_charge())?;
        let key = (id, name.to_owned());
        if self.observations.contains_key(&key) {
            return Err(Error::Duplicate(name.into()));
        }
        data.validate()?;
        self.store
            .commit(&Delta::Observation(id, name.to_owned(), data.clone()))?;
        self.store.charge += data.memory_charge();
        self.observations.insert(key, std::sync::Arc::new(data));
        Ok(())
    }
    pub fn observation(
        &self,
        id: Rid,
        name: &str,
        scope: Scope,
    ) -> Result<&representation::Observation> {
        let row = self.rows.get(&id).ok_or(Error::NotFound)?;
        let c = if let Scope::At(x) = scope {
            Some(x)
        } else {
            None
        };
        if !context::visible(row, c, &self.versions.last().ok_or(Error::NotFound)?.schema)? {
            return Err(Error::NotFound);
        }
        self.observations
            .get(&(id, name.into()))
            .map(AsRef::as_ref)
            .ok_or(Error::NotFound)
    }
}

impl Database {
    /// Rebuild into a new directory. Never replace or truncate the source.
    pub fn compact_into(&mut self, destination: impl AsRef<Path>) -> Result<()> {
        self.store.compact(
            destination.as_ref(),
            &self.sources,
            &self.rows,
            &self.observations,
        )
    }
    pub fn snapshot(&mut self, destination: impl AsRef<Path>) -> Result<()> {
        self.store.snapshot(destination.as_ref())
    }
}

#[derive(Debug)]
pub struct Profile {
    pub adaptive: AdaptiveProfile,
    pub allocations: Option<telemetry::Allocations>,
    pub device_io: telemetry::Devices,
    pub plan: String,
    pub elapsed: std::time::Duration,
    pub candidates: usize,
    pub state_reads: u64,
    pub bytes_read: u64,
    pub wal_bytes: u64,
    pub coalesced: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub expressions_reused: u64,
    pub conditions_evaluated: u64,
    pub conditions_skipped: u64,
    pub bitmap_hits: u64,
    pub range_hits: u64,
    pub adaptive_hits: u64,
}
impl Database {
    pub fn profile(
        &mut self,
        scope: Scope,
        name: &str,
        params: &[(&str, Input<'_>)],
    ) -> Result<(Output, Profile)> {
        let plan = self.explain(name)?;
        let before = self.stats();
        let (evaluated, skipped, bitmap, range, adaptive) = (
            self.evaluated,
            self.skipped,
            self.bitmap_hits,
            self.range_hits,
            self.adaptive_hits,
        );
        let devices = telemetry::devices();
        let start = std::time::Instant::now();
        let output = self.execute_in(scope, name, params)?;
        let elapsed = start.elapsed();
        let after = self.stats();
        Ok((
            output,
            Profile {
                adaptive: self.adaptive.profile.clone(),
                allocations: self.last_allocations,
                device_io: telemetry::delta(&devices, telemetry::devices()),
                plan,
                elapsed,
                candidates: after.candidates,
                state_reads: after.state_reads - before.state_reads,
                bytes_read: after.bytes_read - before.bytes_read,
                wal_bytes: after.wal_bytes - before.wal_bytes,
                coalesced: after.coalesced - before.coalesced,
                cache_hits: after.cache_hits - before.cache_hits,
                cache_misses: after.cache_misses - before.cache_misses,
                expressions_reused: after.expressions_reused - before.expressions_reused,
                conditions_evaluated: self.evaluated - evaluated,
                conditions_skipped: self.skipped - skipped,
                bitmap_hits: self.bitmap_hits - bitmap,
                range_hits: self.range_hits - range,
                adaptive_hits: self.adaptive_hits - adaptive,
            },
        ))
    }
}
