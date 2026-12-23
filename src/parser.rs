use super::*;
use std::collections::{BTreeMap as Map, VecDeque};
pub type Params = Vec<(String, Type)>;
#[derive(Debug, PartialEq, Clone)]
pub enum Expr {
    Name(String),
    Logic(bool, Vec<Expr>),
    Math(Box<Expr>, quantum::Operation),
    Call(String, Vec<Expr>),
    Bits(String),
    Literal(Value),
    Compare(String, Box<Expr>, Box<Expr>),
    Bit(Mask),
    Case(Vec<(Mask, Expr)>),
    Ge(Box<Expr>, Box<Expr>),
}
#[derive(Debug, PartialEq, Clone)]
pub struct Field {
    pub ty: Type,
    pub virtual_: bool,
    pub adaptive: bool,
    pub conditional: bool,
    pub hidden: Option<Mask>,
    pub expr: Option<Expr>,
}
#[derive(Debug, PartialEq)]
pub struct Choice {
    pub all: bool,
    pub arms: Vec<(Expr, Map<String, String>)>,
    pub otherwise: Option<Map<String, String>>,
}
#[derive(Debug, PartialEq)]
pub enum Action {
    Delete(String),
    Insert(Map<String, String>),
    Update(String, Map<String, String>, Option<Choice>),
    Select(Expr, Vec<String>),
}
#[derive(Debug, PartialEq)]
pub struct Query {
    pub args: Params,
    pub action: Action,
}
#[derive(Default, Debug, PartialEq)]
pub struct Schema {
    pub table: String,
    pub visibility: Vec<Mask>,
    pub fields: Map<String, Field>,
    pub defaults: Map<String, Value>,
    pub references: std::collections::BTreeSet<String>,
    pub returns: Map<String, Type>,
    pub conditions: Map<String, (Params, Expr)>,
    pub extra: Map<String, (bool, Vec<Expr>)>,
    pub index: Map<String, String>,
    pub partial: Map<String, Expr>,
    pub samples: Map<String, Sample>,
    pub queries: Map<String, Query>,
}
#[derive(Debug, PartialEq, Clone)]
pub struct Sample {
    pub id: String,
    pub field: String,
    pub seed: Option<String>,
}
struct Parser(VecDeque<String>, Option<Sample>);
fn add<T>(map: &mut Map<String, T>, key: String, v: T) -> Result<()> {
    if map.insert(key.clone(), v).is_some() {
        Err(Error::Duplicate(key))
    } else {
        Ok(())
    }
}
impl Parser {
    fn take(&mut self) -> Result<String> {
        self.0
            .pop_front()
            .ok_or_else(|| Error::Syntax("EOF".into()))
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.0.front().is_some_and(|x| x == s) {
            self.0.pop_front();
            true
        } else {
            false
        }
    }
    fn need(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(Error::Syntax(format!(
                "expected {s}, got {:?}",
                self.0.front()
            )))
        }
    }
    fn id(&mut self) -> Result<String> {
        let s = self.take()?;
        if s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            Ok(s)
        } else {
            Err(Error::Syntax(s))
        }
    }
    fn ty(&mut self) -> Result<Type> {
        Ok(match self.id()?.as_str() {
            "i64" => Type::I64,
            "f64" => Type::F64,
            "bool" => Type::Bool,
            "rid" => Type::Rid,
            "probability" => Type::Prob,
            name @ ("statevector" | "observation") => {
                self.need("<")?;
                let n = self.take()?.parse().map_err(|_| Error::Dimension)?;
                self.need(">")?;
                if !(1..=40).contains(&n) {
                    return Err(Error::Dimension);
                }
                if name == "statevector" {
                    Type::State(n)
                } else {
                    Type::Observation(n)
                }
            }
            _ => return Err(Error::Type),
        })
    }
    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        self.need("(")?;
        let mut v = vec![];
        if !self.eat(")") {
            loop {
                v.push(item(self)?);
                if self.eat(")") {
                    break;
                }
                self.need(",")?
            }
        }
        Ok(v)
    }
    fn params(&mut self) -> Result<Params> {
        let mut seen = std::collections::BTreeSet::new();
        self.list(|p| {
            let k = p.id()?;
            if !seen.insert(k.clone()) {
                return Err(Error::Duplicate(k));
            }
            p.need(":")?;
            Ok((k, p.ty()?))
        })
    }
    fn bindings(&mut self) -> Result<Map<String, String>> {
        let mut m = Map::new();
        self.list(|p| {
            let k = p.id()?;
            p.need(":")?;
            add(&mut m, k, p.id()?)
        })?;
        Ok(m)
    }
    fn mask(&mut self) -> Result<Mask> {
        if self.eat("|") {
            let c = Context::basis(&self.take()?)?;
            self.need(">")?;
            return Ok(Mask {
                mask: (1 << c.width) - 1,
                value: c.index,
                width: Some(c.width),
            });
        }
        self.need("q")?;
        self.need("[")?;
        let n: u8 = self.take()?.parse().map_err(|_| Error::BitOrder)?;
        self.need("]")?;
        self.need("==")?;
        let b: u64 = self.take()?.parse().map_err(|_| Error::BitOrder)?;
        if b > 1 || n >= 40 {
            return Err(Error::BitOrder);
        }
        Ok(Mask {
            mask: 1 << n,
            value: b << n,
            width: None,
        })
    }
    fn atom(&mut self, d: u8) -> Result<Expr> {
        if d > 48 {
            return Err(Error::Overflow);
        }
        if self.eat("(") {
            let e = self.expr(d + 1)?;
            self.need(")")?;
            return Ok(e);
        }
        if self.0.front().is_some_and(|x| x == "q") && self.0.get(1).is_some_and(|x| x == "[") {
            return Ok(Expr::Bit(self.mask()?));
        }
        if self
            .0
            .front()
            .is_some_and(|x| x.as_bytes()[0].is_ascii_digit() || x == "-")
        {
            let sign = if self.eat("-") { "-" } else { "" };
            let mut n = format!("{sign}{}", self.take()?);
            if self.eat(".") {
                n.push('.');
                n.push_str(&self.take()?);
                let x: f64 = n.parse().map_err(|_| Error::Type)?;
                if !x.is_finite() {
                    return Err(Error::NonFinite);
                }
                return Ok(Expr::Literal(Value::Float(x)));
            }
            return Ok(Expr::Literal(Value::Int(
                n.parse().map_err(|_| Error::Overflow)?,
            )));
        }
        if self.eat("true") {
            return Ok(Expr::Literal(Value::Bool(true)));
        }
        if self.eat("false") {
            return Ok(Expr::Literal(Value::Bool(false)));
        }
        if self.eat("|") {
            let b = self.take()?;
            self.need(">")?;
            return Ok(Expr::Bits(b));
        }
        let mut s = self.id()?;
        if self.eat(".") {
            if s != "new" {
                return Err(Error::ForbiddenWrite);
            }
            s = format!("new.{}", self.id()?);
        }
        if matches!(
            s.as_str(),
            "probability" | "marginal_probability" | "expectation" | "variance"
        ) && self.eat("(")
        {
            use quantum::*;
            let state = self.atom(d + 1)?;
            self.need(",")?;
            if self.eat("|") {
                let label = self.take()?;
                self.need(">")?;
                self.need(")")?;
                return Ok(Expr::Call(s, vec![state, Expr::Bits(label)]));
            }
            let op = if s == "expectation" || s == "variance" {
                let mut factors = vec![];
                loop {
                    let p = match self.id()?.as_str() {
                        "I" => Pauli::I,
                        "X" => Pauli::X,
                        "Y" => Pauli::Y,
                        "Z" => Pauli::Z,
                        _ => return Err(Error::Type),
                    };
                    self.need("(")?;
                    let q = self.take()?.parse().map_err(|_| Error::BitOrder)?;
                    self.need(")")?;
                    factors.push((q, p));
                    if !self.eat("*") {
                        break;
                    }
                }
                Operation::Moment(Observable::Sum(vec![(1., factors)]), s == "variance")
            } else {
                let mut axes = vec![];
                while self.eat("q") {
                    self.need("[")?;
                    axes.push(self.take()?.parse().map_err(|_| Error::BitOrder)?);
                    self.need("]")?;
                    self.need(",")?;
                }
                if axes.is_empty() {
                    return Err(Error::BitOrder);
                }
                self.need("basis")?;
                self.need(":")?;
                let b = match self.id()?.as_str() {
                    "X" => Basis::X,
                    "Y" => Basis::Y,
                    "Z" => Basis::Z,
                    _ => return Err(Error::InvalidBasis),
                };
                self.need(",")?;
                self.need("result")?;
                self.need(":")?;
                let r = self.take()?;
                let n = match r.as_str() {
                    "+" if b != Basis::Z => 0,
                    "-" if b != Basis::Z => 1,
                    _ => usize::from_str_radix(&r, 2).map_err(|_| Error::BitOrder)?,
                };
                Operation::Marginal(axes, b, n)
            };
            self.need(")")?;
            return Ok(Expr::Math(Box::new(state), op));
        }
        if self.0.front().is_some_and(|t| t == "(") {
            Ok(Expr::Call(s, self.list(|p| p.expr(d + 1))?))
        } else {
            Ok(Expr::Name(s))
        }
    }
    fn expr(&mut self, d: u8) -> Result<Expr> {
        let mut ors = vec![];
        loop {
            let mut terms = vec![self.comparison(d)?];
            while self.eat("and") {
                terms.push(self.comparison(d)?);
            }
            ors.push(if terms.len() == 1 {
                terms.pop().unwrap()
            } else {
                Expr::Logic(false, terms)
            });
            if !self.eat("or") {
                break;
            }
        }
        Ok(if ors.len() == 1 {
            ors.pop().unwrap()
        } else {
            Expr::Logic(true, ors)
        })
    }
    fn comparison(&mut self, d: u8) -> Result<Expr> {
        if d > 48 {
            return Err(Error::Syntax("expression depth".into()));
        }
        let a = self.atom(d)?;
        if self
            .0
            .front()
            .is_some_and(|x| matches!(x.as_str(), ">" | "<" | "==" | "<="))
        {
            return Ok(Expr::Compare(
                self.take()?,
                Box::new(a),
                Box::new(self.atom(d)?),
            ));
        }
        if self.eat(">=") {
            Ok(Expr::Ge(Box::new(a), Box::new(self.atom(d)?)))
        } else {
            Ok(a)
        }
    }
    fn action(&mut self, table: &str) -> Result<Action> {
        self.need(table)?;
        if self.eat(".") {
            self.need("insert")?;
            return Ok(Action::Insert(self.bindings()?));
        }
        if self.eat("(") {
            let id = self.id()?;
            self.need(")")?;
            self.need(".")?;
            if self.eat("delete") {
                self.need("(")?;
                self.need(")")?;
                return Ok(Action::Delete(id));
            }
            self.need("update")?;
            if self.0.front().is_some_and(|s| s == "(") {
                return Ok(Action::Update(id, self.bindings()?, None));
            }
            let all = self.eat("all");
            if !all {
                self.eat("first");
            }
            self.need("{")?;
            let mut arms = vec![];
            while self.eat("when") {
                let e = self.expr(0)?;
                self.need("=>")?;
                arms.push((e, self.bindings()?));
            }
            if arms.is_empty() {
                return Err(Error::Missing);
            }
            let otherwise = if self.eat("otherwise") {
                self.need("=>")?;
                Some(self.bindings()?)
            } else {
                None
            };
            self.need("}")?;
            return Ok(Action::Update(
                id,
                Map::new(),
                Some(Choice {
                    all,
                    arms,
                    otherwise,
                }),
            ));
        }
        self.need("when")?;
        let e = if self.0.front().is_some_and(|k| k == "sample")
            && self.0.get(1).is_some_and(|x| x == "(")
        {
            self.take()?;
            self.need("(")?;
            let id = self.id()?;
            self.need(",")?;
            let field = self.id()?;
            let seed = if self.eat(",") {
                Some(self.id()?)
            } else {
                None
            };
            self.need(")")?;
            self.1 = Some(Sample { id, field, seed });
            if self.eat("and") {
                self.expr(0)?
            } else {
                Expr::Literal(Value::Bool(true))
            }
        } else {
            self.expr(0)?
        };
        if !self.eat("select") {
            return Ok(Action::Select(e, vec!["@rid".into()]));
        }
        let mut cols = vec![];
        loop {
            cols.push(if self.eat("@") {
                self.need("rid")?;
                "@rid".into()
            } else {
                self.id()?
            });
            if !self.eat(",") {
                break;
            }
        }
        Ok(Action::Select(e, cols))
    }
}
pub fn parse(mut src: &str) -> Result<Schema> {
    let mut tokens = VecDeque::new();
    while !src.is_empty() {
        src = src.trim_start();
        if src.is_empty() {
            break;
        }
        let n = if src.starts_with("=>")
            || src.starts_with("->")
            || src.starts_with(">=") && !src.starts_with(">=>")
            || src.starts_with("==")
            || src.starts_with("<=")
        {
            2
        } else {
            let k = src
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            k.max(src.chars().next().unwrap().len_utf8())
        };
        tokens.push_back(src[..n].into());
        src = &src[n..];
    }
    let mut p = Parser(tokens, None);
    let mut s = Schema::default();
    while !p.0.is_empty() {
        let policy = if p.eat("@") {
            p.need("index")?;
            p.need("(")?;
            let x = p.id()?;
            if !matches!(x.as_str(), "auto" | "none" | "manual") {
                return Err(Error::Type);
            }
            p.need(")")?;
            x
        } else {
            "auto".into()
        };
        let kind = p.id()?;
        let k = p.id()?;
        match kind.as_str() {
            "condition" | "function" => {
                let a = p.params()?;
                let t = if kind == "function" {
                    p.need("->")?;
                    p.ty()?
                } else {
                    Type::Bool
                };
                s.returns.insert(k.clone(), t);
                p.need("=>")?;
                add(&mut s.conditions, k, (a, p.expr(0)?))?
            }
            "table" if s.table.is_empty() => {
                s.table = k;
                p.need("{")?;
                while !p.eat("}") {
                    if p.eat("exists") || p.eat("visible") {
                        p.need("when")?;
                        s.visibility.push(p.mask()?);
                        continue;
                    }
                    let adaptive = p.eat("adaptive");
                    let virt = p.eat("virtual");
                    let stored = p.eat("stored");
                    let conditional = p.eat("conditional");
                    if !(adaptive || virt || stored || conditional) {
                        return Err(Error::Type);
                    }
                    let virtual_ = virt || adaptive || conditional;
                    let name = p.id()?;
                    p.need(":")?;
                    let ty = if p.eat("ref") {
                        if !stored || conditional {
                            return Err(Error::Type);
                        }
                        s.references.insert(name.clone());
                        Type::Rid
                    } else {
                        p.ty()?
                    };
                    if p.eat("default") {
                        if virtual_ || s.references.contains(&name) {
                            return Err(Error::Type);
                        }
                        let Expr::Literal(value) = p.atom(0)? else {
                            return Err(Error::Type);
                        };
                        let value = match (value, ty) {
                            (Value::Float(x), Type::Prob) => Value::Prob(x),
                            (Value::Int(x), Type::Prob) => Value::Prob(x as f64),
                            (Value::Int(x), Type::F64) if x.unsigned_abs() <= 1 << 53 => {
                                Value::Float(x as f64)
                            }
                            _ => value,
                        };
                        s.defaults.insert(name.clone(), value.check(ty)?);
                    }
                    let expr = if conditional {
                        p.eat("rule_based");
                        let explicit = p.eat("explicit");
                        p.need("{")?;
                        let mut arms = vec![];
                        while !p.eat("}") {
                            p.need("when")?;
                            let mask = p.mask()?;
                            if explicit && mask.width.is_none() {
                                return Err(Error::Context);
                            }
                            p.need("=>")?;
                            let mut term = p.expr(0)?;
                            if stored {
                                let slot = format!("#arm_{name}_{}", arms.len());
                                add(
                                    &mut s.fields,
                                    slot.clone(),
                                    Field {
                                        virtual_: false,
                                        ty,
                                        expr: Some(term),
                                        conditional: false,
                                        adaptive: false,
                                        hidden: None,
                                    },
                                )?;
                                term = Expr::Name(format!("new.{slot}"));
                            }
                            arms.push((mask, term));
                        }
                        if arms.is_empty() {
                            return Err(Error::Missing);
                        }
                        Some(Expr::Case(arms))
                    } else if p.eat("=") {
                        for t in ["fn", "(", "new", ")", "=>"] {
                            p.need(t)?
                        }
                        Some(p.expr(0)?)
                    } else {
                        None
                    };
                    if (s.references.contains(&name) || s.defaults.contains_key(&name))
                        && expr.is_some()
                    {
                        return Err(Error::Type);
                    }
                    let hidden = if p.eat("visible") {
                        p.need("when")?;
                        Some(p.mask()?)
                    } else {
                        None
                    };
                    add(
                        &mut s.fields,
                        name,
                        Field {
                            virtual_,
                            ty,
                            expr,
                            adaptive,
                            conditional,
                            hidden,
                        },
                    )?;
                }
            }
            "index" if !s.table.is_empty() => {
                p.need("on")?;
                p.need(&s.table)?;
                p.need("when")?;
                add(&mut s.partial, k, p.expr(0)?)?;
            }
            "query" => {
                let args = p.params()?;
                let ret = if p.eat("->") { Some(p.ty()?) } else { None };
                let block = !p.eat("=>");
                let returns = if block {
                    p.need("{")?;
                    p.eat("return")
                } else {
                    true
                };
                let action = p.action(&s.table)?;
                if let Some(spec) = p.1.take() {
                    s.samples.insert(k.clone(), spec);
                }
                if block {
                    p.need("}")?;
                    if returns == matches!(action, Action::Update(..) | Action::Delete(_)) {
                        return Err(Error::Type);
                    }
                }
                if ret.is_some_and(|t| t != Type::Rid || !matches!(action, Action::Insert(_))) {
                    return Err(Error::Type);
                }
                s.index.insert(k.clone(), policy);
                add(&mut s.queries, k, Query { args, action })?
            }
            _ => return Err(Error::Syntax(kind)),
        }
    }
    if s.fields.is_empty() || s.queries.is_empty() {
        return Err(Error::Missing);
    }
    Ok(s)
}
#[derive(Default)]
pub struct Catalog(Vec<std::sync::Arc<Schema>>);
impl Catalog {
    pub fn register(&mut self, src: &str) -> Result<usize> {
        let schema = parse(src)?;
        crate::ir::compile(&schema)?;
        self.0.push(schema.into());
        Ok(self.0.len())
    }
    pub fn version(&self, n: usize) -> Option<std::sync::Arc<Schema>> {
        self.0.get(n.checked_sub(1)?).cloned()
    }
}
#[test]
fn versions() {
    let mut c = Catalog::default();
    let src = include_str!("../examples/experiment.yql");
    assert_eq!(c.register(src), Ok(1));
    let old = c.version(1).unwrap();
    assert!(c.register("query broken").is_err());
    assert_eq!(
        c.register(&src.replace(
            "=> Experiment when selected select @rid, p00",
            "{ return Experiment when selected select @rid, p00 }"
        )),
        Ok(2)
    );
    assert_eq!(old, c.version(2).unwrap());
}
