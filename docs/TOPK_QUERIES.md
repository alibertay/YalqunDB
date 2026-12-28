# Dense state ranking

Database.top_k(rid, "data", 8, lowest=False, min_probability=0.0, mask=0, pattern=0) streams one checksummed block at a time. The heap stores at most min(K, dimension) candidates, capped at 65536. Budget checks reserve block and input/output heap space. Entries contain index, probability, real and imaginary parts. Ordering by absolute amplitude is equivalent. Smaller index wins ties. Mask selects indices satisfying (i & mask) == pattern. Threshold is inclusive. Omitted mass includes filtered rows. No renormalization. Cache is bypassed, so hits are zero. Observations explicitly reject dense ranking. Rust callers use Ranking and Database::top_k.

Use db.rank_query("records","data",8,params={}) with a registered single-RID global YQL selector. The selector uses normal YQL execution and materializes its result before the uniqueness check. Restrict it to a unique record. No textual TOP syntax added.
