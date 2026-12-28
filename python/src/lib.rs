#[global_allocator]
static ALLOCATOR: coredb::telemetry::TrackingAllocator = coredb::telemetry::TrackingAllocator;
use coredb::representation::{
    Approximation, Capability, Generator, Observation, Payload, Representation, Tensor,
};
use coredb::{
    dense::Complex128,
    quantum::{self, Basis, Observable, Operation, Pauli},
    ConflictPolicy, Context, Database as Db, Error, Eviction, Evolution, Input, Migration, Output,
    Scope, Type, Value,
};
use numpy::{PyArray1, PyArray2, PyArrayMethods, PyReadonlyArray1, PyReadonlyArray2};
type MpsSite<'a> = (
    PyReadonlyArray2<'a, Complex128>,
    PyReadonlyArray2<'a, Complex128>,
);
type NetworkSite<'a> = (Vec<u8>, PyReadonlyArray1<'a, Complex128>);
use std::collections::BTreeMap;
fn matrix(a: PyReadonlyArray2<'_, Complex128>) -> PyResult<quantum::Matrix> {
    let a = a.as_array();
    if a.nrows() != a.ncols() {
        return Err(err(Error::Dimension));
    }
    if a.nrows() > 1024 {
        return Err(err(Error::Budget));
    }
    Ok(quantum::Matrix::from_fn(a.nrows(), a.ncols(), |i, j| {
        a[(i, j)]
    }))
}
#[pyclass(name = "Observation", frozen)]
struct PyObservation(Observation);
impl PyObservation {
    fn wrap(data: Payload) -> PyResult<Self> {
        let x = Observation {
            data,
            truncation: None,
        };
        x.validate().map_err(err)?;
        Ok(Self(x))
    }
}
#[pymethods]
impl PyObservation {
    #[staticmethod]
    fn counts(bits: u8, counts: BTreeMap<u64, u64>) -> PyResult<Self> {
        Self::wrap(Payload::Counts(bits, counts))
    }
    #[staticmethod]
    fn distribution(values: Vec<f64>) -> PyResult<Self> {
        Self::wrap(Payload::Distribution(values))
    }
    #[staticmethod]
    fn sparse(bits: u8, values: BTreeMap<u64, (f64, f64)>) -> PyResult<Self> {
        Self::wrap(Payload::Sparse(
            bits,
            values
                .into_iter()
                .map(|(i, (r, s))| (i, Complex128::new(r, s)))
                .collect(),
        ))
    }
    #[staticmethod]
    fn single(v: numpy::PyReadonlyArray1<'_, numpy::Complex32>) -> PyResult<Self> {
        Self::wrap(Payload::Single(v.as_array().iter().copied().collect()))
    }
    #[staticmethod]
    fn stabilizer(g: Vec<(u64, u64, bool)>) -> PyResult<Self> {
        Self::wrap(Payload::Stabilizer(
            g.into_iter()
                .map(|(x, z, negative)| Generator { x, z, negative })
                .collect(),
        ))
    }
    #[staticmethod]
    #[pyo3(signature=(data,tol=1e-12))]
    fn density(data: PyReadonlyArray2<'_, Complex128>, tol: f64) -> PyResult<Self> {
        Self::wrap(Payload::Mixed(
            quantum::Density::new(matrix(data)?, tol).map_err(err)?,
        ))
    }
    #[staticmethod]
    fn product(factors: Vec<PyReadonlyArray1<'_, Complex128>>) -> PyResult<Self> {
        Self::wrap(Payload::Product(
            factors
                .into_iter()
                .map(|v| v.as_array().iter().copied().collect())
                .collect(),
        ))
    }
    #[staticmethod]
    fn z_stabilizer(signs: Vec<bool>) -> PyResult<Self> {
        Self::wrap(Payload::ZStabilizer(signs))
    }
    #[staticmethod]
    fn network(sites: Vec<NetworkSite<'_>>) -> PyResult<Self> {
        Self::wrap(Payload::Network(
            sites
                .into_iter()
                .map(|(bonds, v)| Tensor {
                    bonds,
                    entries: v.as_array().iter().copied().collect(),
                })
                .collect(),
        ))
    }
    #[staticmethod]
    #[pyo3(signature=(sites,truncation=None))]
    fn mps(sites: Vec<MpsSite<'_>>, truncation: Option<(f64, usize)>) -> PyResult<Self> {
        fn factor(arr: PyReadonlyArray2<'_, Complex128>) -> PyResult<quantum::Matrix> {
            let a = arr.as_array();
            if a.nrows() > 512 || a.ncols() > 512 {
                return Err(err(Error::Budget));
            }
            Ok(quantum::Matrix::from_fn(a.nrows(), a.ncols(), |i, j| {
                a[(i, j)]
            }))
        }
        let sites = sites
            .into_iter()
            .map(|(a, b)| Ok([factor(a)?, factor(b)?]))
            .collect::<PyResult<_>>()?;
        let x = Observation {
            data: Payload::Mps(sites),
            truncation: truncation.map(|(discarded_weight, max_bond)| Approximation {
                discarded_weight,
                max_bond,
            }),
        };
        x.validate().map_err(err)?;
        Ok(Self(x))
    }
    fn with_estimates(&self, errors: BTreeMap<u64, f64>) -> PyResult<Self> {
        self.0.clone().with_estimates(errors).map(Self).map_err(err)
    }
    fn metadata(&self, py: Python<'_>) -> PyResult<PyObject> {
        let d = PyDict::new(py);
        d.set_item("representation", self.0.kind())?;
        d.set_item("precision", self.precision())?;
        d.set_item("qubits", self.0.bits().map_err(err)?)?;
        d.set_item(
            "truncation",
            self.0.truncation.map(|m| (m.discarded_weight, m.max_bond)),
        )?;
        d.set_item("reported_z_errors", self.0.estimates())?;
        let supported = [
            Capability::Amplitude,
            Capability::Probability,
            Capability::Purity,
            Capability::Entropy,
        ]
        .into_iter()
        .filter(|c| self.0.supports(*c))
        .map(|c| format!("{c:?}"))
        .collect::<Vec<_>>();
        d.set_item("capabilities", supported)?;
        Ok(d.into_any().unbind())
    }
    fn precision(&self) -> String {
        format!("{:?}", self.0.metadata().precision)
    }
    fn probability(&self, index: u64) -> PyResult<f64> {
        self.0.probability(index).map_err(err)
    }
    fn purity(&self) -> PyResult<f64> {
        match self.0.evaluate(&Operation::Purity, 0).map_err(err)? {
            Value::Float(x) => Ok(x),
            _ => Err(err(Error::Type)),
        }
    }
    fn entropy(&self) -> PyResult<f64> {
        match self.0.evaluate(&Operation::Entropy, 0).map_err(err)? {
            Value::Float(x) => Ok(x),
            _ => Err(err(Error::Type)),
        }
    }
    fn fidelity(&self, other: &Self) -> PyResult<f64> {
        let (Payload::Mixed(a), Payload::Mixed(b)) = (self.0.payload(), other.0.payload()) else {
            return Err(err(Error::Unsupported));
        };
        a.fidelity(b).map_err(err)
    }
}
use pyo3::{
    exceptions::PyValueError,
    prelude::*,
    types::{PyBool, PyDict, PyFloat, PyInt, PyList},
};
fn err(e: Error) -> PyErr {
    PyValueError::new_err(e.to_string())
}
fn pyrow(py: Python<'_>, row: coredb::vm::Row) -> PyResult<PyObject> {
    let d = PyDict::new(py);
    for (k, x) in row {
        match x {
            Value::Int(n) => d.set_item(k, n)?,
            Value::Float(n) => d.set_item(k, n)?,
            Value::Bool(b) => d.set_item(k, b)?,
            Value::Prob(p) => d.set_item(k, p)?,
            Value::Rid(i) => d.set_item(k, i)?,
            _ => return Err(err(Error::Type)),
        }
    }
    Ok(d.into_any().unbind())
}
fn scalar_value(obj: &Bound<'_, PyAny>, t: &Type) -> PyResult<Value> {
    if obj.is_none() {
        return Err(err(Error::Null));
    }
    Ok(match t {
        Type::Prob | Type::F64
            if obj.is_exact_instance_of::<PyFloat>() || obj.is_exact_instance_of::<PyInt>() =>
        {
            if *t == Type::F64 {
                Value::Float(obj.extract()?)
            } else {
                Value::Prob(obj.extract()?)
            }
        }
        Type::I64 if obj.is_exact_instance_of::<PyInt>() => {
            Value::Int(obj.extract().map_err(|_| err(Error::Overflow))?)
        }
        Type::Rid if obj.is_exact_instance_of::<PyInt>() => {
            Value::Rid(obj.extract().map_err(|_| err(Error::Overflow))?)
        }
        Type::Bool if obj.is_exact_instance_of::<PyBool>() => Value::Bool(obj.extract()?),
        _ => return Err(err(Error::Type)),
    })
}
#[pyclass]
struct Database(Option<Db>);
impl Database {
    fn db(&mut self) -> PyResult<&mut Db> {
        self.0
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("Closed"))
    }
    fn run(
        &mut self,
        py: Python<'_>,
        v: usize,
        name: &str,
        kwargs: Option<&Bound<'_, PyDict>>,
        scope: Scope,
    ) -> PyResult<PyObject> {
        let db = self.db()?;
        let spec = db.params(v, name).map_err(err)?.clone();
        let mut arrays = vec![];
        let mut observations = vec![];
        let mut inputs = vec![];
        for (k, t) in &spec {
            let obj = kwargs
                .ok_or_else(|| err(Error::Missing))?
                .get_item(k)?
                .ok_or_else(|| err(Error::Missing))?;
            if obj.is_none() {
                return Err(err(Error::Null));
            }
            let invalid = || err(Error::Type);
            let val = match t {
                Type::Observation(_) => {
                    observations.push((
                        k,
                        obj.extract::<PyRef<'_, PyObservation>>()
                            .map_err(|_| invalid())?,
                    ));
                    continue;
                }
                Type::State(_) => {
                    let a = obj
                        .downcast::<PyArray1<Complex128>>()
                        .map_err(|_| invalid())?;
                    if !a.getattr("flags")?.getattr("aligned")?.is_truthy()?
                        || !a.getattr("dtype")?.getattr("isnative")?.is_truthy()?
                    {
                        return Err(invalid());
                    }
                    arrays.push((k, a.try_readonly().map_err(|_| invalid())?));
                    continue;
                }
                _ => scalar_value(&obj, t)?,
            };
            inputs.push((k.as_str(), Input::Scalar(val)));
        }
        if kwargs.map_or(0, |kw| kw.len()) != spec.len() {
            return Err(err(Error::Type));
        }
        for (k, o) in &observations {
            inputs.push((k.as_str(), Input::Observation(&o.0)));
        }
        for (k, a) in &arrays {
            inputs.push((
                k.as_str(),
                Input::State(a.as_slice().map_err(|_| err(Error::Type))?),
            ))
        }
        // Keep Python's lock while borrowing array data. Scalar-only calls can
        // overlap on independent reader handles without touching a Python object.
        let output = if arrays.is_empty() && observations.is_empty() {
            py.allow_threads(|| db.scoped(v, scope, name, &inputs))
        } else {
            db.scoped(v, scope, name, &inputs)
        };
        match output.map_err(err)? {
            Output::Unit => Ok(py.None()),
            Output::Id(id) => Ok(id.into_pyobject(py)?.into_any().unbind()),
            Output::Rows(rows) => {
                let list = PyList::empty(py);
                for row in rows {
                    let d = pyrow(py, row)?;
                    list.append(d)?;
                }
                Ok(list.into_any().unbind())
            }
        }
    }
}
#[pymethods]
impl Database {
    fn sample_context(&mut self, id: u64, field: &str, seed: u64) -> PyResult<String> {
        Ok(self
            .db()?
            .sample_context(id, field, seed)
            .map_err(err)?
            .label())
    }
    fn sample_rows(
        &mut self,
        py: Python<'_>,
        query: &str,
        id: u64,
        field: &str,
        shots: usize,
        seed: u64,
    ) -> PyResult<Vec<(String, PyObject)>> {
        self.db()?
            .sample_rows(query, id, field, shots, seed)
            .map_err(err)?
            .into_iter()
            .map(|(ctx, row)| Ok((ctx.label(), pyrow(py, row)?)))
            .collect()
    }
    fn observation_field(&mut self, id: u64, field: &str, scope: &str) -> PyResult<PyObservation> {
        let scope = match scope {
            "" => Scope::Auto,
            "global" => Scope::Global,
            label => Scope::At(Context::basis(label).map_err(err)?),
        };
        Ok(PyObservation(
            self.db()?
                .observation_field(id, field, scope)
                .map_err(err)?
                .clone(),
        ))
    }
    fn inner_product(&mut self, id: u64, other: u64, field: &str) -> PyResult<(f64, f64)> {
        let db = self.db()?;
        let z = quantum::inner_product(
            &db.state(id, field, None).map_err(err)?,
            &db.state(other, field, None).map_err(err)?,
        )
        .map_err(err)?;
        Ok((z.re, z.im))
    }
    fn partial_trace<'py>(
        &mut self,
        py: Python<'py>,
        id: u64,
        field: &str,
        axes: Vec<u8>,
    ) -> PyResult<Bound<'py, PyArray2<Complex128>>> {
        let a = self.db()?.state(id, field, None).map_err(err)?;
        let m = quantum::partial_trace(&a, &axes).map_err(err)?;
        let array = numpy::ndarray::Array2::from_shape_fn(m.shape(), |ij| m[ij]);
        Ok(PyArray2::from_owned_array(py, array))
    }
    fn scalar(&mut self, id: u64, field: &str, name: &str) -> PyResult<f64> {
        let op = match name {
            "norm" => Operation::Norm,
            "shannon" => Operation::Shannon,
            _ => return Err(err(Error::Unsupported)),
        };
        match self.db()?.inspect(id, field, &op).map_err(err)? {
            Value::Float(x) => Ok(x),
            _ => Err(err(Error::Type)),
        }
    }
    fn hermitian(
        &mut self,
        id: u64,
        field: &str,
        m: PyReadonlyArray2<'_, Complex128>,
        variance: bool,
    ) -> PyResult<f64> {
        let a = m.as_array();
        if a.nrows() != a.ncols() {
            return Err(err(Error::Dimension));
        }
        if let Some(values) = a.as_slice() {
            return self
                .db()?
                .hermitian_row_major(id, field, a.nrows(), values, variance)
                .map_err(err);
        }
        let op = Operation::Moment(Observable::Hermitian(matrix(m)?), variance);
        match self.db()?.inspect(id, field, &op).map_err(err)? {
            Value::Float(x) => Ok(x),
            _ => Err(err(Error::Type)),
        }
    }
    fn expectation_hermitian_stream(
        &mut self,
        id: u64,
        field: &str,
        dimension: u64,
        rows: PyReadonlyArray1<'_, u64>,
        cols: PyReadonlyArray1<'_, u64>,
        values: PyReadonlyArray1<'_, Complex128>,
    ) -> PyResult<f64> {
        let (r, c, z) = (rows.as_array(), cols.as_array(), values.as_array());
        if r.len() != z.len() || c.len() != z.len() {
            return Err(err(Error::Dimension));
        }
        let entries = (0..z.len()).map(|i| Ok((r[i], c[i], z[i])));
        self.db()?
            .expectation_hermitian_stream(id, field, dimension, entries)
            .map_err(err)
    }
    fn correlation(&mut self, id: u64, field: &str, a: Terms, b: Terms) -> PyResult<f64> {
        let v = self.db()?.state(id, field, None).map_err(err)?;
        quantum::correlation(&v, &observable(a)?, &observable(b)?).map_err(err)
    }
    fn _reader(&mut self) -> PyResult<Self> {
        Ok(Self(Some(self.db()?.reader().map_err(err)?)))
    }
    fn compact_into(&mut self, destination: std::path::PathBuf) -> PyResult<()> {
        self.db()?.compact_into(destination).map_err(err)
    }
    fn snapshot(&mut self, destination: std::path::PathBuf) -> PyResult<()> {
        self.db()?.snapshot(destination).map_err(err)
    }
    fn begin(&mut self) -> PyResult<()> {
        self.db()?.begin().map_err(err)
    }
    fn commit(&mut self) -> PyResult<()> {
        self.db()?.commit().map_err(err)
    }
    fn rollback(&mut self) -> PyResult<()> {
        self.db()?.rollback().map_err(err)
    }
    fn version(&mut self) -> PyResult<usize> {
        Ok(self.db()?.version())
    }
    fn configure_adaptive(&mut self, policy: &str, budget: usize) -> PyResult<()> {
        let p = match policy {
            "fixed" => coredb::AdaptivePolicy::Fixed,
            "cost" => coredb::AdaptivePolicy::Cost,
            _ => return Err(err(Error::Type)),
        };
        self.db()?.configure_adaptive(p, budget);
        Ok(())
    }
    fn _adaptive(&mut self, py: Python<'_>) -> PyResult<PyObject> {
        let a = self.db()?.adaptive_profile();
        let d = PyDict::new(py);
        d.set_item("policy", format!("{:?}", a.policy))?;
        d.set_item("budget", a.budget)?;
        d.set_item("charged", a.charged)?;
        d.set_item("compute_ns", a.compute_ns)?;
        d.set_item("result_bytes", a.result_bytes)?;
        d.set_item("invalidations", a.invalidations)?;
        d.set_item("reuses", a.reuses)?;
        d.set_item("reasons", &a.reasons)?;
        Ok(d.into_any().unbind())
    }
    fn configure_cache(&mut self, entries: usize, policy: &str, admission: usize) -> PyResult<()> {
        let db = self.db()?;
        db.configure_cache(
            entries,
            match policy {
                "fifo" => Eviction::Fifo,
                "lru" => Eviction::Lru,
                _ => return Err(err(Error::Type)),
            },
        );
        db.admission = admission;
        Ok(())
    }
    fn state_bytes<'py>(
        &mut self,
        py: Python<'py>,
        id: u64,
        field: &str,
        expected: usize,
    ) -> PyResult<Bound<'py, pyo3::types::PyBytes>> {
        let db = self.db()?;
        if db.state_byte_len(id, field).map_err(err)? != expected {
            return Err(PyValueError::new_err("Checkpoint dimensions changed"));
        }
        pyo3::types::PyBytes::new_with(py, expected, |dest| {
            db.copy_state_into(id, field, dest).map_err(err)
        })
    }

    fn memory_budget(&mut self, bytes: usize) -> PyResult<()> {
        self.db()?.memory_budget(bytes);
        Ok(())
    }
    fn block_size(&mut self, n: usize) -> PyResult<()> {
        self.db()?.block_size(n).map_err(err)
    }
    fn policies(&mut self, migration: &str, evolution: &str) -> PyResult<()> {
        let m = match migration {
            "lazy" => Migration::Lazy,
            "immediate" => Migration::Immediate,
            "background" => Migration::Background,
            "manual" => Migration::Manual,
            _ => return Err(err(Error::Type)),
        };
        let e = match evolution {
            "preserve" => Evolution::Preserve,
            "recompute" => Evolution::Recompute,
            "on_write" => Evolution::OnWrite,
            _ => return Err(err(Error::Type)),
        };
        let db = self.db()?;
        db.migration = m;
        db.evolution = e;
        Ok(())
    }
    fn conflict(&mut self, policy: &str, priority: i64) -> PyResult<()> {
        self.db()?.conflict = match policy {
            "strict" => ConflictPolicy::Strict,
            "first" => ConflictPolicy::First,
            "last" => ConflictPolicy::Last,
            "priority" => ConflictPolicy::Priority(priority),
            "merge_max" => ConflictPolicy::MergeMax,
            _ => return Err(err(Error::Type)),
        };
        Ok(())
    }
    fn pending_migrations(&mut self) -> PyResult<usize> {
        Ok(self.db()?.pending_migrations())
    }
    fn _migration_ticket(&mut self, batch: usize) -> PyResult<usize> {
        self.db()?.migration_ticket(batch).map_err(err)
    }
    fn _background_batch(&mut self, version: usize, batch: usize) -> PyResult<usize> {
        self.db()?
            .migrate_background_batch(version, batch)
            .map_err(err)
    }
    fn register_backfill(&mut self, source: &str, values: &Bound<'_, PyDict>) -> PyResult<usize> {
        let schema = coredb::parser::parse(source).map_err(err)?;
        let mut patches = BTreeMap::new();
        for (id, fields) in values.iter() {
            if !id.is_exact_instance_of::<PyInt>() {
                return Err(err(Error::Type));
            }
            let id = id.extract::<u64>().map_err(|_| err(Error::Overflow))?;
            let mut row = coredb::vm::Row::new();
            for (name, obj) in fields
                .downcast::<PyDict>()
                .map_err(|_| err(Error::Type))?
                .iter()
            {
                let key = name.extract::<String>().map_err(|_| err(Error::Type))?;
                let field = schema
                    .fields
                    .get(&key)
                    .ok_or_else(|| err(Error::SchemaChange))?;
                row.insert(key, scalar_value(&obj, &field.ty)?);
            }
            patches.insert(id, row);
        }
        self.db()?.register_backfill(source, &patches).map_err(err)
    }
    fn migrate_batch(&mut self, limit: usize) -> PyResult<usize> {
        self.db()?.migrate_batch(limit).map_err(err)
    }
    fn explain(&mut self, name: &str) -> PyResult<String> {
        self.db()?.explain(name).map_err(err)
    }
    fn retain(&mut self, id: u64, n: usize) -> PyResult<()> {
        self.db()?.retain(id, n).map_err(err)
    }
    #[pyo3(signature=(id,field,after=None,limit=64))]
    fn history_page(
        &mut self,
        id: u64,
        field: &str,
        after: Option<u64>,
        limit: usize,
    ) -> PyResult<Vec<(u64, Option<u64>)>> {
        self.db()?
            .history_page(id, field, after, limit)
            .map_err(err)
    }
    fn history(&mut self, id: u64, field: &str) -> PyResult<Vec<(u64, Option<u64>)>> {
        self.db()?.history(id, field).map_err(err)
    }
    fn branch(&mut self, id: u64, field: &str, v: u64) -> PyResult<u64> {
        self.db()?.branch(id, field, v).map_err(err)
    }
    #[pyo3(signature=(id,field,k,*,lowest=false,min_probability=0.0,mask=0,pattern=0))]
    #[allow(clippy::too_many_arguments)]
    fn top_k(
        &mut self,
        py: Python<'_>,
        id: u64,
        field: &str,
        k: usize,
        lowest: bool,
        min_probability: f64,
        mask: u64,
        pattern: u64,
    ) -> PyResult<PyObject> {
        let result = self
            .db()?
            .top_k(
                id,
                field,
                coredb::Ranking {
                    k,
                    lowest,
                    min_probability,
                    mask,
                    pattern,
                },
            )
            .map_err(err)?;
        let d = PyDict::new(py);
        d.set_item("returned", result.entries.len())?;
        d.set_item("entries", result.entries)?;
        d.set_item("scanned", result.scanned)?;
        d.set_item("represented", result.represented)?;
        d.set_item("omitted", result.omitted)?;
        d.set_item("block_reads", result.reads)?;
        d.set_item("duration_ns", result.duration_ns)?;
        d.set_item("cache_hits", 0)?;
        d.set_item("cache_policy", "bypass")?;
        Ok(d.into())
    }
    #[pyo3(signature=(after=None,limit=64))]
    fn records_page(&mut self, after: Option<u64>, limit: usize) -> PyResult<Vec<u64>> {
        self.db()?.records_page(after, limit).map_err(err)
    }
    #[pyo3(signature=(kind,version,after="",limit=64))]
    fn catalog_page(
        &mut self,
        kind: &str,
        version: usize,
        after: &str,
        limit: usize,
    ) -> PyResult<Vec<(String, String)>> {
        self.db()?
            .catalog_page(kind, version, after, limit)
            .map_err(err)
    }
    fn amplitude(&mut self, id: u64, field: &str, i: u64) -> PyResult<(f64, f64)> {
        let z = self.db()?.amplitude(id, field, i).map_err(err)?;
        Ok((z.re, z.im))
    }
    #[pyo3(signature=(id,field,v=None))]
    fn state<'py>(
        &mut self,
        py: Python<'py>,
        id: u64,
        field: &str,
        v: Option<u64>,
    ) -> PyResult<Bound<'py, PyArray1<Complex128>>> {
        Ok(PyArray1::from_vec(
            py,
            self.db()?.state(id, field, v).map_err(err)?,
        ))
    }
    fn attach_counts(
        &mut self,
        id: u64,
        name: &str,
        bits: u8,
        counts: std::collections::BTreeMap<u64, u64>,
    ) -> PyResult<()> {
        use coredb::representation::*;
        self.db()?
            .attach(
                id,
                name,
                Observation {
                    data: Payload::Counts(bits, counts),
                    truncation: None,
                },
            )
            .map_err(err)
    }
    #[pyo3(signature=(id,name,index,context=""))]
    fn observed_probability(
        &mut self,
        id: u64,
        name: &str,
        index: u64,
        context: &str,
    ) -> PyResult<f64> {
        use coredb::representation::Representation;
        let scope = if context.is_empty() {
            Scope::Auto
        } else {
            Scope::At(Context::basis(context).map_err(err)?)
        };
        self.db()?
            .observation(id, name, scope)
            .map_err(err)?
            .probability(index)
            .map_err(err)
    }
    fn moment(&mut self, id: u64, field: &str, terms: Terms, variance: bool) -> PyResult<f64> {
        let sum = observable(terms)?;
        match self
            .db()?
            .inspect(id, field, &Operation::Moment(sum, variance))
            .map_err(err)?
        {
            Value::Float(x) => Ok(x),
            _ => Err(err(Error::Type)),
        }
    }
    fn fidelity(&mut self, id: u64, other: u64, field: &str) -> PyResult<f64> {
        let db = self.db()?;
        let a = db.state(id, field, None).map_err(err)?;
        let b = db.state(other, field, None).map_err(err)?;
        quantum::fidelity(&a, &b).map_err(err)
    }
    fn entanglement(&mut self, id: u64, field: &str, axes: Vec<u8>) -> PyResult<f64> {
        let a = self.db()?.state(id, field, None).map_err(err)?;
        quantum::entanglement(&a, &axes).map_err(err)
    }
    fn sample(
        &mut self,
        id: u64,
        field: &str,
        axes: Vec<u8>,
        basis: &Bound<'_, PyAny>,
        shots: usize,
        seed: u64,
    ) -> PyResult<Vec<usize>> {
        self.db()?
            .sample(id, field, &axes, parse_basis(basis)?, shots, seed)
            .map_err(err)
    }
    fn measure(
        &mut self,
        query: &str,
        id: u64,
        field: &str,
        axes: Vec<u8>,
        basis: &Bound<'_, PyAny>,
        seed: u64,
    ) -> PyResult<usize> {
        self.db()?
            .measure(query, id, field, &axes, parse_basis(basis)?, seed)
            .map_err(err)
    }
    fn probability(
        &mut self,
        id: u64,
        field: &str,
        axes: Vec<u8>,
        basis: &Bound<'_, PyAny>,
        result: usize,
    ) -> PyResult<f64> {
        match self
            .db()?
            .inspect(
                id,
                field,
                &Operation::Marginal(axes, parse_basis(basis)?, result),
            )
            .map_err(err)?
        {
            Value::Prob(x) => Ok(x),
            _ => Err(err(Error::Type)),
        }
    }
    fn outcome(&mut self, id: u64, field: &str) -> PyResult<Option<u64>> {
        Ok(self.db()?.outcome(id, field))
    }
    fn existence_probability(&mut self, id: u64, state: &str) -> PyResult<f64> {
        self.db()?.existence_probability(id, state).map_err(err)
    }
    fn distribution(
        &mut self,
        py: Python<'_>,
        query: &str,
        id: u64,
        state: &str,
        field: &str,
    ) -> PyResult<PyObject> {
        let out = PyDict::new(py);
        for (x, p) in self
            .db()?
            .distribution(query, id, state, field)
            .map_err(err)?
        {
            match x {
                Value::Int(i) => out.set_item(i, p)?,
                Value::Bool(b) => out.set_item(b, p)?,
                Value::Rid(i) => out.set_item(i, p)?,
                Value::Prob(x) | Value::Float(x) => out.set_item(x, p)?,
                _ => return Err(err(Error::Type)),
            }
        }
        Ok(out.into_any().unbind())
    }
    fn all_values(
        &mut self,
        q: &str,
        id: u64,
        state: &str,
        field: &str,
    ) -> PyResult<std::collections::BTreeMap<i64, f64>> {
        self.db()?.all_values(q, id, state, field).map_err(err)
    }
    fn expected_value(&mut self, q: &str, id: u64, state: &str, field: &str) -> PyResult<f64> {
        self.db()?.expected_value(q, id, state, field).map_err(err)
    }
    fn sample_values(
        &mut self,
        q: &str,
        id: u64,
        state: &str,
        field: &str,
        shots: usize,
        seed: u64,
    ) -> PyResult<Vec<i64>> {
        self.db()?
            .sample_rows(q, id, state, shots, seed)
            .map_err(err)?
            .iter()
            .map(|(_, row)| match row.get(field) {
                Some(Value::Int(n)) => Ok(*n),
                _ => Err(err(Error::Type)),
            })
            .collect()
    }
    #[pyo3(signature=(v,scope,name,/,**kwargs))]
    fn scoped(
        &mut self,
        py: Python<'_>,
        v: usize,
        scope: &str,
        name: &str,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<PyObject> {
        let s = match scope {
            "" => Scope::Auto,
            "global" => Scope::Global,
            label => Scope::At(Context::basis(label).map_err(err)?),
        };
        self.run(py, v, name, kwargs, s)
    }
    #[staticmethod]
    #[pyo3(signature=(path,observation_limit=268435456))]
    fn open(path: std::path::PathBuf, observation_limit: usize) -> PyResult<Self> {
        Ok(Self(Some(
            Db::open_with_observation_limit(path, observation_limit).map_err(err)?,
        )))
    }
    fn close(&mut self) {
        self.0.take();
    }
    fn register_file(&mut self, path: std::path::PathBuf) -> PyResult<usize> {
        self.db()?.register_file(path).map_err(err)
    }
    fn register(&mut self, source: &str) -> PyResult<usize> {
        self.db()?.register(source).map_err(err)
    }
    fn reference_mode(&mut self, enabled: bool) -> PyResult<()> {
        self.db()?.mode = if enabled {
            coredb::vm::Mode::Reference
        } else {
            coredb::vm::Mode::Vm
        };
        Ok(())
    }
    fn force_scan(&mut self, on: bool) -> PyResult<()> {
        self.db()?.scan = on;
        Ok(())
    }
    fn _devices(&self) -> BTreeMap<String, (u64, u64)> {
        coredb::telemetry::devices()
            .into_iter()
            .map(|(k, t)| (k, (t.read_bytes, t.write_bytes)))
            .collect()
    }
    fn stats(&mut self, py: Python<'_>) -> PyResult<PyObject> {
        let s = self.db()?.stats();
        let d = PyDict::new(py);
        d.set_item("observation_charge", s.observation_charge)?;
        d.set_item("state_reads", s.state_reads)?;
        d.set_item("expressions_reused", s.expressions_reused)?;
        d.set_item("wal_bytes", s.wal_bytes)?;
        d.set_item("index_bytes", s.index_bytes)?;
        d.set_item("bytes_read", s.bytes_read)?;
        d.set_item("coalesced", s.coalesced)?;
        d.set_item("cache_hits", s.cache_hits)?;
        d.set_item("cache_misses", s.cache_misses)?;
        d.set_item("cache_entries", s.cache_entries)?;
        d.set_item("evictions", s.evictions)?;
        let db = self.db()?;
        d.set_item("last_allocations", db.last_allocations.map(|s| s.calls))?;
        d.set_item("last_allocated_bytes", db.last_allocations.map(|s| s.bytes))?;
        d.set_item("adaptive_hits", db.adaptive_hits)?;
        d.set_item("bitmap_hits", db.bitmap_hits)?;
        d.set_item("range_hits", db.range_hits)?;
        d.set_item("conditions_evaluated", db.evaluated)?;
        d.set_item("conditions_skipped", db.skipped)?;
        d.set_item("candidates", s.candidates)?;
        Ok(d.into_any().unbind())
    }
    #[pyo3(signature=(name,/,**kwargs))]
    fn execute(
        &mut self,
        py: Python<'_>,
        name: &str,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<PyObject> {
        let v = self.db()?.version();
        self.run(py, v, name, kwargs, Scope::Auto)
    }
    #[pyo3(signature=(version,name,/,**kwargs))]
    fn execute_version(
        &mut self,
        py: Python<'_>,
        version: usize,
        name: &str,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<PyObject> {
        self.run(py, version, name, kwargs, Scope::Auto)
    }
}
type Terms = Vec<(f64, Vec<(u8, String)>)>;
fn observable(terms: Terms) -> PyResult<Observable> {
    let mut sum = vec![];
    for (weight, ops) in terms {
        let mut parsed = vec![];
        for (q, p) in ops {
            parsed.push((
                q,
                match p.as_str() {
                    "I" => Pauli::I,
                    "X" => Pauli::X,
                    "Y" => Pauli::Y,
                    "Z" => Pauli::Z,
                    _ => return Err(err(Error::Type)),
                },
            ))
        }
        sum.push((weight, parsed));
    }
    Ok(Observable::Sum(sum))
}
fn parse_basis(b: &Bound<'_, PyAny>) -> PyResult<Basis> {
    if let Ok(m) = b.extract::<PyReadonlyArray2<'_, Complex128>>() {
        let m = m.as_array();
        if m.dim() != (2, 2) {
            return Err(err(Error::InvalidBasis));
        }
        let basis = Basis::Custom([[m[(0, 0)], m[(1, 0)]], [m[(0, 1)], m[(1, 1)]]]);
        basis.columns().map_err(err)?;
        return Ok(basis);
    }
    match b
        .extract::<String>()
        .map_err(|_| err(Error::InvalidBasis))?
        .as_str()
    {
        "X" => Ok(Basis::X),
        "Y" => Ok(Basis::Y),
        "Z" => Ok(Basis::Z),
        _ => Err(err(Error::InvalidBasis)),
    }
}
#[pymodule]
fn _yalqun(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_class::<Database>()?;
    m.add_class::<PyObservation>()?;
    Ok(())
}
