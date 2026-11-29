//! Runtime values.
//!
//! Containers live behind `Rc` and are copied on write (`Rc::make_mut`), which
//! gives value semantics (assignment copies) without copying on every read.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::ast::{FunDecl, Lambda, Name, TypeDecl, VariantDecl};
use crate::fxhash::{FastMap, FastSet};

pub type Env = Rc<RefCell<Scope>>;

#[derive(Default)]
pub struct Scope {
    pub vars: FastMap<Name, Value>,
    pub parent: Option<Env>,
    /// Parameters that may not be changed (everything that isn't `inout`).
    pub readonly: FastSet<Name>,
    /// The outermost scope of the script, a function call or a lambda.
    pub boundary: bool,
    /// Names bound by a `match` variant pattern: copies of the fields, read-only.
    pub bound: FastSet<Name>,
}

pub fn new_boundary(parent: Option<Env>) -> Env {
    let e = new_scope(parent);
    e.borrow_mut().boundary = true;
    e
}

pub fn new_scope(parent: Option<Env>) -> Env {
    if let Some(e) = SCOPE_POOL.with(|p| p.borrow_mut().pop()) {
        e.borrow_mut().parent = parent;
        return e;
    }
    Rc::new(RefCell::new(Scope { vars: FastMap::default(), parent, readonly: FastSet::default(), boundary: false, bound: FastSet::default() }))
}

/// Keeps a finished scope for the next `new_scope`, unless something still
/// holds it (a lambda or local `fun` that captured it). Reusing it keeps its
/// maps' capacity, so a loop body or a call doesn't allocate and grow fresh
/// maps every time (2024 d22 profile).
pub fn recycle_scope(e: Env) {
    if Rc::strong_count(&e) != 1 || Rc::weak_count(&e) != 0 {
        return;
    }
    {
        let mut s = e.borrow_mut();
        s.vars.clear();
        s.readonly.clear();
        s.bound.clear();
        s.boundary = false;
        s.parent = None;
    }
    SCOPE_POOL.with(|p| {
        let mut p = p.borrow_mut();
        if p.len() < 256 {
            p.push(e);
        }
    });
}

thread_local! {
    static SCOPE_POOL: RefCell<Vec<Env>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone)]
pub enum Value {
    Unit,
    Int(i128),
    Bool(bool),
    Char(u8),
    Str(Rc<str>),
    Tuple(Rc<Vec<Value>>),
    List(Rc<Vec<Value>>),
    Set(Rc<FastSet<Value>>),
    Map(Rc<MapV>),
    Queue(Rc<VecDeque<Value>>),
    Stack(Rc<Vec<Value>>),
    MinQueue(Rc<MinQ>),
    Grid(Rc<GridV>),
    /// `start..end`, either end open. Behind an `Rc` so a range doesn't make
    /// every `Value` bigger: two `Option<i128>`s take 64 bytes.
    Range(Rc<(Option<i128>, Option<i128>)>),
    Chain(Rc<ChainV>),
    Func(Rc<Func>),
    Lambda(Rc<LambdaV>),
    /// A struct value or an enum variant, with its fields in declaration order.
    Record(Rc<VariantDef>, Rc<Vec<Value>>),
    /// The constructor of a struct or of a variant with fields: `Monkey`, `Addx`.
    Ctor(Rc<VariantDef>),
    /// The "no value" result of a maybe-operation (`pop()` on an empty
    /// queue, `find` with no match, …). Only a conditional binding may see it.
    Missing,
}

#[derive(Clone, Default)]
pub struct MapV {
    pub map: FastMap<Value, Value>,
    pub default: Option<Value>,
}

#[derive(Clone, Default)]
pub struct MinQ {
    pub heap: BinaryHeap<HeapEntry>,
    pub seq: u64,
}

#[derive(Clone)]
pub struct HeapEntry {
    pub prio: i128,
    pub seq: u64,
    pub item: Value,
}

impl PartialEq for HeapEntry {
    fn eq(&self, o: &Self) -> bool {
        self.prio == o.prio && self.seq == o.seq
    }
}
impl Eq for HeapEntry {}
impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for HeapEntry {
    /// Reversed, so Rust's max-heap pops the lowest priority first (FIFO among equals).
    fn cmp(&self, o: &Self) -> Ordering {
        o.prio.cmp(&self.prio).then(o.seq.cmp(&self.seq))
    }
}

#[derive(Clone)]
pub struct GridV {
    pub rows: i128,
    pub cols: i128,
    pub cells: Vec<Value>,
}

impl GridV {
    pub fn contains(&self, r: i128, c: i128) -> bool {
        r >= 0 && r < self.rows && c >= 0 && c < self.cols
    }

    pub fn idx(&self, r: i128, c: i128) -> usize {
        (r * self.cols + c) as usize
    }
}

/// A lazy chain: a source plus stages, driven element by element.
pub struct ChainV {
    pub source: Source,
    pub stages: Vec<StageOp>,
    /// Where the chain was built, for error messages.
    pub span: crate::error::Span,
}

#[derive(Clone)]
pub enum Source {
    Values { items: Rc<Vec<Value>>, rev: bool },
    Chars { s: Rc<str>, rev: bool },
    /// `end` is exclusive; `None` means no end.
    Range { start: i128, end: Option<i128>, rev: bool },
    /// Lists of `items` picked by position, in lexicographic order of the
    /// positions: every ordering of all of them (`k` is `None`), or every
    /// subset of `k` in their original order.
    Arrangements { items: Rc<Vec<Value>>, k: Option<usize> },
}

#[derive(Clone)]
pub enum StageOp {
    Map(Value),
    Filter(Value),
    FlatMap(Value),
    Enumerate(i128),
    Scan(Value, Value),
    Take(i128),
    Skip(i128),
    /// Keeps the elements that are `in` the collection.
    Intersect(Value),
    Chunks(usize),
    Windows(usize),
    /// Pairs each element with the next one of this list (the collected argument).
    Zip(Rc<Vec<Value>>),
}

/// One variant of a user type (a struct is its only variant).
pub struct VariantDef {
    pub decl: Rc<TypeDecl>,
    pub index: usize,
}

impl VariantDef {
    pub fn variant(&self) -> &VariantDecl {
        &self.decl.variants[self.index]
    }

    pub fn name(&self) -> &Name {
        &self.variant().name
    }

    pub fn same(&self, o: &VariantDef) -> bool {
        Rc::ptr_eq(&self.decl, &o.decl) && self.index == o.index
    }
}

pub struct Func {
    pub decl: Rc<FunDecl>,
    pub env: Env,
    pub cache: RefCell<FastMap<Vec<Value>, Value>>,
}

pub struct LambdaV {
    pub ast: Rc<Lambda>,
    pub env: Env,
}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Unit => "nothing",
            Value::Int(_) => "int",
            Value::Bool(_) => "bool",
            Value::Char(_) => "char",
            Value::Str(_) => "string",
            Value::Tuple(_) => "tuple",
            Value::List(_) => "list",
            Value::Set(_) => "Set",
            Value::Map(_) => "Map",
            Value::Queue(_) => "Queue",
            Value::Stack(_) => "Stack",
            Value::MinQueue(_) => "MinQueue",
            Value::Grid(_) => "Grid",
            Value::Range(_) => "range",
            Value::Chain(_) => "chain",
            Value::Func(_) => "function",
            Value::Lambda(_) => "lambda",
            Value::Record(def, _) => if def.decl.is_struct { "struct" } else { "enum" },
            Value::Ctor(_) => "constructor",
            Value::Missing => "missing value",
        }
    }

    pub fn tuple(items: Vec<Value>) -> Value {
        Value::Tuple(Rc::new(items))
    }

    pub fn point(r: i128, c: i128) -> Value {
        Value::tuple(vec![Value::Int(r), Value::Int(c)])
    }

    pub fn as_point(&self) -> Option<(i128, i128)> {
        match self {
            Value::Tuple(t) if t.len() == 2 => match (&t[0], &t[1]) {
                (Value::Int(r), Value::Int(c)) => Some((*r, *c)),
                _ => None,
            },
            _ => None,
        }
    }

    /// How a value looks inside a collection (strings and chars quoted).
    pub fn repr(&self) -> String {
        match self {
            Value::Str(s) => format!("{s:?}"),
            Value::Char(c) => format!("{:?}", *c as char),
            _ => self.to_string(),
        }
    }

    /// Could these two values have the same type? Used to reject `==`, `in`
    /// and `count(x)` across types. There's no type checker, so containers
    /// are judged by kind plus one sample element, like signature checks.
    pub fn same_type(&self, other: &Value) -> bool {
        fn sample<'a>(mut a: impl Iterator<Item = &'a Value>, mut b: impl Iterator<Item = &'a Value>) -> bool {
            match (a.next(), b.next()) {
                (Some(x), Some(y)) => x.same_type(y),
                _ => true,
            }
        }
        match (self, other) {
            (Value::Unit, Value::Unit)
            | (Value::Int(_), Value::Int(_))
            | (Value::Bool(_), Value::Bool(_))
            | (Value::Char(_), Value::Char(_))
            | (Value::Str(_), Value::Str(_))
            | (Value::Range(_), Value::Range(_)) => true,
            (Value::Tuple(a), Value::Tuple(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.same_type(y)),
            (Value::List(a), Value::List(b)) | (Value::Stack(a), Value::Stack(b)) => sample(a.iter(), b.iter()),
            (Value::Set(a), Value::Set(b)) => sample(a.iter(), b.iter()),
            (Value::Queue(a), Value::Queue(b)) => sample(a.iter(), b.iter()),
            (Value::Grid(a), Value::Grid(b)) => sample(a.cells.iter(), b.cells.iter()),
            (Value::Map(a), Value::Map(b)) => sample(a.map.keys(), b.map.keys()) && sample(a.map.values(), b.map.values()),
            (Value::Record(da, _), Value::Record(db, _)) => Rc::ptr_eq(&da.decl, &db.decl),
            _ => false,
        }
    }

    /// Total order used by `<`, `min`, `max` and sorting.
    pub fn compare(&self, other: &Value) -> Option<Ordering> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
            (Value::Char(a), Value::Char(b)) => Some(a.cmp(b)),
            (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
            (Value::Tuple(a), Value::Tuple(b)) | (Value::List(a), Value::List(b)) => {
                for (x, y) in a.iter().zip(b.iter()) {
                    match x.compare(y)? {
                        Ordering::Equal => {}
                        o => return Some(o),
                    }
                }
                Some(a.len().cmp(&b.len()))
            }
            // Variants in declaration order, then field by field.
            (Value::Record(da, a), Value::Record(db, b)) if Rc::ptr_eq(&da.decl, &db.decl) => match da.index.cmp(&db.index) {
                Ordering::Equal => {
                    for (x, y) in a.iter().zip(b.iter()) {
                        match x.compare(y)? {
                            Ordering::Equal => {}
                            o => return Some(o),
                        }
                    }
                    Some(Ordering::Equal)
                }
                o => Some(o),
            },
            _ => None,
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Unit, Value::Unit) => true,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Char(a), Value::Char(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Tuple(a), Value::Tuple(b)) | (Value::List(a), Value::List(b)) | (Value::Stack(a), Value::Stack(b)) => a == b,
            (Value::Set(a), Value::Set(b)) => a == b,
            (Value::Map(a), Value::Map(b)) => a.map == b.map,
            (Value::Queue(a), Value::Queue(b)) => a == b,
            (Value::Grid(a), Value::Grid(b)) => a.rows == b.rows && a.cols == b.cols && a.cells == b.cells,
            (Value::Range(a), Value::Range(b)) => a == b,
            (Value::Record(da, a), Value::Record(db, b)) => da.same(db) && a == b,
            _ => false,
        }
    }
}

impl Eq for Value {}

impl Hash for Value {
    fn hash<H: Hasher>(&self, h: &mut H) {
        std::mem::discriminant(self).hash(h);
        match self {
            Value::Int(n) => n.hash(h),
            Value::Bool(b) => b.hash(h),
            Value::Char(c) => c.hash(h),
            Value::Str(s) => s.hash(h),
            Value::Tuple(items) | Value::List(items) | Value::Stack(items) => items.hash(h),
            Value::Queue(items) => items.hash(h),
            Value::Grid(g) => {
                g.rows.hash(h);
                g.cols.hash(h);
                g.cells.hash(h);
            }
            Value::Record(def, fields) => {
                def.name().hash(h);
                fields.hash(h);
            }
            _ => {}
        }
    }
}

fn join(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(", ")
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Unit => write!(f, "()"),
            Value::Int(n) => write!(f, "{n}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Char(c) => write!(f, "{}", *c as char),
            Value::Str(s) => write!(f, "{s}"),
            Value::Tuple(t) => write!(f, "({})", join(t.iter().map(Value::repr))),
            Value::List(l) => write!(f, "[{}]", join(l.iter().map(Value::repr))),
            Value::Set(s) => write!(f, "Set({})", join(s.iter().map(Value::repr))),
            Value::Map(m) => write!(f, "Map({})", join(m.map.iter().map(|(k, v)| format!("{}: {}", k.repr(), v.repr())))),
            Value::Queue(q) => write!(f, "Queue({})", join(q.iter().map(Value::repr))),
            Value::Stack(s) => write!(f, "Stack({})", join(s.iter().map(Value::repr))),
            Value::MinQueue(q) => write!(f, "MinQueue({} items)", q.heap.len()),
            Value::Grid(g) => {
                for r in 0..g.rows {
                    if r > 0 {
                        writeln!(f)?;
                    }
                    for c in 0..g.cols {
                        write!(f, "{}", g.cells[g.idx(r, c)])?;
                    }
                }
                Ok(())
            }
            Value::Range(r) => {
                let (start, end) = **r;
                write!(f, "{}..{}", start.map(|n| n.to_string()).unwrap_or_default(), end.map(|n| n.to_string()).unwrap_or_default())
            }
            Value::Chain(_) => write!(f, "<chain>"),
            Value::Func(func) => write!(f, "<fun {}>", func.decl.name),
            Value::Lambda(_) => write!(f, "<lambda>"),
            // Printed the way it's built: `Addx(n = 3)`, `Noop`.
            Value::Record(def, fields) => {
                let v = def.variant();
                if v.fields.is_empty() {
                    return write!(f, "{}", v.name);
                }
                write!(f, "{}({})", v.name, join(v.fields.iter().zip(fields.iter()).map(|(p, x)| format!("{} = {}", p.name, x.repr()))))
            }
            Value::Ctor(def) => write!(f, "<constructor {}>", def.name()),
            Value::Missing => write!(f, "<missing>"),
        }
    }
}
