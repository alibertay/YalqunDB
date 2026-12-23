use super::*;
use std::collections::BTreeSet;

impl Store {
    pub fn compact(
        &mut self,
        dest: &Path,
        sources: &[(String, Migration, Evolution)],
        rows: &BTreeMap<Rid, Row>,
        observations: &ObservationMap,
    ) -> Result<()> {
        self.writable()?;
        if self.pending.is_some() || dest.try_exists()? {
            return Err(Error::Conflict);
        }
        let parent = dest.parent().ok_or(Error::Type)?;
        let staging = tempfile::Builder::new()
            .prefix(".yalqun-")
            .suffix(".partial")
            .tempdir_in(if parent.as_os_str().is_empty() {
                Path::new(".")
            } else {
                parent
            })?;
        let (mut out, _) = Store::open(staging.path())?;
        let next = self.addresses.allocate(self.segment.metadata()?.len())?;
        out.write_frame(&Delta::Origin(next), false)?;
        out.write_frame(&Delta::Layout(self.size), false)?;
        for (source, m, e) in sources {
            out.write_frame(&Delta::Catalog(source.clone(), *m, *e), false)?;
        }
        let mut chunks = BTreeMap::new();
        let mut versions = BTreeSet::new();
        let mut tokens = BTreeSet::new();
        for (&id, row) in rows {
            if row.contains_key("#deleted") {
                // A reference to a deleted row is a conflict. Keep every
                // tombstone so it cannot become an unknown RID after recovery.
                out.write_frame(
                    &Delta::Patch(id, Row::from([("#deleted".into(), Value::Bool(true))])),
                    false,
                )?;
                continue;
            }
            let mut patch = Row::new();
            let mut parents = BTreeSet::new();
            for (k, v) in row {
                if *v == Value::Null || k.starts_with("#p:") {
                    continue;
                }
                match *v {
                    Value::Block { offset, bits } => {
                        let field = k
                            .strip_prefix("#v:")
                            .and_then(|s| s.split_once(':'))
                            .map_or(k.as_str(), |(f, _)| f);
                        parents.insert(format!("#p:{field}:{offset}"));
                        if versions.insert(offset) {
                            let position =
                                self.copy_version(offset, bits, &mut chunks, &mut out.segment)?;
                            out.write_frame(&Delta::Relocate(offset, position), false)?;
                        }
                    }
                    Value::Observed { token, .. } if tokens.insert(token) => {
                        let payload = self.payloads.get(&token).ok_or(Error::Corrupt)?;
                        out.write_frame(&Delta::Payload(token, (**payload).clone()), false)?;
                    }
                    _ => {}
                }
                patch.insert(k.clone(), *v);
            }
            for name in parents {
                if let Some(v) = row.get(&name) {
                    patch.insert(name, *v);
                }
            }
            // A row may have grown across multiple bounded commits.
            let mut batch = Row::new();
            for (name, v) in patch {
                batch.insert(name, v);
                if batch.len() == 4096 {
                    out.write_frame(&Delta::Patch(id, std::mem::take(&mut batch)), false)?;
                }
            }
            out.write_frame(&Delta::Patch(id, batch), false)?;
        }
        for ((id, k), value) in observations {
            if rows.get(id).is_some_and(|r| !r.contains_key("#deleted")) {
                out.write_frame(
                    &Delta::Observation(*id, k.clone(), (**value).clone()),
                    false,
                )?;
            }
        }
        out.write_frame(&Delta::Seal, false)?;
        #[cfg(test)]
        faults::hit("checkpoint_written");
        out.segment.sync_all()?;
        out.wal.sync_all()?;
        #[cfg(test)]
        faults::hit("checkpoint_synced");
        drop(out);
        // Rebuild indexes and check the whole catalog before publication.
        drop(Database::open_with_observation_limit(
            staging.path(),
            self.observation_limit,
        )?);
        if dest.try_exists()? {
            return Err(Error::Conflict);
        }
        format::sync_dir(staging.path())?;
        #[cfg(test)]
        faults::hit("before_rename");
        format::publish_path(staging.path(), dest)?;
        let _ = staging.into_path();
        #[cfg(test)]
        faults::hit("after_rename");
        format::sync_dir(parent)?;

        #[cfg(test)]
        faults::hit("staging_released");
        Ok(())
    }

    fn copy_version(
        &mut self,
        id: u64,
        bits: u8,
        chunks: &mut BTreeMap<u64, u64>,
        target: &mut File,
    ) -> Result<u64> {
        let n = 1u64 << bits;
        let count = n.div_ceil(self.size as u64);
        let stride = self.size as u64 * 16 + 4;
        let mut first = 0;
        let mut contiguous = true;
        for j in 0..count {
            let old = self.address(id, j)?;
            let pos = if let Some(p) = chunks.get(&old) {
                *p
            } else {
                // Stream one checked block at a time. Bound the deduplication map
                // conservatively and avoid building a full pointer table in RAM.
                let scratch = n.min(self.size as u64) * 16 + 4;
                if (chunks.len() as u64 + 1) * 128 + scratch > self.budget as u64 {
                    return Err(Error::Budget);
                }
                let data = self.block(id, bits, j * self.size as u64)?;
                let pos = target.stream_position()?;
                target.write_all(&data)?;
                target.write_all(&crc32fast::hash(&data).to_le_bytes())?;
                chunks.insert(old, pos);
                pos
            };
            if j == 0 {
                first = pos
            }
            contiguous &= first + j * stride == pos;
        }
        if contiguous {
            return Ok(first);
        }
        let map = target.stream_position()?;
        for j in 0..count {
            let old = self.address(id, j)?;
            let ptr = chunks.get(&old).ok_or(Error::Corrupt)?.to_le_bytes();
            target.write_all(&ptr)?;
            target.write_all(&crc32fast::hash(&ptr).to_le_bytes())?;
        }
        Ok(INDIRECT | map)
    }
}
