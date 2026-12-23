//! Transient hand-off for immutable dense expressions. There is no shared
//! persistent cache. Failed leaders publish nothing, so a waiter can retry.
use crate::{Result, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};

pub(super) type Key = (u64, u8, usize, String);
type Slot = Mutex<Option<Value>>;
#[derive(Default)]
pub(super) struct Flights(Mutex<BTreeMap<Key, Weak<Slot>>>);
impl Flights {
    pub fn run(
        &self,
        key: Key,
        limit: usize,
        compute: impl FnOnce() -> Result<Value>,
    ) -> Result<(Value, bool)> {
        let mut entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let slot = if let Some(slot) = entries.get(&key).and_then(Weak::upgrade) {
            slot
        } else {
            if entries.len() >= limit {
                entries.retain(|_, v| v.strong_count() > 0);
            }
            if entries.len() >= limit {
                drop(entries);
                return compute().map(|v| (v, false));
            }
            let slot = Arc::new(Mutex::new(None));
            entries.insert(key, Arc::downgrade(&slot));
            slot
        };
        drop(entries);
        // No other locks are needed by the block kernels. A panicking leader
        // releases the mutex and a retry may safely replace the empty value.
        let mut value = slot.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = *value {
            return Ok((v, true));
        }
        let v = compute()?;
        *value = Some(v);
        Ok((v, false))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;
    #[test]
    fn handoff_and_failed_leader() {
        for failure in 0..3 {
            let flights = Flights::default();
            let key = (0, 1, 1024, "p".to_string());
            std::thread::scope(|scope| {
                let (tx, rx) = std::sync::mpsc::channel();
                let pool = &flights;
                let other = key.clone();
                let leader = scope.spawn(move || {
                    let flights = pool;
                    let key = other;
                    flights.run(key.clone(), 1, || {
                        tx.send(()).unwrap();
                        let start = std::time::Instant::now();
                        while flights.0.lock().unwrap()[&key].strong_count() < 2 {
                            assert!(start.elapsed().as_secs() < 5);
                            std::thread::yield_now();
                        }
                        match failure {
                            0 => Ok(Value::Prob(0.25)),
                            1 => Err(Error::Budget),
                            _ => panic!("cancelled"),
                        }
                    })
                });
                rx.recv().unwrap();
                let v = flights
                    .run(key.clone(), 1, || Ok(Value::Prob(0.25)))
                    .unwrap();
                assert_eq!(v, (Value::Prob(0.25), failure == 0));
                let outcome = leader.join();
                match failure {
                    0 => assert!(outcome.unwrap().is_ok()),
                    1 => assert_eq!(outcome.unwrap(), Err(Error::Budget)),
                    _ => assert!(outcome.is_err()),
                }
            });
        }
    }
}
