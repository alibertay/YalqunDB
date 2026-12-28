use super::{dense::*, vm::*, *};
use fs2::FileExt;
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};
#[path = "compaction.rs"]
mod compaction;
#[cfg(test)]
#[path = "recovery_tests.rs"]
mod faults;
#[path = "flights.rs"]
mod flights;
#[path = "format.rs"]
mod format;
#[path = "stream.rs"]
pub(crate) mod stream;
fn persist_frame(wal: &mut File, frame: &[u8], durable: bool) -> std::io::Result<()> {
    #[cfg(test)]
    let wal = &mut faults::FaultWriter(wal, false);
    wal.write_all(frame)?;
    if durable {
        #[cfg(test)]
        faults::sync_point()?;
        wal.sync_all()?;
        #[cfg(test)]
        faults::hit("synced");
    }
    Ok(())
}
const INDIRECT: u64 = 1 << 63;
const PER_BLOCK: usize = 256;
const MAX_FRAME: usize = 16 << 20;
#[derive(Serialize, Deserialize, Debug, Clone)]
pub(crate) enum Delta {
    Payload(u64, representation::Observation),
    Observation(Rid, String, representation::Observation),
    Origin(u64),
    Seal,
    Relocate(u64, u64),
    Layout(usize),
    Catalog(String, Migration, Evolution),
    Register(String),
    Batch(Vec<Delta>),
    Patch(Rid, Row),
}
#[derive(Default)]
pub(crate) struct Image {
    addresses: Addresses,
    unsealed: bool,
    pub charge: usize,
    pub size: Option<usize>,
    pub observations: ObservationMap,
    pub payloads: Payloads,
    pub rows: BTreeMap<Rid, Row>,
    pub sources: Vec<(String, Migration, Evolution)>,
}
impl Image {
    pub fn apply(&mut self, d: Delta) {
        match d {
            Delta::Payload(token, data) => {
                self.charge = self.charge.saturating_add(data.memory_charge());
                self.payloads.insert(token, std::sync::Arc::new(data));
            }
            Delta::Observation(id, name, data) => {
                self.charge = self.charge.saturating_add(data.memory_charge());
                self.observations
                    .insert((id, name), std::sync::Arc::new(data));
            }
            Delta::Origin(n) => {
                self.addresses.origin = n;
                self.unsealed = true;
            }
            Delta::Seal => self.unsealed = false,
            Delta::Relocate(k, v) => {
                self.addresses.relocated.insert(k, v);
            }
            Delta::Layout(n) => self.size = Some(n),
            Delta::Batch(ds) => {
                for d in ds {
                    self.apply(d)
                }
            }
            Delta::Register(s) => self.sources.push((s, Migration::Lazy, Evolution::Preserve)),
            Delta::Catalog(s, m, e) => self.sources.push((s, m, e)),
            Delta::Patch(id, data) => self.rows.entry(id).or_default().extend(data),
        }
    }
}
pub(crate) fn reclaim(
    rows: &BTreeMap<Rid, Row>,
    observations: &mut ObservationMap,
    payloads: &mut Payloads,
) -> usize {
    let tokens: std::collections::BTreeSet<_> = rows
        .values()
        .filter(|r| !r.contains_key("#deleted"))
        .flat_map(|r| r.values())
        .filter_map(|v| {
            if let Value::Observed { token, .. } = v {
                Some(*token)
            } else {
                None
            }
        })
        .collect();
    observations.retain(|(id, _), _| rows.get(id).is_some_and(|r| !r.contains_key("#deleted")));
    payloads.retain(|t, _| tokens.contains(t));
    observations
        .values()
        .chain(payloads.values())
        .fold(0usize, |s, v| s.saturating_add(v.memory_charge()))
}
type Payloads = BTreeMap<u64, std::sync::Arc<representation::Observation>>;
#[derive(Default, Clone)]
struct Addresses {
    // Pre-compaction version IDs remain public. New versions begin above every
    // prior logical address, including discarded/rolled-back segment bytes.
    origin: u64,
    relocated: BTreeMap<u64, u64>,
}
impl Addresses {
    fn resolve(&self, id: u64) -> Result<u64> {
        if let Some(&p) = self.relocated.get(&id) {
            return Ok(p);
        }
        Ok((id & INDIRECT)
            | (id & !INDIRECT)
                .checked_sub(self.origin)
                .ok_or(Error::Corrupt)?)
    }
    fn allocate(&self, physical: u64) -> Result<u64> {
        self.origin
            .checked_add(physical)
            .filter(|v| *v < INDIRECT)
            .ok_or(Error::Overflow)
    }
}
pub(crate) struct Store {
    flights: std::sync::Arc<flights::Flights>,
    pub coalesced: u64,
    pub readonly: bool,
    pub charge: usize,
    pub observation_limit: usize,
    path: std::path::PathBuf,
    addresses: Addresses,
    pub payloads: Payloads,
    segment: File,
    pub size: usize,
    pub cache: lru::LruCache<(u64, u8, u64), f64>,
    pub math_cache: lru::LruCache<(u64, u8, String), Value>,
    pub capacity: usize,
    pub policy: Eviction,
    pub reused: u64,
    pub evaluated: u64,
    pub skipped: u64,
    pub adaptive_hits: u64,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub bytes: u64,
    pub budget: usize,
    magic: [u8; 4],
    wal: File,
    pub reads: u64,
    pub wal_bytes: u64,
    uncertain: bool,
    pub pending: Option<Vec<Delta>>,
}
fn file(p: &Path) -> Result<File> {
    Ok(OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(p)?)
}
impl Store {
    pub fn open(path: &Path) -> Result<(Self, Image)> {
        Self::open_limited(path, usize::MAX)
    }
    pub fn open_limited(path: &Path, limit: usize) -> Result<(Self, Image)> {
        std::fs::create_dir_all(path)?;
        let contract = format::inspect(path)?;
        let mut wal = file(&path.join("delta.wal"))?;
        wal.try_lock_exclusive().map_err(|_| Error::Busy)?;
        let segment = file(&path.join("state.seg"))?;
        // Another creator may have published the manifest before we acquired the lock.
        let locked_contract = format::inspect(path)?;
        if contract.is_some() && locked_contract != contract {
            return Err(Error::Conflict);
        }
        let contract = contract.or(locked_contract.filter(|m| *m == format::CURRENT));
        let magic = if let Some(m) = contract {
            m
        } else {
            if wal.metadata()?.len() != 0 || segment.metadata()?.len() != 0 {
                return Err(Error::Conflict);
            }
            wal.sync_all()?;
            segment.sync_all()?;
            format::publish(path)?;
            format::CURRENT
        };
        let mut image = Image::default();
        let len = wal.metadata()?.len();
        let mut pos = 0;
        while len - pos >= 12 {
            let mut header = [0; 12];
            wal.read_exact(&mut header)?;
            if header[..4] != magic {
                return Err(Error::Corrupt);
            }
            let size = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
            if size > MAX_FRAME || crc32fast::hash(&header[..8]).to_le_bytes() != header[8..] {
                return Err(Error::Corrupt);
            }
            if len - pos < 16 + size as u64 {
                break;
            }
            let mut bytes = vec![0; size];
            wal.read_exact(&mut bytes)?;
            let mut crc = [0; 4];
            wal.read_exact(&mut crc)?;
            if crc32fast::hash(&bytes) != u32::from_le_bytes(crc) {
                return Err(Error::Corrupt);
            }
            let frame = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
            let standalone = matches!(frame, Delta::Payload(..));
            image.apply(frame);
            if image.charge > limit {
                // In compact images a standalone payload may precede its row.
                if standalone {
                    return Err(Error::Budget);
                }
                image.charge = reclaim(&image.rows, &mut image.observations, &mut image.payloads);
                if image.charge > limit {
                    return Err(Error::Budget);
                }
            }
            pos += 16 + size as u64;
        }
        if image.unsealed {
            return Err(Error::Corrupt);
        }
        if len > pos && len - pos < 12 {
            wal.seek(SeekFrom::Start(pos))?;
            let mut tail = [0u8; 12];
            let n = (len - pos) as usize;
            wal.read_exact(&mut tail[..n])?;
            let prefix = n.min(4);
            if tail[..prefix] != magic[..prefix] {
                return Err(Error::Corrupt);
            }
            // Missing high bytes have a minimum possible value of zero.
            let size = u32::from_le_bytes(tail[4..8].try_into().unwrap()) as usize;
            if size > MAX_FRAME
                || (n > 8 && tail[8..n] != crc32fast::hash(&tail[..8]).to_le_bytes()[..n - 8])
            {
                return Err(Error::Corrupt);
            }
        }
        let size = image.size.unwrap_or(PER_BLOCK);
        if !size.is_power_of_two()
            || size > 65536
            || image.addresses.origin >= INDIRECT
            || image
                .addresses
                .relocated
                .keys()
                .any(|id| id & !INDIRECT >= image.addresses.origin)
        {
            return Err(Error::Corrupt);
        }
        if image.charge > 0 {
            image.charge = reclaim(&image.rows, &mut image.observations, &mut image.payloads);
        }
        for data in image.observations.values().chain(image.payloads.values()) {
            use representation::Representation;
            data.validate().map_err(|_| Error::Corrupt)?;
        }
        let end = segment.metadata()?.len();
        for row in image.rows.values() {
            if row.contains_key("#deleted") {
                continue;
            }
            for v in row.values() {
                if let Value::Observed { token, bits } = v {
                    if image
                        .payloads
                        .get(token)
                        .is_none_or(|p| p.bits() != Ok(*bits))
                    {
                        return Err(Error::Corrupt);
                    }
                }
                if let Value::Block { offset, bits } = v {
                    let offset = image.addresses.resolve(*offset)?;
                    if !(1..=40).contains(bits)
                        || (offset & !INDIRECT)
                            .checked_add(if offset & INDIRECT == 0 {
                                (1u64 << bits) * 16 + 4 * (1u64 << bits).div_ceil(size as u64)
                            } else {
                                12 * (1u64 << bits).div_ceil(size as u64)
                            })
                            .is_none_or(|n| n > end)
                    {
                        return Err(Error::Corrupt);
                    }
                }
            }
        }
        if len != pos {
            wal.set_len(pos)?;
            wal.sync_all()?;
        }
        wal.seek(SeekFrom::Start(pos))?;
        let mut store = Self::new(path.canonicalize()?, segment, wal, pos, size, &mut image);
        store.magic = magic;
        store.observation_limit = limit;
        Ok((store, image))
    }
    fn new(
        path: std::path::PathBuf,
        segment: File,
        wal: File,
        pos: u64,
        size: usize,
        image: &mut Image,
    ) -> Self {
        Self {
            path,
            segment,
            size,
            payloads: std::mem::take(&mut image.payloads),
            addresses: std::mem::take(&mut image.addresses),
            magic: format::CURRENT,
            flights: Default::default(),
            coalesced: 0,
            readonly: false,
            charge: image.charge,
            observation_limit: usize::MAX,
            cache: lru::LruCache::unbounded(),
            math_cache: lru::LruCache::unbounded(),
            capacity: 4096,
            policy: Eviction::Lru,
            reused: 0,
            evaluated: 0,
            skipped: 0,
            adaptive_hits: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
            bytes: 0,
            budget: 256 << 20,
            wal,
            reads: 0,
            wal_bytes: pos,
            uncertain: false,
            pending: None,
        }
    }
    pub fn reader(&self) -> Result<Self> {
        self.ready()?;
        if self.pending.is_some() {
            return Err(Error::Conflict);
        }
        let mut image = Image {
            payloads: self.payloads.clone(),
            addresses: self.addresses.clone(),
            ..Image::default()
        };
        // Separate segment cursors allow concurrent seeks while the writer appends.
        let mut reader = Self::new(
            self.path.clone(),
            File::open(self.path.join("state.seg"))?,
            self.wal.try_clone()?,
            self.wal_bytes,
            self.size,
            &mut image,
        );
        reader.magic = self.magic;
        reader.flights = self.flights.clone();
        reader.readonly = true;
        reader.observation_limit = self.observation_limit;
        reader.charge = self.charge;
        reader.policy = self.policy;
        reader.capacity = self.capacity;
        reader.budget = self.budget;
        Ok(reader)
    }
    fn writable(&self) -> Result<()> {
        self.ready()?;
        if self.readonly {
            return Err(Error::ForbiddenWrite);
        }
        Ok(())
    }
    /// Exclusive backup. Publish the complete directory only once both files are durable.
    pub fn snapshot(&mut self, dest: &Path) -> Result<()> {
        self.writable()?;
        if self.pending.is_some() || dest.exists() {
            return Err(Error::Conflict);
        }
        let parent = dest.parent().ok_or(Error::Type)?;
        let temp = tempfile::Builder::new()
            .prefix(".yalqun-")
            .suffix(".partial")
            .tempdir_in(if parent.as_os_str().is_empty() {
                Path::new(".")
            } else {
                parent
            })?;
        let staging = temp.path();
        for (name, source) in [
            ("state.seg", &mut self.segment),
            ("delta.wal", &mut self.wal),
        ] {
            let mut target = File::create_new(staging.join(name))?;
            let saved = source.stream_position()?;
            source.rewind()?;
            let copied = std::io::copy(source, &mut target);
            if source.seek(SeekFrom::Start(saved)).is_err() {
                self.uncertain = true;
                return Err(Error::CommitUnknown);
            }
            copied?;
            target.sync_all()?;
        }
        if dest.exists() {
            return Err(Error::Conflict);
        }
        if self.magic == format::CURRENT {
            format::publish(staging)?
        }
        format::sync_dir(staging)?;
        #[cfg(test)]
        faults::hit("snapshot_ready");
        format::publish_path(staging, dest)?;
        let _ = temp.into_path();
        #[cfg(test)]
        faults::hit("snapshot_published");
        format::sync_dir(parent)
    }
    pub fn ready(&self) -> Result<()> {
        if self.uncertain {
            Err(Error::CommitUnknown)
        } else {
            Ok(())
        }
    }
    pub fn commit(&mut self, d: &Delta) -> Result<()> {
        self.writable()?;
        if let Some(ds) = &mut self.pending {
            ds.push(d.clone());
            return Ok(());
        }
        self.write_frame(d, true)
    }
    fn write_frame(&mut self, d: &Delta, durable: bool) -> Result<()> {
        let mut data = format::Payload::default();
        serde_json::to_writer(&mut data, d).map_err(|e| {
            if e.is_io() {
                Error::Overflow
            } else {
                Error::Type
            }
        })?;
        let data = data.0;
        let mut frame = self.magic.to_vec();
        frame.extend((data.len() as u32).to_le_bytes());
        frame.extend(crc32fast::hash(&frame).to_le_bytes());
        frame.extend(&data);
        frame.extend(crc32fast::hash(&data).to_le_bytes());
        self.uncertain = true;
        persist_frame(&mut self.wal, &frame, durable).map_err(|_| Error::CommitUnknown)?;
        self.wal_bytes += frame.len() as u64;
        self.uncertain = false;
        Ok(())
    }
    // INDIRECT versions address immutable physical chunks directly, never other maps.
    fn address(&mut self, offset: u64, block: u64) -> Result<u64> {
        let offset = self.addresses.resolve(offset)?;
        if offset & INDIRECT == 0 {
            return offset
                .checked_add(block * (self.size as u64 * 16 + 4))
                .ok_or(Error::Corrupt);
        }
        let map = offset & !INDIRECT;
        let mut ptr = [0; 12];
        self.segment.seek(SeekFrom::Start(map + 12 * block))?;
        self.segment.read_exact(&mut ptr)?;
        self.bytes += 12;
        let pos = u64::from_le_bytes(ptr[..8].try_into().unwrap());
        if crc32fast::hash(&ptr[..8]).to_le_bytes() != ptr[8..] || pos >= map {
            return Err(Error::Corrupt);
        }
        Ok(pos)
    }
    pub fn append_version(&mut self, old: u64, v: &[Complex128], bits: u8) -> Result<Value> {
        self.writable()?;
        validate(v, bits)?;
        if v.len() <= self.size {
            return self.append(v, bits);
        }
        let blocks = v.len().div_ceil(self.size);
        if blocks * 12 + self.size * 32 + 8 > self.budget {
            return Err(Error::Budget);
        }
        let mut ptrs = Vec::with_capacity(blocks * 12);
        for (j, chunk) in v.chunks(self.size).enumerate() {
            let prior = self.block(old, bits, (j * self.size) as u64)?;
            let mut data = Vec::with_capacity(chunk.len() * 16 + 4);
            for z in chunk {
                data.extend(z.re.to_le_bytes());
                data.extend(z.im.to_le_bytes());
            }
            let pos = if prior == data {
                self.address(old, j as u64)?
            } else {
                let pos = self.segment.seek(SeekFrom::End(0))?;
                data.extend(crc32fast::hash(&data).to_le_bytes());
                self.segment.write_all(&data)?;
                pos
            };
            let bytes = pos.to_le_bytes();
            ptrs.extend(bytes);
            ptrs.extend(crc32fast::hash(&bytes).to_le_bytes());
        }
        let map = self.segment.seek(SeekFrom::End(0))?;
        self.segment.write_all(&ptrs)?;
        self.segment.sync_all()?;
        #[cfg(test)]
        faults::hit("segment_synced");
        Ok(Value::Block {
            offset: self.addresses.allocate(map)? | INDIRECT,
            bits,
        })
    }
    // Persist immutable blocks first. Only a durable WAL frame publishes their offsets.
    pub fn append(&mut self, v: &[Complex128], bits: u8) -> Result<Value> {
        self.writable()?;
        validate(v, bits)?;
        let offset = self.segment.seek(SeekFrom::End(0))?;
        let len = v.len().min(self.size) * 16 + 4;
        if len > self.budget {
            return Err(Error::Budget);
        }
        let mut data = Vec::with_capacity(len);
        for chunk in v.chunks(self.size) {
            data.clear();
            for z in chunk {
                data.extend(z.re.to_le_bytes());
                data.extend(z.im.to_le_bytes());
            }
            data.extend(crc32fast::hash(&data).to_le_bytes());
            self.segment.write_all(&data)?;
        }
        self.segment.sync_all()?;
        #[cfg(test)]
        faults::hit("segment_synced");
        Ok(Value::Block {
            offset: self.addresses.allocate(offset)?,
            bits,
        })
    }
}
impl Reader for Store {
    fn observed(&mut self, token: u64, i: u64) -> Result<f64> {
        let bits = self.payloads.get(&token).ok_or(Error::Corrupt)?.bits()?;
        let key = (token, bits, format!("observation:Z:{i}"));
        if let Some(Value::Prob(p)) = self.cached_math(&key) {
            return Ok(p);
        }
        use representation::Representation;
        let p = self
            .payloads
            .get(&token)
            .ok_or(Error::Corrupt)?
            .probability(i)?;
        self.retain_math(key, Value::Prob(p));
        Ok(p)
    }
    fn probability(&mut self, o: u64, b: u8, i: u64) -> Result<f64> {
        self.point(o, b, i)
    }
    fn math(&mut self, state: Value, op: &quantum::Operation) -> Result<Value> {
        if let Value::Observed { token, bits } = state {
            if let quantum::Operation::Marginal(axes, quantum::Basis::Z, n) = op {
                if axes.iter().copied().eq(0..bits) {
                    return self.observed(token, *n as u64).map(Value::Prob);
                }
            }
            if matches!(
                op,
                quantum::Operation::Moment(..) | quantum::Operation::Norm
            ) {
                return Err(Error::Unsupported);
            }
            let k = (token, bits, format!("observation:{op:?}"));
            if let Some(v) = self.cached_math(&k) {
                return Ok(v);
            }
            let result = self
                .payloads
                .get(&token)
                .ok_or(Error::Corrupt)?
                .evaluate(op, self.budget)?;
            self.retain_math(k, result);
            return Ok(result);
        }
        let Value::Block { offset, bits } = state else {
            return Err(Error::Type);
        };
        if matches!(
            op,
            quantum::Operation::Moment(quantum::Observable::Hermitian(_), _)
        ) {
            return self.compute(state, op);
        }
        if let quantum::Operation::Marginal(axes, quantum::Basis::Z, n) = op {
            if axes.iter().copied().eq(0..bits) {
                return self.probability(offset, bits, *n as u64).map(Value::Prob);
            }
        }
        let k = (offset, bits, format!("{op:?}"));
        if let Some(v) = self.cached_math(&k) {
            return Ok(v);
        }
        let result = if self.shareable() && k.2.len() <= 4096 {
            self.shared((offset, bits, self.budget, k.2.clone()), |s| {
                s.compute(state, op)
            })?
        } else {
            self.compute(state, op)?
        };
        self.retain_math(k, result);
        Ok(result)
    }
}
impl Store {
    fn cached_math(&mut self, k: &(u64, u8, String)) -> Option<Value> {
        let result = if self.policy == Eviction::Lru {
            self.math_cache.get(k)
        } else {
            self.math_cache.peek(k)
        }
        .copied();
        if result.is_some() {
            self.hits += 1;
        } else {
            self.misses += 1;
        }
        result
    }
    fn retain_math(&mut self, k: (u64, u8, String), result: Value) {
        if self.capacity != 0 && k.2.len() <= 4096 {
            if self.math_cache.len() + self.cache.len() >= self.capacity {
                if self.math_cache.pop_lru().is_none() {
                    self.cache.pop_lru();
                }
                self.evictions += 1;
            }
            self.math_cache.put(k, result);
        }
    }
    fn compute(&mut self, state: Value, op: &quantum::Operation) -> Result<Value> {
        if let (
            Value::Block { offset, bits },
            quantum::Operation::Norm | quantum::Operation::Shannon,
        ) = (state, op)
        {
            let mut total = 0.;
            for i in (0..1u64 << bits).step_by(self.size) {
                for z in self.block(offset, bits, i)?.chunks_exact(16).map(decode) {
                    let p = z.norm_sqr();
                    total += if matches!(op, quantum::Operation::Norm) {
                        p
                    } else if p > 0. {
                        -p * p.log2()
                    } else {
                        0.
                    }
                }
            }
            return Ok(Value::Float(if matches!(op, quantum::Operation::Norm) {
                total.sqrt()
            } else {
                total
            }));
        }
        if let (
            Value::Block { offset, bits },
            quantum::Operation::Marginal(axes, quantum::Basis::Z, result),
        ) = (state, op)
        {
            let mask = quantum::check_axes(1 << bits, axes)?;
            if *result >= 1 << axes.len() {
                return Err(Error::Dimension);
            }
            let mut target = 0usize;
            for (j, q) in axes.iter().enumerate() {
                target |= ((result >> j) & 1) << q;
            }
            let block_mask = mask & !(self.size - 1);
            let mut sum = 0.;
            let mut correction = 0.;
            for start in (0..1usize << bits).step_by(self.size) {
                if start & block_mask != target & block_mask {
                    continue;
                }
                let bytes = self.block(offset, bits, start as u64)?;
                for (j, z) in bytes.chunks_exact(16).enumerate() {
                    if (start + j) & mask == target {
                        let term = decode(z).norm_sqr() - correction;
                        let next = sum + term;
                        correction = (next - sum) - term;
                        sum = next;
                    }
                }
            }
            return Ok(Value::Prob(sum.min(1.)));
        }
        if let Value::Block { offset, bits } = state {
            match op {
                quantum::Operation::Marginal(axes, basis, result) if axes.len() == 1 => {
                    return self.single_axis(offset, bits, axes[0], *basis, *result)
                }
                quantum::Operation::Marginal(axes, basis, result) => {
                    return self.projection(offset, bits, axes, *basis, *result)
                }
                quantum::Operation::Moment(quantum::Observable::Hermitian(m), variance) => {
                    if !m.is_square() {
                        return Err(Error::Dimension);
                    }
                    return self
                        .dense_moment(state, m.nrows(), *variance, |i, j| m[(i, j)])
                        .map(Value::Float);
                }
                quantum::Operation::Moment(quantum::Observable::Sum(terms), true) => {
                    return self.pauli_variance(offset, bits, terms)
                }
                quantum::Operation::Moment(quantum::Observable::Sum(terms), false) => {
                    return self.pauli_sum(offset, bits, terms)
                }
                _ => {}
            }
        }
        op.evaluate(&self.vector(state)?)
    }
}
impl Store {
    fn shareable(&self) -> bool {
        self.capacity != 0 && std::sync::Arc::strong_count(&self.flights) > 1
    }
    fn shared(
        &mut self,
        key: flights::Key,
        run: impl FnOnce(&mut Self) -> Result<Value>,
    ) -> Result<Value> {
        let group = self.flights.clone();
        let (v, shared) = group.run(key, self.capacity.min(1024), || run(self))?;
        if shared {
            self.coalesced += 1;
        }
        Ok(v)
    }
    fn point(&mut self, offset: u64, bits: u8, index: u64) -> Result<f64> {
        let k = (offset, bits, index);
        if let Some(&v) = if self.policy == Eviction::Lru {
            self.cache.get(&k)
        } else {
            self.cache.peek(&k)
        } {
            self.hits += 1;
            return Ok(v);
        }
        self.misses += 1;
        let v = if self.shareable() {
            let Value::Prob(p) = self
                .shared((offset, bits, self.budget, format!("point-{index}")), |s| {
                    probability(s.amplitude(offset, bits, index)?).map(Value::Prob)
                })?
            else {
                return Err(Error::Type);
            };
            p
        } else {
            probability(self.amplitude(offset, bits, index)?)?
        };
        if self.capacity > 0 {
            if self.cache.len() + self.math_cache.len() >= self.capacity {
                if self.cache.pop_lru().is_none() {
                    self.math_cache.pop_lru();
                }
                self.evictions += 1;
            }
            self.cache.put(k, v);
        }
        Ok(v)
    }
}
impl Store {
    pub fn vector(&mut self, state: Value) -> Result<Vec<Complex128>> {
        let Value::Block { offset, bits } = state else {
            return Err(Error::Type);
        };
        let n = 1usize << bits;
        if n > self.budget / 64 {
            return Err(Error::Budget);
        }
        let mut v = Vec::with_capacity(n);
        for i in (0..n).step_by(self.size) {
            let b = self.block(offset, bits, i as u64)?;
            v.extend(b.chunks_exact(16).map(decode));
        }
        Ok(v)
    }
    pub fn amplitude(&mut self, offset: u64, bits: u8, index: u64) -> Result<Complex128> {
        let b = self.block(offset, bits, index)?;
        Ok(decode(&b[index as usize % self.size * 16..]))
    }
    pub(crate) fn transfer_len(&self, bits: u8) -> Result<usize> {
        let len = 1usize
            .checked_shl(bits.into())
            .and_then(|n| n.checked_mul(16))
            .ok_or(Error::Budget)?;
        let scratch = len.min(self.size * 16) + 4;
        if len > self.budget.saturating_sub(scratch) {
            return Err(Error::Budget);
        }
        Ok(len)
    }

    pub(crate) fn copy_blocks(&mut self, offset: u64, bits: u8, dest: &mut [u8]) -> Result<()> {
        if self.transfer_len(bits)? != dest.len() {
            return Err(Error::Dimension);
        }
        for (i, chunk) in dest.chunks_mut(self.size * 16).enumerate() {
            chunk.copy_from_slice(&self.block(offset, bits, i as u64 * self.size as u64)?);
        }
        Ok(())
    }

    fn block(&mut self, offset: u64, bits: u8, index: u64) -> Result<Vec<u8>> {
        let n = 1u64 << bits;
        if index >= n {
            return Err(Error::Dimension);
        }
        let pos = self.address(offset, index / self.size as u64)?;
        self.segment.seek(SeekFrom::Start(pos))?;
        let len = n.min(self.size as u64) as usize * 16;
        if len + 4 > self.budget {
            return Err(Error::Budget);
        }
        let mut block = vec![0; len + 4];
        self.segment.read_exact(&mut block[..len + 4])?;
        self.reads += 1;
        self.bytes += (len + 4) as u64;
        if crc32fast::hash(&block[..len]).to_le_bytes() != block[len..len + 4] {
            return Err(Error::Corrupt);
        }
        block.truncate(len);
        Ok(block)
    }
}
fn decode(b: &[u8]) -> Complex128 {
    let f = |i: usize| f64::from_le_bytes(b[i..i + 8].try_into().unwrap());
    Complex128::new(f(0), f(8))
}
#[test]
fn recovery() -> Result<()> {
    let _guard = faults::RECOVERY_TEST.lock().unwrap();
    let dir = tempfile::tempdir()?;
    let p = dir.path();
    let (mut store, _) = Store::open(p)?;
    assert!(matches!(Store::open(p), Err(Error::Busy)));
    let mut v = vec![0.0.into(); 1024];
    v[799] = 1.0.into();
    let block = store.append(&v, 10)?;
    assert_eq!(store.probability(0, 10, 799)?, 1.);
    assert_eq!(store.reads, 1);
    store.commit(&Delta::Patch(72, Row::from([("state".into(), block)])))?;
    let good = store.wal_bytes;
    store.commit(&Delta::Patch(73, Row::new()))?;
    store.wal.set_len(store.wal_bytes - 2)?;
    drop(store);
    let (mut store, image) = Store::open(p)?;
    assert_eq!(image.rows[&72]["state"], block);
    assert!(!image.rows.contains_key(&73));
    assert_eq!(store.wal_bytes, good);
    store.commit(&Delta::Patch(74, Row::new()))?;
    drop(store);
    assert!(Store::open(p)?.1.rows.contains_key(&74));
    Ok(())
}
