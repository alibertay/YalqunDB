//! Exact ranking on a CRC-checked dense stream. No full-state materialization.
use super::*;
use std::collections::BinaryHeap;

#[derive(Debug, Clone, Copy)]
pub struct Ranking {
    pub k: usize,
    pub lowest: bool,
    pub min_probability: f64,
    pub mask: u64,
    pub pattern: u64,
}

#[derive(Debug)]
pub struct Ranked {
    pub entries: Vec<(u64, f64, f64, f64)>,
    pub scanned: u64,
    pub represented: f64,
    pub omitted: f64,
    pub reads: u64,
    pub duration_ns: u128,
}

impl Store {
    pub(crate) fn rank(&mut self, offset: u64, bits: u8, request: Ranking) -> Result<Ranked> {
        let start = std::time::Instant::now();
        let Ranking {
            k,
            lowest,
            min_probability,
            mask,
            pattern,
        } = request;
        let n = 1u64 << bits;
        if k == 0 || mask >= n || pattern & !mask != 0 || !(0.0..=1.0).contains(&min_probability) {
            return Err(Error::Dimension);
        }
        let capacity = k.min(n as usize);
        type Entry = (u64, u64, u64, u64);
        let bytes = capacity.saturating_mul(2 * std::mem::size_of::<Entry>());
        if capacity > 65536
            || bytes.saturating_add(16 * self.size.min(n as usize) + 4) > self.budget
        {
            return Err(Error::Budget);
        }
        let reads = self.reads;
        let mut heap = BinaryHeap::<Entry>::with_capacity(capacity);
        let mut total = Sum::default();
        for base in (0..n).step_by(self.size) {
            let block = self.block(offset, bits, base)?;
            for (j, bytes) in block.chunks_exact(16).enumerate() {
                let index = base + j as u64;
                let z = decode(bytes);
                let prob = z.norm_sqr();
                if !prob.is_finite() {
                    return Err(Error::NonFinite);
                }
                total.add(prob);
                if index & mask != pattern || prob < min_probability {
                    continue;
                }
                // Non-negative finite f64 bit patterns have unsigned numerical order.
                let key = if lowest {
                    prob.to_bits()
                } else {
                    !prob.to_bits()
                };
                let row = (key, index, z.re.to_bits(), z.im.to_bits());
                if heap.len() < capacity {
                    heap.push(row)
                } else if let Some(mut worst) = heap.peek_mut() {
                    if row < *worst {
                        *worst = row
                    }
                }
            }
        }
        let mut mass = Sum::default();
        let entries = heap
            .into_sorted_vec()
            .into_iter()
            .map(|(key, i, r, s)| {
                let prob = f64::from_bits(if lowest { key } else { !key });
                mass.add(prob);
                (i, prob, f64::from_bits(r), f64::from_bits(s))
            })
            .collect();
        Ok(Ranked {
            entries,
            scanned: n,
            represented: mass.0,
            omitted: (total.0 - mass.0).max(0.0),
            reads: self.reads - reads,
            duration_ns: start.elapsed().as_nanos(),
        })
    }
}
