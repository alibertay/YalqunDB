#[path = "adaptive.rs"]
mod adaptive;
#[path = "evaluation.rs"]
mod evaluation;
use super::{dense::*, ir::*, parser::*, storage::*, vm::*, *};
use adaptive::Adaptive;
pub use adaptive::{AdaptivePolicy, AdaptiveProfile};
use evaluation::Evaluation;
use std::{
    collections::{BTreeMap as Map, BTreeSet},
    path::Path,
};
#[derive(Clone, Copy, Debug)]
pub enum Input<'a> {
    Scalar(Value),
    State(&'a [Complex128]),
    Observation(&'a representation::Observation),
}
#[derive(Debug, PartialEq)]
pub enum Output {
    Id(Rid),
    Unit,
    Rows(Vec<Row>),
}
#[derive(Debug, Default)]
pub struct Stats {
    pub observation_charge: usize,
    pub expressions_reused: u64,
    pub state_reads: u64,
    pub bytes_read: u64,
    pub coalesced: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub cache_entries: usize,
    pub evictions: u64,
    pub wal_bytes: u64,
    pub index_bytes: usize,
    pub candidates: usize,
}
struct Version {
    orders: Map<usize, Vec<usize>>,
    schema: Schema,
    plan: Plan,
}
impl Version {
    fn new(src: &str, old: Option<&Self>) -> Result<Self> {
        let schema = parse(src)?;
        let plan = compile(&schema)?;
        for q in schema.queries.values() {
            if let Action::Select(_, cols) = &q.action {
                if cols.iter().any(|k| {
                    schema
                        .fields
                        .get(k)
                        .is_some_and(|f| matches!(f.ty, Type::State(_) | Type::Observation(_)))
                }) {
                    return Err(Error::Type);
                }
            }
        }
        if let Some(v) = old {
            let a = &v.schema;
            if a.table != schema.table
                || a.fields.iter().any(|(k, f)| {
                    schema.fields.get(k).is_none_or(|g| {
                        g.ty != f.ty
                            || g.virtual_ != f.virtual_
                            || g.adaptive != f.adaptive
                            || g.conditional != f.conditional
                            || g.expr.is_some() != f.expr.is_some()
                    })
                })
                || a.defaults
                    .iter()
                    .any(|(k, x)| schema.defaults.get(k) != Some(x))
                || a.references != schema.references
            {
                return Err(Error::SchemaChange);
            }
        }
        let orders = plan.graph.cheap_first(&schema);
        Ok(Self {
            schema,
            plan,
            orders,
        })
    }
}
// Nonnegative finite probabilities sort in IEEE bit order. Canonicalize -0.
fn key(x: f64) -> u64 {
    if x == 0. {
        0
    } else {
        x.to_bits()
    }
}
type Index = Vec<(u64, Rid)>;
fn update_index(idx: &mut Index, id: Rid, old: Option<&Value>, new: Value) {
    if let Some(Value::Prob(x)) = old {
        let pos = idx.binary_search(&(key(*x), id)).expect("indexed row");
        idx.remove(pos);
    }
    if let Value::Prob(x) = new {
        let entry = (key(x), id);
        let pos = idx.partition_point(|e| *e < entry);
        idx.insert(pos, entry);
    }
}
type Backup = (Map<Rid, Row>, Map<String, Index>, ObservationMap, u64);
pub struct Database {
    pub last_allocations: Option<telemetry::Allocations>,
    adaptive: Adaptive,
    pub adaptive_hits: u64,
    pub admission: usize,
    pending: BTreeSet<Rid>,
    store: Store,
    backup: Option<Backup>,
    observations: ObservationMap,
    pub conflict: ConflictPolicy,
    versions: Vec<std::sync::Arc<Version>>,
    sources: Vec<(String, Migration, Evolution)>,
    rows: Map<Rid, Row>,
    indexes: Map<String, Index>,
    pub mode: Mode,
    pub scan: bool,
    pub migration: Migration,
    pub evolution: Evolution,
    candidates: usize,
    pub strategy: Strategy,
    pub bdd_budget: usize,
    pub evaluated: u64,
    pub skipped: u64,
    bitmaps: Map<String, Vec<(Rid, Rid)>>,
    pub bitmap_hits: u64,
    pub range_hits: u64,
}
impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with_observation_limit(path, 256 << 20)
    }
    pub fn open_with_observation_limit(path: impl AsRef<Path>, bytes: usize) -> Result<Self> {
        let (store, mut image) = Store::open_limited(path.as_ref(), bytes)?;
        let sources = std::mem::take(&mut image.sources);
        let mut db = Self::from_image(store, image);
        for (src, m, e) in sources {
            db.migration = m;
            db.evolution = e;
            let v = Version::new(&src, db.versions.last().map(AsRef::as_ref))?;
            db.activate(v);
            db.sources.push((src, m, e));
        }
        Ok(db)
    }
    fn from_image(store: Store, image: Image) -> Self {
        Self {
            last_allocations: None,
            adaptive: Adaptive::new(AdaptivePolicy::Fixed, 32 << 20),
            adaptive_hits: 0,
            admission: 2,
            pending: BTreeSet::new(),
            store,
            backup: None,
            observations: image.observations,
            conflict: ConflictPolicy::Strict,
            versions: vec![],
            sources: vec![],
            rows: image.rows,
            indexes: Map::new(),
            mode: Mode::Vm,
            scan: false,
            migration: Migration::Lazy,
            evolution: Evolution::Preserve,
            candidates: 0,
            strategy: Strategy::Auto,
            bdd_budget: 256,
            evaluated: 0,
            skipped: 0,
            bitmaps: Map::new(),
            bitmap_hits: 0,
            range_hits: 0,
        }
    }
    /// Point-in-time read handle. Immutable states and plans are shared. Row
    /// metadata, segment cursor and the bounded expression cache are private.
    pub fn reader(&self) -> Result<Self> {
        let mut db = Self::from_image(self.store.reader()?, Image::default());
        db.rows = self.rows.clone();
        db.observations = self.observations.clone();
        db.versions = self.versions.clone();
        db.indexes = self.indexes.clone();
        db.pending = self.pending.clone();
        db.admission = self.admission;
        db.adaptive = self.adaptive.empty();
        db.mode = self.mode;
        db.scan = self.scan;
        db.evolution = self.evolution;
        db.migration = Migration::Manual;
        db.strategy = self.strategy;
        db.bdd_budget = self.bdd_budget;
        Ok(db)
    }
    fn activate(&mut self, v: Version) {
        for (k, _) in v.plan.ranges.values() {
            self.indexes.entry(k.clone()).or_insert_with(|| {
                let mut idx: Index = self
                    .rows
                    .iter()
                    .filter_map(|(id, row)| {
                        if let Some(&Value::Prob(x)) = row.get(k) {
                            Some((key(x), *id))
                        } else {
                            None
                        }
                    })
                    .collect();
                idx.sort_unstable();
                idx
            });
        }
        self.versions.push(std::sync::Arc::new(v));
        self.refresh_pending();
    }
    pub fn register_file(&mut self, p: impl AsRef<Path>) -> Result<usize> {
        self.register(&std::fs::read_to_string(p)?)
    }
    pub fn register(&mut self, src: &str) -> Result<usize> {
        self.register_backfill(src, &Map::new())
    }
    /// Supply each new required scalar for every live RID, atomically with the catalog.
    pub fn register_backfill(&mut self, src: &str, values: &Map<Rid, Row>) -> Result<usize> {
        if self.backup.is_some() {
            return Err(Error::Conflict);
        }
        let v = Version::new(src, self.versions.last().map(AsRef::as_ref))?;
        let required: Map<_, _> = v
            .schema
            .fields
            .iter()
            .filter(|(k, f)| {
                f.expr.is_none()
                    && !v.schema.defaults.contains_key(*k)
                    && self
                        .versions
                        .last()
                        .is_some_and(|old| !old.schema.fields.contains_key(*k))
            })
            .map(|(k, f)| (k.clone(), f.ty))
            .collect();
        if !required.is_empty() {
            for (id, row) in &self.rows {
                if row.contains_key("#deleted") {
                    continue;
                }
                let patch = values.get(id).ok_or(Error::SchemaChange)?;
                if patch.len() != required.len() {
                    return Err(Error::SchemaChange);
                }
                for (k, ty) in &required {
                    let x = patch.get(k).ok_or(Error::Missing)?;
                    if matches!(x, Value::Block { .. } | Value::Observed { .. }) {
                        return Err(Error::Type);
                    }
                    x.check(*ty)?;
                }
            }
        }
        if values.keys().any(|id| {
            required.is_empty() || self.rows.get(id).is_none_or(|r| r.contains_key("#deleted"))
        }) {
            return Err(Error::SchemaChange);
        }
        self.begin()?;
        let old = self.version();
        let result = (|| {
            self.store
                .commit(&Delta::Catalog(src.into(), self.migration, self.evolution))?;
            for (&id, patch) in values {
                self.store.commit(&Delta::Patch(id, patch.clone()))?;
                self.rows.get_mut(&id).unwrap().extend(patch.clone());
            }
            self.activate(v);
            if self.migration == Migration::Immediate || self.evolution == Evolution::Recompute {
                self.migrate_batch(usize::MAX)?;
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.versions.truncate(old);
            self.rollback()?;
            return Err(e);
        }
        if let Err(e) = self.commit() {
            self.versions.truncate(old);
            self.refresh_pending();
            return Err(e);
        }
        self.sources
            .push((src.to_owned(), self.migration, self.evolution));
        Ok(self.version())
    }
    pub fn version(&self) -> usize {
        self.versions.len()
    }
    fn get(&self, v: usize) -> Result<&Version> {
        self.versions
            .get(v.checked_sub(1).ok_or(Error::NotFound)?)
            .map(AsRef::as_ref)
            .ok_or(Error::NotFound)
    }
    pub fn params(&self, v: usize, name: &str) -> Result<&Params> {
        Ok(&self
            .get(v)?
            .schema
            .queries
            .get(name)
            .ok_or_else(|| Error::Unknown(name.into()))?
            .args)
    }
    pub fn configure_cache(&mut self, entries: usize, policy: Eviction) {
        self.adaptive.clear();
        self.store.cache = lru::LruCache::unbounded();
        self.store.math_cache = lru::LruCache::unbounded();
        self.store.capacity = entries;
        self.store.policy = policy;
    }
    pub fn memory_budget(&mut self, bytes: usize) {
        self.store.budget = bytes;
    }
    pub fn stats(&self) -> Stats {
        Stats {
            observation_charge: self.store.charge,
            expressions_reused: self.store.reused,
            state_reads: self.store.reads,
            bytes_read: self.store.bytes,
            coalesced: self.store.coalesced,
            cache_hits: self.store.hits,
            cache_misses: self.store.misses,
            cache_entries: self.store.cache.len() + self.store.math_cache.len(),
            evictions: self.store.evictions,
            wal_bytes: self.store.wal_bytes,
            index_bytes: self
                .indexes
                .values()
                .map(|v| v.capacity() * std::mem::size_of::<(u64, Rid)>())
                .sum::<usize>()
                + self
                    .bitmaps
                    .values()
                    .map(|runs| runs.capacity() * std::mem::size_of::<(Rid, Rid)>())
                    .sum::<usize>(),
            candidates: self.candidates,
        }
    }
    pub fn execute(&mut self, name: &str, params: &[(&str, Input<'_>)]) -> Result<Output> {
        self.execute_version(self.version(), name, params)
    }
    pub fn execute_version(
        &mut self,
        v: usize,
        name: &str,
        params: &[(&str, Input<'_>)],
    ) -> Result<Output> {
        self.scoped(v, Scope::Auto, name, params)
    }
    pub fn begin(&mut self) -> Result<()> {
        if self.store.readonly {
            return Err(Error::ForbiddenWrite);
        }
        if self.backup.is_some() {
            return Err(Error::Conflict);
        }
        self.backup = Some((
            self.rows.clone(),
            self.indexes.clone(),
            self.observations.clone(),
            self.payload_mark(),
        ));
        self.store.pending = Some(vec![]);
        Ok(())
    }
    pub fn rollback(&mut self) -> Result<()> {
        let mark;
        (self.rows, self.indexes, self.observations, mark) =
            self.backup.take().ok_or(Error::Conflict)?;
        self.restore_payloads(mark);
        self.store.charge = self
            .observations
            .values()
            .chain(self.store.payloads.values())
            .map(|o| o.memory_charge())
            .sum();
        self.bitmaps.clear();
        self.adaptive.clear();
        self.store.cache.clear();
        self.store.math_cache.clear();
        self.store.pending = None;
        self.refresh_pending();
        Ok(())
    }
    pub fn commit(&mut self) -> Result<()> {
        let ds = self.store.pending.take().ok_or(Error::Conflict)?;
        if !ds.is_empty() {
            if let Err(e) = self.store.commit(&Delta::Batch(ds)) {
                self.rollback()?;
                return Err(e);
            }
        }
        self.backup = None;
        Ok(())
    }
    pub fn transaction<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.begin()?;
        match f(self) {
            Ok(x) => {
                self.commit()?;
                Ok(x)
            }
            Err(e) => {
                self.rollback()?;
                Err(e)
            }
        }
    }
    pub fn execute_in(
        &mut self,
        scope: Scope,
        name: &str,
        params: &[(&str, Input<'_>)],
    ) -> Result<Output> {
        self.scoped(self.version(), scope, name, params)
    }
    pub fn scoped(
        &mut self,
        v: usize,
        scope: Scope,
        name: &str,
        params: &[(&str, Input<'_>)],
    ) -> Result<Output> {
        self.adaptive.begin();
        let mark = telemetry::Allocations::current();
        let result = self.run_selected(v, scope, name, params, None);
        self.last_allocations = telemetry::Allocations::since(mark);
        result
    }
    fn reserve_observations(&mut self, bytes: usize) -> Result<()> {
        if self
            .store
            .charge
            .checked_add(bytes)
            .is_none_or(|v| v > self.store.observation_limit)
        {
            if self.backup.is_none() {
                let previous = self.payload_mark();
                self.store.charge =
                    reclaim(&self.rows, &mut self.observations, &mut self.store.payloads);
                if previous != self.payload_mark() {
                    self.store.math_cache.clear();
                    self.adaptive.clear();
                }
            }
            if self
                .store
                .charge
                .checked_add(bytes)
                .is_none_or(|v| v > self.store.observation_limit)
            {
                return Err(Error::Budget);
            }
        }
        Ok(())
    }
    fn payload_mark(&self) -> u64 {
        self.store.payloads.last_key_value().map_or(0, |(k, _)| *k)
    }
    fn restore_payloads(&mut self, mark: u64) {
        if self.payload_mark() > mark {
            // Unpublished observation tokens may be reused by the next statement.
            self.store.math_cache.clear();
            self.adaptive.clear();
        }
        while self.payload_mark() > mark {
            if let Some((_, p)) = self.store.payloads.pop_last() {
                self.store.charge -= p.memory_charge();
            }
        }
    }
    fn run_selected(
        &mut self,
        v: usize,
        scope: Scope,
        name: &str,
        params: &[(&str, Input<'_>)],
        only: Option<Rid>,
    ) -> Result<Output> {
        let bytes = params.iter().try_fold(0usize, |n, (_, p)| match p {
            Input::Observation(data) => n.checked_add(data.memory_charge()).ok_or(Error::Budget),
            _ => Ok(n),
        })?;
        if bytes > 0 {
            self.reserve_observations(bytes)?;
        }
        let mark = self.payload_mark();
        let result = self.execute_plan(v, scope, name, params, only, None);
        self.collect_plan_counters();
        if result.is_err() {
            self.restore_payloads(mark);
        }
        result
    }
    fn collect_plan_counters(&mut self) {
        self.adaptive_hits = self.store.adaptive_hits;
        self.skipped += std::mem::take(&mut self.store.skipped);
        self.evaluated += std::mem::take(&mut self.store.evaluated);
    }
    /// Insert a single dense argument without materializing its vector. Only
    /// this path can pass a validated, freshly persisted block to the plan.
    pub fn insert_stream(
        &mut self,
        scope: Scope,
        name: &str,
        values: impl IntoIterator<Item = Complex128>,
    ) -> Result<Output> {
        self.adaptive.begin();
        let mark = telemetry::Allocations::current();
        let result = self.run_stream(scope, name, values.into_iter());
        self.collect_plan_counters();
        self.last_allocations = telemetry::Allocations::since(mark);
        result
    }
    fn run_stream(
        &mut self,
        scope: Scope,
        name: &str,
        values: impl Iterator<Item = Complex128>,
    ) -> Result<Output> {
        let version = self.version();
        let spec = self.params(version, name)?;
        let [(key, Type::State(bits))] = spec.as_slice() else {
            return Err(Error::Type);
        };
        if !matches!(&self.get(version)?.schema.queries[name].action,Action::Insert(m) if m.values().any(|k|k==key))
        {
            return Err(Error::Type);
        }
        let (key, bits) = (key.clone(), *bits);
        let block = self.store.append_stream(bits, values)?;
        self.execute_plan(version, scope, name, &[], None, Some((&key, block)))
    }
    fn execute_plan(
        &mut self,
        v: usize,
        scope: Scope,
        name: &str,
        params: &[(&str, Input<'_>)],
        only: Option<Rid>,
        stream: Option<(&str, Value)>,
    ) -> Result<Output> {
        let c = match scope {
            Scope::At(c) => Some(c),
            _ => None,
        };
        self.store.ready()?;
        let spec = self.params(v, name)?;
        let mut args = Row::new();
        let mut states = vec![];
        let mut payloads = vec![];
        let mut seen = BTreeSet::new();
        for &(k, input) in params {
            if !seen.insert(k) {
                return Err(Error::Duplicate(k.into()));
            }
            let t = spec
                .iter()
                .find(|(p, _)| p == k)
                .ok_or_else(|| Error::Unknown(k.into()))?
                .1;
            match input {
                Input::Scalar(Value::Block { .. } | Value::Observed { .. }) => {
                    return Err(Error::Type)
                }
                Input::Observation(data) => {
                    use representation::Representation;
                    let Type::Observation(bits) = t else {
                        return Err(Error::Type);
                    };
                    data.validate()?;
                    if data.bits()? != bits {
                        return Err(Error::Dimension);
                    }
                    payloads.push((k, data, bits));
                }
                Input::Scalar(x) => {
                    args.insert(k.into(), x.check(t)?);
                }
                Input::State(buf) => {
                    let Type::State(bits) = t else {
                        return Err(Error::Type);
                    };
                    states.push((k, buf, bits));
                }
            }
        }
        if let Some((name, block)) = stream {
            args.insert(name.to_owned(), block);
        }
        if seen.len() + usize::from(stream.is_some()) != spec.len() {
            return Err(Error::Missing);
        }
        let read = matches!(
            self.versions[v - 1].schema.queries[name].action,
            Action::Select(..)
        );
        if !read && self.store.readonly {
            return Err(Error::ForbiddenWrite);
        }
        if !payloads.is_empty()
            && !matches!(
                self.versions[v - 1].schema.queries[name].action,
                Action::Insert(_) | Action::Update(_, _, None)
            )
        {
            return Err(Error::Type);
        }
        if !self.store.readonly
            && !self.pending.is_empty()
            && v == self.version()
            && self.migration != Migration::Manual
        {
            if self.migration == Migration::Background {
                self.migrate_batch(8)?;
            }
            if !read
                || self.migration == Migration::Lazy
                    && self.versions[v - 1].plan.access[name]
                        .reads
                        .iter()
                        .any(|k| {
                            self.versions[v - 1].plan.fields.contains_key(k)
                                || self.versions[v - 1].schema.defaults.contains_key(k)
                        })
            {
                self.migrate_batch(usize::MAX)?;
            }
        }
        let c = if let Some(spec) = self.versions[v - 1].schema.samples.get(name).cloned() {
            if c.is_some() {
                return Err(Error::Context);
            }
            let Value::Rid(id) = args[&spec.id] else {
                return Err(Error::Type);
            };
            let seed = if let Some(k) = spec.seed {
                let Value::Int(seed) = args[&k] else {
                    return Err(Error::Type);
                };
                seed.try_into().map_err(|_| Error::Overflow)?
            } else {
                rand::random()
            };
            Some(self.sample_context(id, &spec.field, seed)?)
        } else {
            c
        };
        let Version { schema, plan, .. } = &*self.versions[v - 1];
        let q = &schema.queries[name];
        self.candidates = 0;
        if !read {
            self.bitmaps.clear()
        }
        if let Action::Select(_, cols) = &q.action {
            if !states.is_empty() {
                return Err(Error::Type);
            }
            let range = plan
                .ranges
                .get(name)
                .filter(|_| !self.scan && c.is_none() && self.pending_migrations() == 0);
            let root = plan.graph.filters[name];
            let bits = predicate::Bits::plan(
                &plan.graph,
                root,
                if self.mode == Mode::Vm {
                    self.strategy
                } else {
                    Strategy::Expression
                },
                self.bdd_budget,
            );
            let declared = plan.graph.index_root(root);
            let index_root = declared.unwrap_or(root);
            let bitmap = (only.is_none()
                && !self.scan
                && schema.index[name] != "none"
                && (declared.is_some() || schema.index[name] == "manual" && params.is_empty()))
            .then(|| {
                let hidden: Vec<_> = plan.access[name]
                    .reads
                    .iter()
                    .filter_map(|k| schema.fields[k].hidden)
                    .collect();
                format!("{v}:{c:?}:{index_root}:{hidden:?}")
            });
            let cached = bitmap.as_ref().and_then(|k| self.bitmaps.get(k));
            let ids: Box<dyn Iterator<Item = Rid>> = if let Some(id) = only {
                Box::new(std::iter::once(id))
            } else if let Some(runs) = cached {
                self.bitmap_hits += 1;
                Box::new(runs.iter().flat_map(|(a, b)| *a..=*b))
            } else if let Some((k, param)) = range.filter(|_| bitmap.is_none()) {
                let Value::Prob(x) = args[param] else {
                    return Err(Error::Type);
                };
                self.range_hits += 1;
                let idx = &self.indexes[k];
                let start = idx.partition_point(|e| e.0 < key(x));
                let mut ids: Vec<_> = idx[start..].iter().map(|e| e.1).collect();
                ids.sort_unstable();
                Box::new(ids.into_iter())
            } else {
                Box::new(self.rows.keys().copied())
            };
            let direct = c.is_none()
                && !filter_is_lazy(&plan.filters[name])
                && bitmap.is_none()
                && self.pending.is_empty()
                && plan.access[name]
                    .reads
                    .iter()
                    .all(|k| !schema.fields[k].virtual_ && schema.fields[k].hidden.is_none());
            let filter = &plan.filters[name];
            let mut runs: Vec<(Rid, Rid)> = vec![];
            let mut out = vec![];
            for id in ids {
                self.candidates += 1;
                let base = &self.rows[&id];
                if !context::visible(base, c, schema)? {
                    continue;
                }
                if direct {
                    self.evaluated += 1;
                    if filter.run(self.mode, base, &args, &mut self.store)? == Value::Bool(true) {
                        let mut projected = Row::new();
                        for col in cols {
                            let value = if col == "@rid" {
                                Value::Rid(id)
                            } else {
                                *base.get(col).ok_or(Error::Missing)?
                            };
                            projected.insert(col.clone(), value);
                        }
                        out.push(projected)
                    }
                    continue;
                }
                let mut hidden = false;
                for k in &plan.access[name].reads {
                    if let Some(m) = schema.fields[k].hidden {
                        if !m.matches(c.ok_or(Error::Context)?)? {
                            hidden = true;
                            break;
                        }
                    }
                }
                if hidden {
                    continue;
                }
                let mut eval = Evaluation {
                    version: &self.versions[v - 1],
                    row: context::view(base, c, schema, plan),
                    args: &args,
                    store: &mut self.store,
                    adaptive: &mut self.adaptive,
                    admission: self.admission,
                    identity: (v, id),
                    mode: self.mode,
                    memo: Map::new(),
                };
                let prefix = bitmap.is_some() && index_root != root;
                if prefix {
                    if cached.is_none() {
                        if eval.eval(index_root, 0)? != Value::Bool(true) {
                            self.evaluated += 1;
                            self.skipped += 1;
                            continue;
                        }
                        add_rid(&mut runs, id);
                    }
                    eval.memo.insert(index_root, Value::Bool(true));
                }
                let pass = if cached.is_some() && !prefix {
                    self.skipped += 1;
                    true
                } else {
                    self.evaluated += 1;
                    if let Some(ok) = bits.test(c)? {
                        ok
                    } else {
                        eval.eval(root, 0)? == Value::Bool(true)
                    }
                };
                if pass {
                    if bitmap.is_some() && cached.is_none() && !prefix {
                        add_rid(&mut runs, id);
                    }
                    let mut projected = Row::new();
                    for col in cols {
                        let x = if col == "@rid" {
                            Value::Rid(id)
                        } else {
                            eval.field(col, 0)?
                        };
                        projected.insert(col.clone(), x);
                    }
                    out.push(projected);
                }
            }
            if cached.is_none() {
                if let Some(k) = bitmap {
                    if self.bitmaps.len() >= 64 {
                        self.bitmaps.clear()
                    }
                    self.bitmaps.insert(k, runs);
                }
            }
            return Ok(Output::Rows(out));
        }
        if scope == Scope::Auto
            && (!schema.visibility.is_empty()
                || schema
                    .fields
                    .values()
                    .any(|f| f.conditional || f.hidden.is_some()))
        {
            return Err(Error::Context);
        }
        if v != self.versions.len() && {
            let latest = &self.versions.last().unwrap().schema;
            latest.fields != schema.fields
                || latest.conditions != schema.conditions
                || latest.visibility != schema.visibility
                || latest.defaults != schema.defaults
        } {
            return Err(Error::SchemaChange);
        }
        if scope == Scope::Auto {
            if let Action::Delete(p) | Action::Update(p, _, _) = &q.action {
                if let Value::Rid(id) = args[p] {
                    if self.rows.get(&id).is_some_and(context::has_views) {
                        return Err(Error::Context);
                    }
                }
            }
        }
        if let Action::Delete(p) = &q.action {
            let Value::Rid(id) = args[p] else {
                return Err(Error::Type);
            };
            for field in &schema.references {
                for (&rid, row) in &self.rows {
                    if rid == id || row.contains_key("#deleted") {
                        continue;
                    }
                    if let Some(x) = c {
                        if context::visible(row, c, schema)?
                            && context::overlay(row, Some(x)).get(field) == Some(&Value::Rid(id))
                        {
                            return Err(Error::Conflict);
                        }
                    } else if row.iter().any(|(k, v)| {
                        (k == field || k.ends_with(&format!(":{field}"))) && *v == Value::Rid(id)
                    }) {
                        return Err(Error::Conflict);
                    }
                }
            }
            let base = self.rows.get_mut(&id).ok_or(Error::NotFound)?;
            if base.contains_key("#deleted") || c.is_some() && !context::visible(base, c, schema)? {
                return Err(Error::NotFound);
            }
            let k = c.map_or_else(|| "#deleted".into(), |x| format!("#{}:!", x.label()));
            let d = Row::from([(k, Value::Bool(true))]);
            self.store.commit(&Delta::Patch(id, d.clone()))?;
            base.extend(d);
            if c.is_none() {
                self.pending.remove(&id);
            }
            return Ok(Output::Unit);
        }
        let (id, mut bindings, output) = match &q.action {
            Action::Insert(m) => {
                let id = self
                    .rows
                    .last_key_value()
                    .map_or(0, |(id, _)| *id)
                    .checked_add(1)
                    .ok_or(Error::Overflow)?;
                (id, m, Output::Id(id))
            }
            Action::Update(param, m, _) => {
                let Value::Rid(id) = args[param] else {
                    return Err(Error::Type);
                };
                if !self.rows.contains_key(&id) {
                    return Err(Error::NotFound);
                }
                (id, m, Output::Unit)
            }
            _ => unreachable!(),
        };
        let insert = matches!(q.action, Action::Insert(_));
        let base = self.rows.get(&id).cloned().unwrap_or_default();
        if base.contains_key("#deleted") || c.is_some() && !context::visible(&base, c, schema)? {
            return Err(Error::NotFound);
        }
        let mut staged = vec![];
        for (k, data, bits) in payloads {
            if !bindings.values().any(|p| p == k) {
                return Err(Error::Type);
            }
            let token = self.payload_mark().checked_add(1).ok_or(Error::Overflow)?;
            self.store.charge += data.memory_charge();
            self.store
                .payloads
                .insert(token, std::sync::Arc::new(data.clone()));
            args.insert(k.to_owned(), Value::Observed { token, bits });
            staged.push(Delta::Payload(token, data.clone()));
        }
        for (k, buf, bits) in states {
            let previous = bindings
                .iter()
                .find(|(_, p)| *p == k)
                .and_then(|(key, _)| base.get(key));
            let block = match previous {
                Some(Value::Block { offset, .. }) if base.contains_key("#keep") && c.is_none() => {
                    self.store.append_version(*offset, buf, bits)?
                }
                _ => self.store.append(buf, bits)?,
            };
            args.insert(k.into(), block);
        }
        let mut row = context::view(&base, c, schema, plan);
        let mut delta = Row::new();
        if insert || c.is_none() && self.pending.contains(&id) {
            for (k, x) in &schema.defaults {
                if !base.contains_key(k) {
                    delta.insert(k.clone(), *x);
                }
            }
        }
        let mut chosen = Map::new();
        if let Action::Update(_, _, Some(choice)) = &q.action {
            if let Some(x) = c {
                for k in &plan.access[name].reads {
                    if let Some(m) = schema.fields[k].hidden {
                        if !m.matches(x)? {
                            return Err(Error::Context);
                        }
                    }
                }
            }
            let mut guards = vec![];
            let mut eval = Evaluation {
                version: &self.versions[v - 1],
                row: row.clone(),
                args: &args,
                store: &mut self.store,
                adaptive: &mut self.adaptive,
                admission: self.admission,
                identity: (v, id),
                mode: self.mode,
                memo: Map::new(),
            };
            for (&root, (_, b)) in plan.graph.guards[name].iter().zip(&choice.arms) {
                self.evaluated += 1;
                let yes = eval.eval(root, 0)? == Value::Bool(true);
                guards.push((yes, b));
                if yes && !choice.all {
                    break;
                }
            }
            let policy = if choice.all {
                Policy::All
            } else {
                Policy::First
            };
            branches(
                &mut chosen,
                policy,
                &guards,
                choice.otherwise.as_ref().as_ref(),
                |target, b| {
                    for (k, p) in *b {
                        if let Some(old) = target.insert(k.clone(), p.clone()) {
                            if args[&old] != args[p] {
                                return Err(Error::Conflict);
                            }
                        }
                    }
                    Ok(())
                },
            )?;
            bindings = &chosen;
        }
        let mut touched = Row::new();
        for (k, p) in bindings {
            let mut val = args[p];
            if let Some(x) = c {
                if let Some(m) = schema.fields[k].hidden {
                    if !m.matches(x)? {
                        return Err(Error::Context);
                    }
                }
                let path = format!("#{}:{k}", x.label());
                if let Some(old) = base.get(&path) {
                    let priority = match base.get(&format!("{path}#")) {
                        Some(Value::Int(n)) => *n,
                        _ => 0,
                    };
                    val = context::resolve(*old, val, self.conflict, priority)?;
                }
            }
            if schema.references.contains(k) {
                let Value::Rid(target) = val else {
                    return Err(Error::Type);
                };
                if target != id {
                    let dest = self.rows.get(&target).ok_or(Error::NotFound)?;
                    if let Some(x) = c {
                        if !context::visible(dest, Some(x), schema)? {
                            return Err(Error::Conflict);
                        }
                    } else if dest.contains_key("#deleted")
                        || dest.contains_key("#only")
                        || dest.keys().any(|k| k.ends_with(":!"))
                    {
                        return Err(Error::Conflict);
                    }
                }
            }
            touched.insert(k.clone(), val);
            if row.insert(k.clone(), val) != Some(val) {
                delta.insert(k.clone(), val);
            }
        }
        if insert || c.is_none() {
            let mut eval = Evaluation {
                version: &self.versions[v - 1],
                row,
                args: &args,
                store: &mut self.store,
                adaptive: &mut self.adaptive,
                admission: self.admission,
                identity: (v, id),
                mode: self.mode,
                memo: Map::new(),
            };
            for k in &plan.order {
                if !schema.fields[k].virtual_
                    && (self.evolution == Evolution::OnWrite
                        || insert
                        || !eval.row.contains_key(k)
                        || plan.fields[k].reads().iter().any(|d| delta.contains_key(d)))
                {
                    let old = eval.row.remove(k);
                    let x = eval.field(k, 0)?;
                    if old != Some(x) {
                        delta.insert(k.clone(), x);
                    }
                }
            }
        }
        if let Some(x) = c {
            if insert {
                delta.insert("#only".into(), Value::Rid(x.index | (1 << x.width)));
            } else {
                let mut patch = Row::new();
                for (k, v) in delta {
                    if schema.fields[&k].expr.is_some() {
                        continue;
                    }
                    let path = format!("#{}:{k}", x.label());
                    if let ConflictPolicy::Priority(n) = self.conflict {
                        patch.insert(format!("{path}#"), Value::Int(n));
                    }
                    patch.insert(path, v);
                }
                if patch.is_empty() && !staged.is_empty() {
                    self.restore_payloads(self.payload_mark() - staged.len() as u64);
                }
                if !patch.is_empty() {
                    publish(&mut self.store, id, &patch, staged)?;
                    self.rows.get_mut(&id).unwrap().extend(patch);
                }
                return Ok(output);
            }
        } else {
            for (k, &v) in &touched {
                for (path, old) in &base {
                    if path.starts_with('#')
                        && path.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
                        && path.ends_with(&format!(":{k}"))
                        && *old != Value::Null
                    {
                        let priority = match base.get(&format!("{path}#")) {
                            Some(Value::Int(n)) => *n,
                            _ => 0,
                        };
                        let next = context::resolve(*old, v, self.conflict, priority)?;
                        if next != *old || next == v {
                            delta.insert(path.clone(), if next == v { Value::Null } else { next });
                        }
                    }
                }
            }
        }
        if !delta.is_empty() {
            if self.evolution == Evolution::Recompute {
                delta.insert("#schema".into(), Value::Rid(v as u64));
            }
            for (field, val) in &touched {
                let key = format!("#outcome:{field}");
                if matches!(val, Value::Block { .. }) && base.contains_key(&key) {
                    delta.insert(key, Value::Null);
                }
            }
            if let Some(&Value::Rid(keep)) = base.get("#keep") {
                for (k, value) in delta.clone() {
                    if !k.starts_with('#') {
                        if let Value::Block { offset, .. } = value {
                            if let Some(&old @ Value::Block { offset: parent, .. }) = base.get(&k) {
                                delta.insert(format!("#v:{k}:{parent:020}"), old);
                                delta.insert(format!("#p:{k}:{offset}"), Value::Rid(parent));
                                let names: Vec<_> = base
                                    .iter()
                                    .filter(|(key, v)| {
                                        key.starts_with(&format!("#v:{k}:")) && **v != Value::Null
                                    })
                                    .map(|(k, _)| k.clone())
                                    .collect();
                                if keep == 0 {
                                    delta.insert(format!("#v:{k}:{parent:020}"), Value::Null);
                                } else if names.len() >= keep as usize {
                                    for name in names.iter().take(names.len() + 1 - keep as usize) {
                                        delta.insert(name.clone(), Value::Null);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            publish(&mut self.store, id, &delta, staged)?;
            for (k, idx) in &mut self.indexes {
                if let Some(&val) = delta.get(k) {
                    update_index(idx, id, self.rows.get(&id).and_then(|r| r.get(k)), val)
                }
            }
            self.rows.entry(id).or_default().extend(delta);
            if !self.needs(&self.rows[&id]) {
                self.pending.remove(&id);
            }
        }
        Ok(output)
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub enum Migration {
    #[default]
    Lazy,
    Immediate,
    Background,
    Manual,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub enum Evolution {
    #[default]
    Preserve,
    Recompute,
    OnWrite,
}
impl Database {
    fn needs(&self, row: &Row) -> bool {
        let Some(v) = self.versions.last() else {
            return false;
        };
        !row.contains_key("#deleted")
            && (v.schema.defaults.keys().any(|k| !row.contains_key(k))
                || v.plan
                    .order
                    .iter()
                    .any(|k| !v.schema.fields[k].virtual_ && !row.contains_key(k))
                || self.evolution == Evolution::Recompute
                    && row.get("#schema") != Some(&Value::Rid(self.version() as u64)))
    }
    fn refresh_pending(&mut self) {
        self.pending = self
            .rows
            .iter()
            .filter(|(_, r)| self.needs(r))
            .map(|(id, _)| *id)
            .collect();
    }
    pub fn pending_migrations(&self) -> usize {
        self.pending.len()
    }
    pub fn migrate_batch(&mut self, limit: usize) -> Result<usize> {
        let ids: Vec<_> = self.pending.iter().copied().take(limit).collect();
        let v = self.versions.last().ok_or(Error::NotFound)?;
        for id in &ids {
            let mut row = self.rows[id].clone();
            let mut delta = Row::new();
            apply_defaults(&mut row, &v.schema, &mut delta);
            for k in &v.plan.order {
                if !v.schema.fields[k].virtual_
                    && (!row.contains_key(k) || self.evolution == Evolution::Recompute)
                {
                    let val =
                        v.plan.fields[k].run(self.mode, &row, &Row::new(), &mut self.store)?;
                    row.insert(k.clone(), val);
                    delta.insert(k.clone(), val);
                }
            }
            delta.insert("#schema".into(), Value::Rid(self.version() as u64));
            self.store.commit(&Delta::Patch(*id, delta.clone()))?;
            for (k, idx) in &mut self.indexes {
                if let Some(&x) = delta.get(k) {
                    update_index(idx, *id, self.rows[id].get(k), x)
                }
            }
            self.rows.get_mut(id).unwrap().extend(delta);
            self.pending.remove(id);
            self.bitmaps.clear();
        }
        Ok(ids.len())
    }
}
fn apply_defaults(row: &mut Row, s: &Schema, delta: &mut Row) {
    for (k, x) in &s.defaults {
        if !row.contains_key(k) {
            row.insert(k.clone(), *x);
            delta.insert(k.clone(), *x);
        }
    }
}
fn publish(store: &mut Store, id: Rid, row: &Row, mut staged: Vec<Delta>) -> Result<()> {
    let patch = Delta::Patch(id, row.clone());
    if staged.is_empty() {
        return store.commit(&patch);
    }
    staged.push(patch);
    store.commit(&Delta::Batch(staged))
}
fn add_rid(runs: &mut Vec<(Rid, Rid)>, id: Rid) {
    match runs.last_mut() {
        Some((_, b)) if b.checked_add(1) == Some(id) => *b = id,
        _ => runs.push((id, id)),
    }
}
fn filter_is_lazy(p: &Program) -> bool {
    p.0.iter()
        .any(|(op, _)| matches!(op, Op::Logic(..) | Op::Pick(_)))
}
include!("operations.rs");
