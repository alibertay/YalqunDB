use super::*;
use std::time::Instant;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AdaptivePolicy {
    #[default]
    Fixed,
    Cost,
}
#[derive(Debug, Clone, Default)]
pub struct AdaptiveProfile {
    pub policy: AdaptivePolicy,
    pub budget: usize,
    pub charged: usize,
    pub compute_ns: u64,
    pub result_bytes: usize,
    pub invalidations: u64,
    pub reuses: u64,
    pub reasons: Map<&'static str, u64>,
}
#[derive(Default)]
struct Entry {
    signature: Vec<u8>,
    frequency: u64,
    changes: u64,
    cost_ns: u64,
    value: Option<Value>,
    charge: usize,
}
pub(super) struct Candidate {
    key: Vec<u8>,
    entry: Entry,
    start: Instant,
}
pub(super) struct Adaptive {
    entries: lru::LruCache<Vec<u8>, Entry>,
    pub profile: AdaptiveProfile,
}
impl Adaptive {
    pub fn new(policy: AdaptivePolicy, budget: usize) -> Self {
        Self {
            entries: lru::LruCache::unbounded(),
            profile: AdaptiveProfile {
                policy,
                budget,
                ..Default::default()
            },
        }
    }
    pub fn empty(&self) -> Self {
        Self::new(self.profile.policy, self.profile.budget)
    }
    pub fn clear(&mut self) {
        *self = self.empty()
    }
    pub fn begin(&mut self) {
        self.profile = AdaptiveProfile {
            policy: self.profile.policy,
            budget: self.profile.budget,
            charged: self.profile.charged,
            ..Default::default()
        };
    }
    pub fn note(&mut self, reason: &'static str) {
        *self.profile.reasons.entry(reason).or_default() += 1;
    }
    pub fn lookup(
        &mut self,
        key: Vec<u8>,
        signature: Vec<u8>,
    ) -> (Option<Value>, Option<Candidate>) {
        let charge =
            key.capacity() + signature.capacity() + size_of::<Entry>() + size_of::<Vec<u8>>();
        if charge > self.profile.budget || key.len() + signature.len() > 4096 {
            self.note("budget");
            return (None, None);
        }
        if let Some(entry) = self.entries.get_mut(&key) {
            if entry.signature == signature {
                self.profile.reuses += 1;
                if let Some(x) = entry.value {
                    entry.frequency = entry.frequency.saturating_add(1);
                    self.note("hit");
                    return (Some(x), None);
                }
            } else {
                self.profile.invalidations += 1;
            }
        }
        let mut entry = self.entries.pop(&key).unwrap_or_default();
        self.profile.charged -= entry.charge;
        if entry.frequency != 0 && entry.signature != signature {
            entry.changes = entry.changes.saturating_add(1).min(64);
            entry.frequency = 0;
            entry.value = None;
        }
        entry.signature = signature;
        entry.charge = charge;
        entry.frequency = entry.frequency.saturating_add(1);
        (
            None,
            Some(Candidate {
                key,
                entry,
                start: Instant::now(),
            }),
        )
    }
    pub fn finish(&mut self, c: Candidate, x: Value, limit: usize, admission: usize) {
        let Candidate {
            key,
            mut entry,
            start,
        } = c;
        let ns = start.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        entry.cost_ns = if entry.cost_ns == 0 {
            ns
        } else {
            entry.cost_ns.saturating_mul(3).saturating_add(ns) / 4
        };
        self.profile.compute_ns = self.profile.compute_ns.saturating_add(ns);
        let size = match x {
            Value::Bool(_) => 1,
            Value::Block { .. } | Value::Observed { .. } => 9,
            Value::Null => 0,
            _ => 8,
        };
        self.profile.result_bytes += size;
        let reuse = entry.frequency - 1;
        // A deterministic threshold policy on observed timing. The byte
        // penalty is a tunable heuristic, not an estimate of actual I/O.
        let reason = match self.profile.policy {
            AdaptivePolicy::Fixed if entry.frequency >= admission as u64 => "fixed",
            AdaptivePolicy::Fixed => "warming",
            AdaptivePolicy::Cost if entry.changes > reuse => "churn",
            AdaptivePolicy::Cost if reuse == 0 => "warming",
            AdaptivePolicy::Cost
                if entry.cost_ns.saturating_mul(reuse)
                    < (entry.changes + 1) * (250 + size as u64 * 12) =>
            {
                "cheap"
            }
            AdaptivePolicy::Cost => "retain",
        };
        self.note(reason);
        if matches!(reason, "fixed" | "retain") {
            entry.value = Some(x)
        }
        while self.entries.len() >= limit
            || self.profile.charged > self.profile.budget - entry.charge
        {
            let Some((_, evicted)) = self.entries.pop_lru() else {
                break;
            };
            self.profile.charged -= evicted.charge;
        }
        self.profile.charged += entry.charge;
        self.entries.put(key, entry);
    }
}
impl Database {
    pub fn configure_adaptive(&mut self, policy: AdaptivePolicy, budget: usize) {
        self.adaptive = Adaptive::new(policy, budget)
    }
    pub fn adaptive_profile(&self) -> &AdaptiveProfile {
        &self.adaptive.profile
    }
}
