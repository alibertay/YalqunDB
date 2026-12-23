use crate::{vm::Row, *};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    pub(crate) index: u64,
    pub(crate) width: u8,
    pub(crate) sampled: bool,
}
impl Context {
    pub fn basis(label: &str) -> Result<Self> {
        if label.is_empty() || label.len() > 40 || !label.bytes().all(|b| b == b'0' || b == b'1') {
            return Err(Error::Context);
        }
        Ok(Self {
            index: u64::from_str_radix(label, 2).map_err(|_| Error::Context)?,
            width: label.len() as u8,
            sampled: false,
        })
    }
    pub fn label(self) -> String {
        format!("{:0w$b}", self.index, w = self.width as usize)
    }
    pub fn sampled(self) -> bool {
        self.sampled
    }
    pub fn bit(self, n: u8) -> Result<bool> {
        if n >= self.width {
            Err(Error::BitOrder)
        } else {
            Ok((self.index >> n) & 1 == 1)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Scope {
    #[default]
    Auto,
    Global,
    At(Context),
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ConflictPolicy {
    #[default]
    Strict,
    First,
    Last,
    Priority(i64),
    MergeMax,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mask {
    pub mask: u64,
    pub value: u64,
    pub width: Option<u8>,
}
impl Mask {
    pub fn matches(self, c: Context) -> Result<bool> {
        if self.width.is_some_and(|w| w != c.width) || self.mask >> c.width != 0 {
            return Err(Error::BitOrder);
        }
        Ok(c.index & self.mask == self.value)
    }
}
pub(crate) fn has_views(row: &Row) -> bool {
    row.contains_key("#only")
        || row.iter().any(|(k, v)| {
            k.starts_with('#')
                && k.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
                && !k.ends_with('#')
                && *v != Value::Null
        })
}
pub(crate) fn visible(row: &Row, c: Option<Context>, s: &parser::Schema) -> Result<bool> {
    if row.contains_key("#deleted") {
        return Ok(false);
    }
    if let Some(Value::Rid(n)) = row.get("#only") {
        if c.map(|x| x.index | (1 << x.width)) != Some(*n) {
            return Ok(false);
        }
    }
    if let Some(x) = c {
        if row.contains_key(&format!("#{}:!", x.label())) {
            return Ok(false);
        }
        if s.fields
            .values()
            .any(|f| matches!(f.ty,Type::State(n)|Type::Observation(n) if n!=x.width))
        {
            return Err(Error::BitOrder);
        }
    }
    for m in &s.visibility {
        if !m.matches(c.ok_or(Error::Context)?)? {
            return Ok(false);
        }
    }
    Ok(true)
}
pub(crate) fn overlay(row: &Row, c: Option<Context>) -> Row {
    let mut view = row.clone();
    if let Some(x) = c {
        let p = format!("#{}:", x.label());
        for (k, v) in row {
            if let Some(key) = k.strip_prefix(&p) {
                if *v != Value::Null {
                    view.insert(key.into(), *v);
                }
            }
        }
        view.insert("#context".into(), Value::Rid(x.index | (1 << x.width)));
    }
    view
}
pub(crate) fn view(row: &Row, c: Option<Context>, s: &parser::Schema, plan: &ir::Plan) -> Row {
    let mut out = overlay(row, c);
    for (k, x) in &s.defaults {
        out.entry(k.clone()).or_insert(*x);
    }
    if let Some(c) = c {
        let prefix = format!("#{}:", c.label());
        let mut changed: std::collections::BTreeSet<_> = row
            .iter()
            .filter(|(_, v)| **v != Value::Null)
            .filter_map(|(k, _)| k.strip_prefix(&prefix).map(str::to_owned))
            .collect();
        if !changed.is_empty() {
            for k in &plan.order {
                if !plan.fields[k].reads().is_disjoint(&changed) {
                    out.remove(k);
                    changed.insert(k.clone());
                }
            }
        }
    }
    out
}
pub(crate) fn resolve(
    old: Value,
    new: Value,
    policy: ConflictPolicy,
    priority: i64,
) -> Result<Value> {
    if old == new || old == Value::Null {
        return Ok(new);
    }
    match policy {
        ConflictPolicy::Strict => Err(Error::Conflict),
        ConflictPolicy::First => Ok(old),
        ConflictPolicy::Last => Ok(new),
        ConflictPolicy::Priority(p) => match p.cmp(&priority) {
            std::cmp::Ordering::Equal => Err(Error::Conflict),
            std::cmp::Ordering::Greater => Ok(new),
            std::cmp::Ordering::Less => Ok(old),
        },
        ConflictPolicy::MergeMax => match (old, new) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.max(b))),
            (Value::Prob(a), Value::Prob(b)) => Ok(Value::Prob(a.max(b))),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a.max(b))),
            _ => Err(Error::Type),
        },
    }
}
