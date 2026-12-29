//! Finds a proof that a requirement holds on the parts of a file, and writes it out for the logic
//! in geo/. If it does not hold, it looks for a proof of the opposite.
//!   geo PART.txt REQUIREMENT.req SECONDS OUT.antt      (SECONDS = say: only writes down what it would ask)
//! What has to be right here: `read_part` (the part as polynomial pieces) and `Reader` (the
//! requirement as a formula). The search is not trusted: the logic checks what it finds.
use num_bigint::BigInt;
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::fmt::Write;
use std::time::Instant;

const UNIT: f64 = 1e6; // places are whole numbers of 1e-6 mm
const DIR: f64 = 1048576.0; // directions have length about 2^20
const FINE: u32 = 40; // coefficients are rounded to 2^-40 of a unit: the divisor scales places near 10^9
const CUTS: u32 = 24; // a piece can be halved this often along each variable
const NUMBER: i128 = 1_000_000; // plain numbers in a range are whole numbers of a millionth

// ---- requirements
/// `Of(point, quantity)`: every point brought in has a number of its own.
#[derive(Clone, Debug, PartialEq)]
enum T { Of(usize, usize), Lit(Whole), Plus(Box<T>, Box<T>), Times(Box<T>, Box<T>), Minus(Box<T>), Square(Box<T>) }
/// A whole number of any size, and about how much it is.
#[derive(Clone, Debug, PartialEq)]
struct Whole(BigInt, f64);
/// A term worth `den` times what was written. `unit`: how often mm, and how often the
/// direction of each point, is multiplied in; None for 0, which goes with anything.
#[derive(Clone)]
struct S { t: T, den: BigInt, unit: Option<Vec<i32>> }
#[derive(Clone)]
enum V { S(S), V([S; 3]) }
/// What a point runs over: a body's surface, the same with its area for a direction, or numbers.
#[derive(Clone, PartialEq, Debug)]
enum On { Body(usize), Area(usize), Range(i128, i128) }
#[derive(Clone, Debug)]
enum F { Pos(T), Non(T), Both(Box<F>, Box<F>), Either(Box<F>, Box<F>), Every(usize, usize, Box<F>), Some(usize, usize, Box<F>), Total { v: usize, on: usize, p: usize, t: T, f: Box<F> } }

fn lit(n: impl Into<BigInt>) -> T { let n = n.into(); let f = n.to_string().parse().unwrap(); T::Lit(Whole(n, f)) }
fn is(t: &T, n: i32) -> bool { matches!(t, T::Lit(a) if a.0 == n.into()) }
fn grow(s: S, k: BigInt) -> T { if k == 1.into() { s.t } else if let T::Lit(a) = s.t { lit(a.0 * k) } else { T::Times(Box::new(lit(k)), Box::new(s.t)) } }
fn gcd(a: &BigInt, b: &BigInt) -> BigInt { if *b == 0.into() { a.magnitude().clone().into() } else { gcd(b, &(a % b)) } }
fn trimmed(mut v: Vec<i32>) -> Vec<i32> { while v.last() == Some(&0) { v.pop(); } v }
fn add(a: S, b: S) -> S {
    let den = &a.den / gcd(&a.den, &b.den) * &b.den;
    let (x, y) = (&den / &a.den, &den / &b.den);
    let unit = match (a.unit.clone(), b.unit.clone()) { (Some(a), Some(b)) => { assert!(a == b, "units do not match: mm, or the length of a direction, on one side only"); Some(a) } (a, b) => a.or(b) };
    S { t: match (grow(a, x), grow(b, y)) { (z, t) | (t, z) if is(&z, 0) => t, (T::Lit(a), T::Lit(b)) => lit(a.0 + b.0), (a, b) => T::Plus(Box::new(a), Box::new(b)) }, den, unit }
}
fn mul(a: S, b: S) -> S {
    let unit = a.unit.zip(b.unit).map(|(a, b)| trimmed((0..a.len().max(b.len())).map(|i| a.get(i).unwrap_or(&0) + b.get(i).unwrap_or(&0)).collect()));
    let t = match (a.t, b.t) { (T::Lit(a), T::Lit(b)) => lit(a.0 * b.0), (z, _) | (_, z) if is(&z, 0) => lit(0), (o, t) | (t, o) if is(&o, 1) => t, (a, b) => if a == b { T::Square(Box::new(a)) } else { T::Times(Box::new(a), Box::new(b)) } };
    let den = a.den * b.den;
    if let T::Lit(n) = t { let g = gcd(&n.0, &den); return S { t: lit(n.0 / &g), den: den / g, unit }; }
    S { t, den, unit }
}
fn neg(a: S) -> S { S { t: match a.t { T::Lit(n) => lit(-n.0), T::Minus(t) => *t, t => T::Minus(Box::new(t)) }, ..a } }
fn dot(a: &[S; 3], b: &[S; 3]) -> S { let m = |k: usize| mul(a[k].clone(), b[k].clone()); add(add(m(0), m(1)), m(2)) }
fn both(a: F, b: F) -> F { F::Both(Box::new(a), Box::new(b)) }
/// "or", with "every" and "total" (and an "and" that holds one) moved outside it.
fn either(a: F, b: F) -> F {
    fn moves(f: &F) -> bool { match f { F::Every(..) | F::Total { .. } => true, F::Both(a, b) => moves(a) || moves(b), _ => false } }
    let (a, b) = if moves(&b) && !moves(&a) { (b, a) } else { (a, b) };
    match a {
        F::Every(v, on, f) => F::Every(v, on, Box::new(either(*f, b))),
        F::Total { v, on, p, t, f } => F::Total { v, on, p, t, f: Box::new(either(*f, b)) },
        F::Both(x, y) if moves(&x) || moves(&y) => both(either(*x, b.clone()), either(*y, b)),
        a => F::Either(Box::new(a), Box::new(b)),
    }
}
fn not(f: &F) -> F {
    match f {
        F::Pos(t) => F::Non(minus(t)),
        F::Non(t) => F::Pos(minus(t)),
        F::Both(a, b) => either(not(a), not(b)),
        F::Either(a, b) => both(not(a), not(b)),
        F::Every(v, on, f) => F::Some(*v, *on, Box::new(not(f))),
        F::Some(v, on, f) => F::Every(*v, *on, Box::new(not(f))),
        // there is one total, so what is not true of it is false of it
        F::Total { v, on, p, t, f } => F::Total { v: *v, on: *on, p: *p, t: t.clone(), f: Box::new(not(f)) },
    }
}
fn minus(t: &T) -> T { if let T::Minus(t) = t { (**t).clone() } else { T::Minus(Box::new(t.clone())) } }

/// A requirement file is a list of `require FORMULA`. A formula:
///   every p q on 1: F      some p on 2: F      every t from 0 to 1: F
///   total V = E over p on 1: F       let d = E: F
///   F and F   F or F   not F   F implies F   E <= E (also < > >= =, and E <= E < E)
/// An expression has + - * ^ dot cross x y z n(p) area(p) (only in a total), numbers, and mm.
struct Reader { w: Vec<String>, i: usize, names: Vec<(String, V)>, on: Vec<On>, points: Vec<String> }
const WORDS: [&str; 14] = ["and", "or", "not", "implies", "every", "some", "total", "let", "<", "<=", ">", ">=", "=", ":"];
impl Reader {
    fn new(text: &str) -> Reader {
        let mut s: String = text.lines().map(|l| l.split('#').next().unwrap()).collect::<Vec<_>>().join(" ");
        for c in ["(", ")", ",", "+", "-", "*", "/", "^", ":", "<", ">", "="] { s = s.replace(c, &format!(" {c} ")); }
        s = s.replace("<  =", "<=").replace(">  =", ">=");
        Reader { w: s.split_whitespace().map(String::from).collect(), i: 0, names: vec![], on: vec![], points: vec![] }
    }
    fn peek(&self) -> &str { self.w.get(self.i).map_or("", |s| s) }
    fn take(&mut self) -> String { self.i += 1; self.w.get(self.i - 1).expect("the requirement stops too early").clone() }
    fn want(&mut self, s: &str) { let t = self.take(); assert!(t == s, "expected {s}, found {t}"); }
    fn is(&mut self, s: &str) -> bool { let y = self.peek() == s; self.i += y as usize; y }

    fn part(&mut self, on: On) -> usize { self.on.iter().position(|o| *o == on).unwrap_or_else(|| { self.on.push(on); self.on.len() - 1 }) }
    fn body(&mut self) -> usize { if self.is("on") { self.take().parse().expect("a body's number") } else { 1 } }
    fn point(&mut self, name: &str, area: bool) -> usize {
        let k = self.points.len();
        self.points.push(name.into());
        let mut dir = vec![0; k + 2]; dir[k + 1] = 1;
        let of = |a: usize, unit: Vec<i32>| V::V([0, 1, 2].map(|i| S { t: T::Of(k, a + i), den: 1.into(), unit: Some(unit.clone()) }));
        self.names.push((name.into(), of(0, vec![1])));
        self.names.push((if area { format!("area {name}") } else { format!("n {name}") }, of(3, if area { vec![2] } else { dir })));
        k
    }
    fn formula(&mut self) -> F {
        let a = self.or();
        if self.is("implies") { let b = self.formula(); return either(not(&a), b); }
        a
    }
    fn or(&mut self) -> F { let mut a = self.and(); while self.is("or") { a = either(a, self.and()); } a }
    fn and(&mut self) -> F { let mut a = self.one(); while self.is("and") { a = both(a, self.one()); } a }
    fn one(&mut self) -> F {
        let known = self.names.len();
        match self.peek() {
            "not" => { self.take(); let f = self.one(); not(&f) }
            "every" | "some" => {
                let every = self.take() == "every";
                let mut names = vec![];
                while !["on", "from", ":"].contains(&self.peek()) { names.push(self.take()); }
                let wrap = |v: Vec<(usize, usize)>, f: F| v.into_iter().rev().fold(f, |f, (v, on)| if every { F::Every(v, on, Box::new(f)) } else { F::Some(v, on, Box::new(f)) });
                let v = if self.is("from") {
                    let a = self.number(); self.want("to"); let b = self.number();
                    assert!(a.unit.is_none() || b.unit.is_none() || a.unit == b.unit, "the ends of a range have different units");
                    let unit = a.unit.clone().or(b.unit.clone()).unwrap_or_default();
                    let den = &a.den / gcd(&a.den, &b.den) * &b.den * if unit.is_empty() { NUMBER } else { 1 };
                    let at = |s: &S| { let T::Lit(n) = &s.t else { panic!("the ends of a range are plain numbers") }; i128::try_from(&n.0 * (&den / &s.den)).expect("the ends of a range are too large") };
                    let (lo, hi) = (at(&a), at(&b));
                    assert!(lo <= hi, "the range is empty");
                    let on = self.part(On::Range(lo, hi));
                    names.iter().map(|n| { let k = self.points.len(); self.points.push(n.clone()); self.names.push((n.clone(), V::S(S { t: T::Of(k, 0), den: den.clone(), unit: Some(unit.clone()) }))); (k, on) }).collect()
                } else {
                    let b = self.body(); let on = self.part(On::Body(b));
                    names.iter().map(|n| (self.point(n, false), on)).collect()
                };
                self.want(":");
                let f = self.formula();
                self.names.truncate(known);
                wrap(v, f)
            }
            "total" => {
                self.take();
                let name = self.take(); self.want("=");
                // the expression speaks of a point that is named after it
                let from = self.i;
                while self.peek() != "over" { self.take(); }
                self.take();
                let point = self.take(); let b = self.body(); let on = self.part(On::Area(b));
                self.want(":");
                let to = self.i;
                let p = self.point(&point, true);
                self.i = from;
                let V::S(e) = self.sum() else { panic!("a total is of a number") };
                self.want("over");
                self.i = to;
                self.names.truncate(known);
                let v = self.points.len(); self.points.push(name.clone());
                self.names.push((name, V::S(S { t: T::Of(v, 0), den: e.den << (2 * CUTS), unit: e.unit })));
                let f = self.formula();
                self.names.truncate(known);
                F::Total { v, on, p, t: e.t, f: Box::new(f) }
            }
            "let" => {
                self.take();
                let name = self.take(); self.want("="); let e = self.sum(); self.want(":");
                self.names.push((name, e));
                let f = self.formula();
                self.names.truncate(known);
                f
            }
            "(" => {
                let (mut depth, mut j, mut logic) = (0, self.i, false);
                loop {
                    let w = self.w.get(j).expect("a ( is not closed");
                    depth += (w == "(") as i32 - (w == ")") as i32;
                    logic |= WORDS.contains(&w.as_str());
                    j += 1;
                    if depth == 0 { break; }
                }
                if !logic { return self.compare(); }
                self.take(); let f = self.formula(); self.want(")"); f
            }
            _ => self.compare(),
        }
    }
    fn compare(&mut self) -> F {
        let mut a = self.sum();
        let mut out: Option<F> = None;
        while ["<", "<=", ">", ">=", "="].contains(&self.peek()) {
            let op = self.take();
            let b = self.sum();
            let (V::S(x), V::S(y)) = (&a, &b) else { panic!("vectors cannot be compared") };
            let less = |x: &S, y: &S| add(y.clone(), neg(x.clone())).t;
            let f = match op.as_str() { "<" => F::Pos(less(x, y)), "<=" => F::Non(less(x, y)), ">" => F::Pos(less(y, x)), ">=" => F::Non(less(y, x)), _ => both(F::Non(less(x, y)), F::Non(less(y, x))) };
            out = Some(match out { None => f, Some(g) => both(g, f) });
            a = b;
        }
        out.unwrap_or_else(|| panic!("a comparison is missing before {:?}", self.peek()))
    }

    fn sum(&mut self) -> V {
        let mut a = self.product();
        while ["+", "-"].contains(&self.peek()) {
            let minus = self.take() == "-";
            let b = self.product();
            let f = |a: S, b: S| add(a, if minus { neg(b) } else { b });
            a = match (a, b) {
                (V::S(a), V::S(b)) => V::S(f(a, b)),
                (V::V([a, b, c]), V::V([x, y, z])) => V::V([f(a, x), f(b, y), f(c, z)]),
                _ => panic!("a vector and a number cannot be added"),
            };
        }
        a
    }
    fn product(&mut self) -> V {
        let mut a = self.power();
        loop {
            if self.is("/") {
                let V::S(S { t: T::Lit(n), den, unit }) = self.power() else { panic!("only a plain number can be divided by; multiply it to the other side") };
                assert!(n.0 != 0.into() && unit.is_none_or(|u| u.is_empty()), "only a plain number can be divided by");
                let b = S { t: lit(if n.1 < 0.0 { -den } else { den }), den: n.0.magnitude().clone().into(), unit: Some(vec![]) };
                a = match a { V::S(a) => V::S(mul(a, b)), V::V(v) => V::V(v.map(|x| mul(x, b.clone()))) };
                continue;
            }
            if !self.is("*") { return a; }
            let b = self.power();
            a = match (a, b) {
                (V::S(a), V::S(b)) => V::S(mul(a, b)),
                (V::S(a), V::V(v)) | (V::V(v), V::S(a)) => V::V(v.map(|x| mul(a.clone(), x))),
                _ => panic!("two vectors: say dot or cross"),
            };
        }
    }
    fn power(&mut self) -> V {
        let a = self.atom();
        if !self.is("^") { return a; }
        let n: u32 = self.take().parse().expect("a whole number after ^");
        let V::S(a) = a else { panic!("a power of a vector") };
        V::S((1..n).fold(a.clone(), |s, _| mul(s, a.clone())))
    }
    fn vector(&mut self) -> [S; 3] { let V::V(v) = self.sum() else { panic!("a vector is needed here") }; v }
    fn number(&mut self) -> S { let V::S(s) = self.sum() else { panic!("a number is needed here") }; s }
    fn atom(&mut self) -> V {
        let t = self.take();
        if t == "-" { return match self.power() { V::S(a) => V::S(neg(a)), V::V(v) => V::V(v.map(neg)) }; }
        if t == "(" {
            let a = self.sum();
            if self.is(",") {
                let b = self.number(); self.want(","); let c = self.number(); self.want(")");
                let V::S(a) = a else { panic!("a vector is three numbers") };
                return V::V([a, b, c]);
            }
            self.want(")"); return a;
        }
        if t.starts_with(|c: char| c.is_ascii_digit()) {
            let (w, f) = t.split_once('.').unwrap_or((&t, ""));
            let (mut n, mut den) = (format!("{w}{f}").parse::<BigInt>().unwrap(), BigInt::from(10).pow(f.len() as u32));
            let mut unit = vec![];
            if self.is("mm") {
                let k = if self.is("^") { self.take().parse::<u32>().expect("a whole number after mm^") } else { 1 };
                n *= BigInt::from(UNIT as i64).pow(k); unit = vec![k as i32];
            }
            let g = gcd(&n, &den); n /= &g; den /= g;
            let unit = (n != 0.into()).then_some(unit);
            return V::S(S { t: lit(n), den, unit });
        }
        let find = |r: &Reader, n: &str| r.names.iter().rev().find(|(m, _)| m == n).map(|(_, v)| v.clone());
        if let Some(v) = find(self, &t) { return v; }
        assert!(self.peek() == "(", "unknown name {t}");
        self.want("(");
        let r = match t.as_str() {
            "n" | "area" => { let p = self.take(); find(self, &format!("{t} {p}")).unwrap_or_else(|| panic!("{t}({p}): {}", if t == "n" { "n takes a point brought in by every or some" } else { "area takes the point of a total" })) }
            // the direction as three plain numbers whose squares add up to 1
            "unit" => { let p = self.take(); let Some(V::V(v)) = find(self, &format!("n {p}")) else { panic!("unit({p}): unit takes a point brought in by every or some") }; V::V(v.map(|x| S { den: x.den * BigInt::from(DIR as i64), unit: Some(vec![]), t: x.t })) }
            "x" | "y" | "z" => { let v = self.vector(); V::S(v[(t.as_bytes()[0] - b'x') as usize].clone()) }
            "dot" => { let a = self.vector(); self.want(","); let b = self.vector(); V::S(dot(&a, &b)) }
            "cross" => {
                let a = self.vector(); self.want(","); let b = self.vector();
                V::V([0, 1, 2].map(|i| { let (j, k) = ((i + 1) % 3, (i + 2) % 3); add(mul(a[j].clone(), b[k].clone()), neg(mul(a[k].clone(), b[j].clone()))) }))
            }
            _ => panic!("unknown word {t}"),
        };
        self.want(")");
        r
    }
}

// ---- polynomials in u and v on the unit square
#[derive(Clone, Debug)]
struct P(Vec<Vec<f64>>);
impl P {
    fn num(a: f64) -> P { P(vec![vec![a]]) }
    fn at(&self, u: f64, v: f64) -> f64 { self.0.iter().rev().fold(0.0, |s, r| s * u + r.iter().rev().fold(0.0, |s, c| s * v + c)) }
    fn add(&self, b: &P) -> P {
        let (n, m) = (self.0.len().max(b.0.len()), self.0[0].len().max(b.0[0].len()));
        let g = |p: &P, i: usize, j: usize| p.0.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0.0);
        P((0..n).map(|i| (0..m).map(|j| g(self, i, j) + g(b, i, j)).collect()).collect())
    }
    fn times(&self, k: f64) -> P { P(self.0.iter().map(|r| r.iter().map(|c| c * k).collect()).collect()) }
    fn mul(&self, b: &P) -> P {
        let mut r = vec![vec![0.0; self.0[0].len() + b.0[0].len() - 1]; self.0.len() + b.0.len() - 1];
        for (i, x) in self.0.iter().enumerate() { for (j, x) in x.iter().enumerate() { for (k, y) in b.0.iter().enumerate() { for (l, y) in y.iter().enumerate() { r[i + k][j + l] += x * y; } } } }
        P(r)
    }
    /// self(u(s,t), v(s,t))
    fn compose(&self, u: &P, v: &P) -> P {
        let mut r = P::num(0.0);
        for row in self.0.iter().rev() {
            let mut q = P::num(0.0);
            for c in row.iter().rev() { q = q.mul(v).add(&P::num(*c)); }
            r = r.mul(u).add(&q);
        }
        r.trim()
    }
    fn du(&self) -> P { if self.0.len() < 2 { P(vec![vec![0.0; self.0[0].len()]]) } else { P(self.0[1..].iter().enumerate().map(|(i, r)| r.iter().map(|c| c * (i + 1) as f64).collect()).collect()) } }
    fn flip(&self) -> P { P((0..self.0[0].len()).map(|j| self.0.iter().map(|r| r[j]).collect()).collect()) }
    fn dv(&self) -> P { self.flip().du().flip() }
    fn trim(mut self) -> P {
        let big = self.0.iter().flatten().fold(0.0f64, |a, b| a.max(b.abs())) * 1e-14;
        while self.0.len() > 1 && self.0.last().unwrap().iter().all(|c| c.abs() <= big) { self.0.pop(); }
        while self.0[0].len() > 1 && self.0.iter().all(|r| r.last().unwrap().abs() <= big) { for r in &mut self.0 { r.pop(); } }
        self
    }
    /// The same function on one half: u -> (u + side) / 2, or v.
    fn half(&self, k: usize, side: f64) -> P {
        if k == 1 { return self.flip().half(0, side).flip(); }
        let mut r = self.0.clone();
        let n = r.len();
        for (i, row) in r.iter_mut().enumerate() { for c in row { *c *= 0.5f64.powi(i as i32); } }
        if side == 1.0 { for i in 0..n { for j in (i..n - 1).rev() { for l in 0..r[0].len() { let x = r[j + 1][l]; r[j][l] += x; } } } }
        P(r)
    }
    /// The bound the logic uses (`low` in Box.antt).
    fn low(&self) -> f64 {
        let row = |r: &Vec<f64>| r.iter().rev().fold(0.0, |s: f64, c| c + s.min(0.0));
        self.0.iter().rev().fold(0.0, |s: f64, r| row(r) + s.min(0.0))
    }
}

/// Place over `w`, direction over `s`.
#[derive(Clone)]
struct Piece { q: [P; 6], w: P, s: P }
impl Piece { fn mid(&self) -> [f64; 6] { std::array::from_fn(|a| self.q[a].at(0.5, 0.5) / if a < 3 { &self.w } else { &self.s }.at(0.5, 0.5)) } }

type Id = usize;
/// A place: an uncut piece, and how far along each of its variables.
type Spot = (Id, [f64; 2]);
/// `mid`: a point that is on the piece, to catch failures by.
/// `wide`: the range of a total, which has no hull.
/// `lean`: how each quantity runs along the cell: a range for what is not flat, and two slopes (over half the cell).
struct Node { up: Id, lean: Option<Lean>, wide: Option<(f64, f64)>, mid: Option<[f64; 6]>, spot: Option<Spot>, hull: [[i128; 2]; 6], kids: Option<(Id, Id)>, cell: Option<Cell>, cut: Option<(usize, u32)> }
type Lean = Box<[[i128; 4]; 6]>;
/// `q`: the piece in a form that is quick to halve, if it is small enough.
#[derive(Clone)]
struct Cell { p: Option<Piece>, q: Option<Tight>, left: [u32; 2] }
impl Cell { fn new(p: Piece, left: [u32; 2]) -> Cell { Cell { q: Quick::new(&p).map(|q| q.tight()), p: Some(p), left } } }

/// A polynomial of degree at most 3 in each variable. What it does is the same as what P does, without asking for memory.
#[derive(Clone, Copy)]
struct Q([[f64; 4]; 4]);
impl Q {
    fn new(p: &P, most: usize) -> Option<Q> {
        if p.0.len() > most || p.0[0].len() > most { return None; }
        let mut c = [[0.0; 4]; 4];
        for (i, r) in p.0.iter().enumerate() { for (j, x) in r.iter().enumerate() { c[i][j] = *x; } }
        Some(Q(c))
    }
    fn at(&self, u: f64, v: f64) -> f64 { self.0.iter().rev().fold(0.0, |s, r| s * u + r.iter().rev().fold(0.0, |s, c| s * v + c)) }
    fn low(&self) -> f64 { self.0.iter().rev().fold(0.0, |s: f64, r| r.iter().rev().fold(0.0, |s: f64, c| c + s.min(0.0)) + s.min(0.0)) }
    fn with(&self, f: impl Fn(usize, usize) -> f64) -> Q { Q(std::array::from_fn(|i| std::array::from_fn(|j| self.0[i][j] + f(i, j)))) }
    fn flip(&self) -> Q { Q(std::array::from_fn(|i| std::array::from_fn(|j| self.0[j][i]))) }
    fn half(&self, k: usize, side: f64) -> Q {
        if k == 1 { return self.flip().half(0, side).flip(); }
        let mut r = self.0;
        for (row, x) in r.iter_mut().zip([1.0, 0.5, 0.25, 0.125]) { for c in row { *c *= x; } }
        if side == 1.0 { for i in 0..4 { for j in (i..3).rev() { for l in 0..4 { let x = r[j + 1][l]; r[j][l] += x; } } } }
        Q(r)
    }
    /// Its slopes in the middle.
    fn slopes(&self) -> [f64; 2] {
        let one = |r: [f64; 4]| r[1] + r[2] + 0.75 * r[3];
        let mid = |r: [f64; 4]| r[0] + 0.5 * r[1] + 0.25 * r[2] + 0.125 * r[3];
        [one(self.0.map(mid)), mid(self.0.map(one))]
    }
    fn sum(&self) -> f64 { self.0.iter().flatten().map(|c| c.abs()).sum() }
    fn flat(&self) -> bool { self.0.iter().flatten().skip(1).all(|c| *c == 0.0) }
}
/// The same with its zeros left out, to keep.
#[derive(Clone)]
struct Tight(Box<[f64]>, [(u8, u8); 8]);
impl Tight {
    fn loose(&self) -> Quick {
        let mut c = self.0.iter();
        let all: [Q; 8] = self.1.map(|(n, m)| { let mut q = [[0.0; 4]; 4]; for r in q.iter_mut().take(n as usize) { for x in r.iter_mut().take(m as usize) { *x = *c.next().unwrap(); } } Q(q) });
        Quick { q: std::array::from_fn(|a| all[a]), w: all[6], s: all[7] }
    }
}
#[derive(Clone)]
struct Quick { q: [Q; 6], w: Q, s: Q }
impl Quick {
    fn new(p: &Piece) -> Option<Quick> {
        let mut q = [Q([[0.0; 4]; 4]); 6];
        for a in 0..6 { q[a] = Q::new(&p.q[a], 4)?; }
        Some(Quick { q, w: Q::new(&p.w, 3)?, s: Q::new(&p.s, 3)? })
    }
    fn tight(&self) -> Tight {
        let all: [&Q; 8] = std::array::from_fn(|a| if a < 6 { &self.q[a] } else if a == 6 { &self.w } else { &self.s });
        let size = all.map(|q| { let far = |f: &dyn Fn(usize) -> bool| (0..4).rev().find(|&i| f(i)).map_or(1, |i| i as u8 + 1); (far(&|i| q.0[i].iter().any(|x| *x != 0.0)), far(&|j| q.0.iter().any(|r| r[j] != 0.0))) });
        Tight(all.iter().zip(size).flat_map(|(q, (n, m))| q.0.iter().take(n as usize).flat_map(move |r| r[..m as usize].iter().copied())).collect(), size)
    }
    fn over(&self, a: usize) -> &Q { if a < 3 { &self.w } else { &self.s } }
    fn half(&self, k: usize, side: f64) -> Quick { Quick { q: std::array::from_fn(|a| self.q[a].half(k, side)), w: self.w.half(k, side), s: self.s.half(k, side) } }
    fn mid(&self) -> [f64; 6] { std::array::from_fn(|a| self.q[a].at(0.5, 0.5) / self.over(a).at(0.5, 0.5)) }
    /// As `hull` below.
    fn hull(&self, around: &[[i128; 2]; 6]) -> Option<[[i128; 2]; 6]> {
        let mut h = [[0; 2]; 6];
        for (a, h) in h.iter_mut().enumerate() {
            let (q, w) = (&self.q[a], self.over(a));
            let wm = w.low();
            if wm <= 0.01 { return None; }
            if q.flat() && w.flat() {
                let (q, w) = (whole(q.0[0][0]), whole(w.0[0][0]));
                *h = [q.div_euclid(w), -(-q).div_euclid(w)];
                continue;
            }
            let (mid, big) = (q.at(0.5, 0.5) / w.at(0.5, 0.5), q.sum());
            let side = |sign: f64, least: i128| {
                let less = |lo: f64| Q(std::array::from_fn(|i| std::array::from_fn(|j| sign * q.0[i][j] - lo * w.0[i][j]))).low();
                let mut lo = sign * mid;
                for _ in 0..40 { let e = less(lo); if e >= 0.0 { break; } lo += e / wm - 0.01; }
                let lo = (lo - 1.0 - 1e-11 * big / wm).floor() as i128;
                if lo < least && less(least as f64) >= 1e-11 * big { least } else { lo }
            };
            *h = [side(1.0, around[a][0]), -side(-1.0, -around[a][1])];
        }
        Some(h)
    }
    /// As `lean` below.
    fn lean(&self) -> Lean {
        Box::new(std::array::from_fn(|a| {
            let (n, d) = (&self.q[a], self.over(a));
            let (n0, d0) = (n.at(0.5, 0.5), d.at(0.5, 0.5)); let f = n0 / d0;
            let (sn, sd) = (n.slopes(), d.slopes());
            // as they will be written: the range below is then right for the very slopes the logic is given
            let (x, y) = (even((sn[0] - f * sd[0]) / d0, 0), even((sn[1] - f * sd[1]) / d0, 0));
            let big = n.sum() / d0; let dm = d.low().max(0.01 * d0);
            let get = |i: usize, j: usize| d.0[i][j];
            // n less (x u + y v) d
            let rest = n.with(|i, j| -(if i > 0 { x * get(i - 1, j) } else { 0.0 } + if j > 0 { y * get(i, j - 1) } else { 0.0 }));
            let side = |sign: f64| {
                let mut c = f * sign;
                for _ in 0..60 {
                    let t = c - sign * 0.5 * (x + y);
                    let e = Q(std::array::from_fn(|i| std::array::from_fn(|j| sign * rest.0[i][j] - t * d.0[i][j]))).low();
                    if e >= 1e-13 * big * d0 { break; }
                    c += e / dm - 2e-13 * big;
                }
                sign * (c - 1e-11 * big)
            };
            [(side(1.0) - 4.0).floor() as i128, (side(-1.0) + 4.0).ceil() as i128, (x / 2.0).round() as i128, (y / 2.0).round() as i128]
        }))
    }
}

fn whole(c: f64) -> i128 { (c * (1u64 << FINE) as f64).round() as i128 }
/// Rounded so that it stays within `around`, the hull of what this was cut from, where that can be shown.
fn hull(p: &Piece, around: Option<&[[i128; 2]; 6]>) -> Option<[[i128; 2]; 6]> {
    let mut h = [[0; 2]; 6];
    for (a, h) in h.iter_mut().enumerate() {
        let (q, w) = (&p.q[a], if a < 3 { &p.w } else { &p.s });
        if w.low() <= 0.01 { return None; }
        if q.0.len() * q.0[0].len() * w.0.len() * w.0[0].len() == 1 {
            let (q, w) = (whole(q.0[0][0]), whole(w.0[0][0]));
            *h = [q.div_euclid(w), -(-q).div_euclid(w)];
            continue;
        }
        let side = |q: &P, least: i128| {
            let mut lo = q.at(0.5, 0.5) / w.at(0.5, 0.5);
            let wm = w.low();
            for _ in 0..40 {
                let e = q.add(&w.times(-lo)).low();
                if e >= 0.0 { break; }
                lo += e / wm - 0.01;
            }
            // the coefficients are rounded when written down
            let big: f64 = q.0.iter().flatten().map(|c| c.abs()).sum();
            let lo = (lo - 1.0 - 1e-11 * big / wm).floor() as i128;
            if lo < least && q.add(&w.times(-least as f64)).low() >= 1e-11 * big { least } else { lo }
        };
        let [least, most] = around.map_or([i128::MIN / 4; 2], |h| [h[a][0], -h[a][1]]);
        *h = [side(q, least), -side(&q.times(-1.0), most)];
    }
    Some(h)
}
fn lean(p: &Piece) -> Lean {
    Box::new(std::array::from_fn(|a| {
        let s = slab(p.q[a].clone(), if a < 3 { p.w.clone() } else { p.s.clone() }, 0.0, [0; 2]);
        [(s.low[0] - 4.0).floor() as i128, (s.high[0] + 4.0).ceil() as i128, (s.low[1] / 2.0).round() as i128, (s.low[2] / 2.0).round() as i128]
    }))
}
fn join(a: &[[i128; 2]; 6], b: &[[i128; 2]; 6]) -> [[i128; 2]; 6] { std::array::from_fn(|k| [a[k][0].min(b[k][0]), a[k][1].max(b[k][1])]) }

impl Node {
    /// A quantity of the point that is `i`th, for `slant`.
    fn run(&self, a: usize, i: usize) -> (R, usize, [f64; 2]) {
        if let Some(l) = &self.lean { let l = l[a]; return ((l[0] as f64, l[1] as f64), i, [l[2] as f64, l[3] as f64]); }
        (self.wide.unwrap_or((self.hull[a][0] as f64, self.hull[a][1] as f64)), i, [0.0; 2])
    }
}
struct Frames { n: Vec<Node> }
impl Frames {
    fn tree(&mut self, ids: &mut [Id]) -> Id {
        if ids.len() == 1 { return ids[0]; }
        let mid = |n: &Node, k: usize| n.hull[k][0] + n.hull[k][1];
        let far = |k: usize| {
            let v = ids.iter().map(|&i| mid(&self.n[i], k));
            (v.clone().max().unwrap() - v.min().unwrap()) as f64 * if k < 3 { 1.0 } else { 8e6 / DIR }
        };
        let k = (0..6).max_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap();
        ids.sort_by_key(|&i| mid(&self.n[i], k));
        let (a, b) = ids.split_at_mut(ids.len() / 2);
        let (a, b) = (self.tree(a), self.tree(b));
        self.n.push(Node { up: Id::MAX, lean: None, wide: None, mid: None, spot: None, hull: join(&self.n[a].hull, &self.n[b].hull), kids: Some((a, b)), cell: None, cut: None });
        let up = self.n.len() - 1;
        (self.n[a].up, self.n[b].up) = (up, up);
        up
    }
    /// Makes every hull hold the hulls inside it. Says whether any had to grow.
    fn settle(&mut self, i: Id) -> bool {
        let Some((a, b)) = self.n[i].kids else { return false };
        let below = self.settle(a) | self.settle(b);
        let h = join(&self.n[i].hull, &join(&self.n[a].hull, &self.n[b].hull));
        let grew = h != self.n[i].hull;
        self.n[i].hull = h;
        grew || below
    }
    fn halves(&self, i: Id, k: usize) -> Option<[Node; 2]> {
        let c = self.n[i].cell.as_ref()?;
        if c.left[k] == 0 { return None; }
        let mut left = c.left; left[k] -= 1;
        let (home, at) = self.n[i].spot?;
        let half = |side: f64| {
            let mut at = at; at[k] += (side - 0.5) * 0.5f64.powi((CUTS - left[k]) as i32);
            if let Some(q) = &c.q {
                let q = q.loose().half(k, side);
                return Some(Node { up: Id::MAX, lean: Some(q.lean()), wide: None, mid: Some(q.mid()), spot: Some((home, at)), hull: q.hull(&self.n[i].hull)?, kids: None, cell: Some(Cell { p: None, q: Some(q.tight()), left }), cut: None });
            }
            let c = c.p.as_ref()?;
            let f = |p: &P| p.half(k, side);
            let p = Piece { q: std::array::from_fn(|a| f(&c.q[a])), w: f(&c.w), s: f(&c.s) };
            Some(Node { up: Id::MAX, lean: Some(lean(&p)), wide: None, mid: Some(p.mid()), spot: Some((home, at)), hull: hull(&p, Some(&self.n[i].hull))?, kids: None, cell: Some(Cell::new(p, left)), cut: None })
        };
        Some([half(0.0)?, half(1.0)?])
    }
    /// The turns taken from `root` to a node.
    fn way(&self, root: Id, mut i: Id) -> Vec<bool> {
        let mut w = vec![];
        while i != root { let up = self.n[i].up; w.push(self.n[up].kids.unwrap().1 == i); i = up; }
        w.reverse(); w
    }
    /// The cell around a place, `level` cuts into its piece, and the way there from `root`.
    fn around(&mut self, root: Id, (home, mut at): Spot, level: u32) -> Option<(Id, Vec<bool>)> {
        fn down(f: &Frames, i: Id, home: Id, path: &mut Vec<bool>) -> bool {
            if i == home { return true; }
            let (Some((a, b)), None) = (f.n[i].kids, f.n[i].cut) else { return false };
            for (c, side) in [(a, false), (b, true)] { path.push(side); if down(f, c, home, path) { return true; } path.pop(); }
            false
        }
        let mut path = vec![];
        if !down(self, root, home, &mut path) { return None; }
        let mut i = home;
        for _ in 0..level {
            let Some((a, b)) = self.open(i, |a, b| -girth(&a.hull) - girth(&b.hull)) else { break };
            let k = self.n[i].cut.unwrap().0;
            let side = at[k] > 0.5;
            at[k] = 2.0 * at[k] - side as u8 as f64;
            path.push(side); i = if side { b } else { a };
        }
        Some((i, path))
    }
    /// The two halves of a node. A piece is cut along whichever variable `gain` likes better.
    fn open(&mut self, i: Id, gain: impl Fn(&Node, &Node) -> f64) -> Option<(Id, Id)> {
        if self.n[i].kids.is_some() { return self.n[i].kids; }
        let mut best: Option<(f64, usize, [Node; 2])> = None;
        for k in 0..2 {
            let Some(h) = self.halves(i, k) else { continue };
            let g = gain(&h[0], &h[1]);
            if best.as_ref().is_none_or(|b| g > b.0) { best = Some((g, k, h)); }
        }
        let (_, k, [a, b]) = best?;
        let h = 1 << (self.n[i].cell.as_ref().unwrap().left[k] - 1);
        let id = self.n.len();
        self.n.push(a); self.n.push(b);
        (self.n[id].up, self.n[id + 1].up) = (i, i);
        let n = &mut self.n[i];
        (n.kids, n.cut, n.cell) = (Some((id, id + 1)), Some((k, h)), None);
        n.kids
    }
}

// ---- looking for a proof (not trusted)
type R = (f64, f64);
fn girth(h: &[[i128; 2]; 6]) -> f64 { h.iter().map(|r| (r[1] - r[0]) as f64).sum() }
fn values(pieces: &[(Id, Piece)], (home, at): Spot) -> [f64; 6] {
    let p = &pieces[pieces.binary_search_by_key(&home, |p| p.0).unwrap()].1;
    std::array::from_fn(|a| p.q[a].at(at[0], at[1]) / if a < 3 { &p.w } else { &p.s }.at(at[0], at[1]))
}
fn range(t: &T, h: &impl Fn(usize, usize) -> R) -> R {
    let prod = |a: R, b: R| { let v = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1]; (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max)) };
    match t {
        T::Of(k, a) => h(*k, *a),
        T::Lit(n) => (n.1, n.1),
        T::Plus(a, b) => { let (a, b) = (range(a, h), range(b, h)); (a.0 + b.0, a.1 + b.1) }
        T::Times(a, b) => prod(range(a, h), range(b, h)),
        T::Minus(a) => { let a = range(a, h); (-a.1, -a.0) }
        T::Square(a) => { let a = range(a, h); let p = prod(a, a); (p.0.max(0.0), p.1) }
    }
}
/// The same as the logic's `slant`: a number in a range, plus slopes times how far along its cell each point is.
/// At most FOUR points; two slopes each.
const FOUR: usize = 4;
type Slant = (R, [f64; 2 * FOUR]);
fn slant(t: &T, h: &impl Fn(usize, usize) -> (R, usize, [f64; 2])) -> Slant {
    let prod = |a: R, b: R| { let v = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1]; (v[0].min(v[1]).min(v[2].min(v[3])), v[0].max(v[1]).max(v[2].max(v[3]))) };
    let sum = |v: &[R]| v.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    match t {
        T::Of(k, a) => { let (r, i, v) = h(*k, *a); let mut s = [0.0; 2 * FOUR]; s[2 * i] = v[0]; s[2 * i + 1] = v[1]; (r, s) }
        T::Lit(n) => ((n.1, n.1), [0.0; 2 * FOUR]),
        T::Plus(a, b) => { let (a, b) = (slant(a, h), slant(b, h)); (sum(&[a.0, b.0]), std::array::from_fn(|i| a.1[i] + b.1[i])) }
        T::Times(a, b) => {
            let (a, b) = (slant(a, h), slant(b, h)); let (m, n) = (most(&a.1), most(&b.1));
            (sum(&[prod(a.0, b.0), prod((0.0, a.0.1 - a.0.0), (-n, n)), prod((0.0, b.0.1 - b.0.0), (-m, m)), prod((-m, m), (-n, n))]), std::array::from_fn(|i| a.0.0 * b.1[i] + b.0.0 * a.1[i]))
        }
        T::Minus(a) => { let a = slant(a, h); ((-a.0.1, -a.0.0), a.1.map(|x| -x)) }
        T::Square(a) => { let a = slant(a, h); let m = most(&a.1); let e = prod((0.0, a.0.1 - a.0.0), (-m, m)); let p = prod(a.0, a.0); (sum(&[(p.0.max(0.0), p.1), e, e, (0.0, m * m)]), a.1.map(|x| 2.0 * a.0.0 * x)) }
    }
}
fn most(s: &[f64]) -> f64 { s.iter().map(|x| x.abs()).sum() }
/// The size of the numbers met on the way to t's value.
fn bulk(t: &T, h: &impl Fn(usize, usize) -> f64) -> f64 {
    match t { T::Of(k, a) => h(*k, *a).abs(), T::Lit(n) => n.1.abs(), T::Plus(a, b) => bulk(a, h) + bulk(b, h), T::Times(a, b) => bulk(a, h) * bulk(b, h), T::Minus(a) => bulk(a, h), T::Square(a) => bulk(a, h).powi(2) }
}
fn terms<'a>(f: &'a F, out: &mut Vec<&'a T>) {
    match f { F::Pos(t) | F::Non(t) => out.push(t), F::Both(a, b) | F::Either(a, b) => { terms(a, out); terms(b, out); } F::Every(_, _, f) | F::Some(_, _, f) | F::Total { f, .. } => terms(f, out) }
}
fn atoms(f: &F) -> usize { match f { F::Pos(_) | F::Non(_) => 1, F::Both(a, b) | F::Either(a, b) => atoms(a) + atoms(b), F::Every(_, _, f) | F::Some(_, _, f) | F::Total { f, .. } => atoms(f) } }
fn points(t: &T, out: &mut Vec<usize>) {
    match t { T::Of(k, _) => if !out.contains(k) { out.push(*k) }, T::Lit(_) => {} T::Plus(a, b) | T::Times(a, b) => { points(a, out); points(b, out); } T::Minus(a) | T::Square(a) => points(a, out) }
}

enum Walk { Yes, Sharp, Open(usize, Box<Walk>, Box<Walk>), Two(Box<Walk>, Box<Walk>), First(Box<Walk>), Second(Box<Walk>), Next(Box<Walk>), Pick(Vec<bool>, Box<Walk>), Measure(usize, Box<Walk>) }

/// One total: the term as a ratio on each cell, with flat functions below and above it.
#[derive(Clone)]
struct Slab { n: P, d: P, rough: f64, left: [u32; 2], low: [f64; 3], high: [f64; 3], kids: Option<(usize, usize, usize)> }
struct Total { on: usize, t: T, s: Vec<Slab>, first: Vec<(Id, usize)>, heap: BinaryHeap<Wide> }
struct Wide(f64, usize);
impl PartialEq for Wide { fn eq(&self, o: &Wide) -> bool { self.0 == o.0 } }
impl Eq for Wide {}
impl PartialOrd for Wide { fn partial_cmp(&self, o: &Wide) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Wide { fn cmp(&self, o: &Wide) -> Ordering { self.0.total_cmp(&o.0) } }

fn power_of(p: &P, i: usize) -> P { (0..i).fold(P::num(1.0), |s, _| p.mul(&s)) }
/// The term over weight^i * stretch^j, put together as `ratio` in Prove.antt does.
fn ratio(p: &Piece, t: &T) -> (P, usize, usize) {
    let lines = |i: usize, j: usize| power_of(&p.w, i).mul(&power_of(&p.s, j));
    match t {
        T::Of(_, a) => (p.q[*a].clone(), (*a < 3) as usize, (*a >= 3) as usize),
        T::Lit(n) => (P::num(n.1), 0, 0),
        T::Plus(a, b) => { let (a, b) = (ratio(p, a), ratio(p, b)); if (a.1, a.2) == (b.1, b.2) { (a.0.add(&b.0), a.1, a.2) } else { (a.0.mul(&lines(b.1, b.2)).add(&b.0.mul(&lines(a.1, a.2))), a.1 + b.1, a.2 + b.2) } }
        T::Times(a, b) => { let (a, b) = (ratio(p, a), ratio(p, b)); (a.0.mul(&b.0), a.1 + b.1, a.2 + b.2) }
        T::Minus(a) => { let a = ratio(p, a); (a.0.times(-1.0), a.1, a.2) }
        T::Square(a) => { let a = ratio(p, a); (a.0.mul(&a.0), 2 * a.1, 2 * a.2) }
    }
}
/// As large as the numbers met on the way to `ratio` can get: what cancels leaves its rounding behind.
fn gross(p: &Piece, t: &T) -> f64 {
    let sum = |q: &P| q.0.iter().flatten().map(|c| c.abs()).sum::<f64>();
    match t {
        T::Of(_, a) => sum(&p.q[*a]) / if *a < 3 { &p.w } else { &p.s }.at(0.5, 0.5),
        T::Lit(n) => n.1.abs(),
        T::Plus(a, b) => gross(p, a) + gross(p, b),
        T::Times(a, b) => gross(p, a) * gross(p, b),
        T::Minus(a) => gross(p, a),
        T::Square(a) => gross(p, a).powi(2),
    }
}
/// A slope as it is written down: a whole number per half step of a cell with `left` cuts to go.
fn even(x: f64, left: u32) -> f64 { let g = 2f64.powi(left as i32 + 1); (x / g).round() * g }
/// Flat functions (value in the middle, slopes per unit square) below and above n / d.
/// The slopes are rounded first and the range is found for those, so that rounding cannot make it too narrow.
fn slab(n: P, d: P, rough: f64, left: [u32; 2]) -> Slab {
    let (n0, d0) = (n.at(0.5, 0.5), d.at(0.5, 0.5));
    let f = n0 / d0;
    let slope = |p: P, q: P, k: usize| even((p.at(0.5, 0.5) - f * q.at(0.5, 0.5)) / d0, left[k]);
    let (a, b) = (slope(n.du(), d.du(), 0), slope(n.dv(), d.dv(), 1));
    let big = n.0.iter().flatten().map(|c| c.abs()).sum::<f64>() / d0 + 0.01 * rough;
    let dm = d.low().max(0.01 * d0);
    let side = |sign: f64| {
        let mut c = f * sign;
        for _ in 0..60 {
            let flat = P(vec![vec![c - sign * 0.5 * (a + b), sign * b], vec![sign * a, 0.0]]);
            let e = n.times(sign).add(&flat.mul(&d).times(-1.0)).low();
            if e >= 1e-13 * big * d0 { break; }
            c += e / dm - 2e-13 * big;
        }
        sign * (c - 1e-11 * big)
    };
    Slab { low: [side(1.0), a, b], high: [side(-1.0), a, b], n, d, rough, left, kids: None }
}
impl Slab { fn area(&self) -> f64 { 2f64.powi((self.left[0] + self.left[1]) as i32) } }
impl Total {
    fn new(f: &Frames, pieces: &[(Id, Piece)], root: Id, on: usize, t: &T) -> Total {
        let mut r = Total { on, t: t.clone(), s: vec![], first: vec![], heap: BinaryHeap::new() };
        let mut todo = vec![root];
        while let Some(i) = todo.pop() {
            // whole pieces, whether another claim has cut them or not
            if let (Some((a, b)), None) = (f.n[i].kids, f.n[i].cut) { todo.push(b); todo.push(a); continue; }
            let p = &pieces[pieces.binary_search_by_key(&i, |p| p.0).unwrap()].1;
            let (n, wi, si) = ratio(p, t);
            r.first.push((i, r.s.len()));
            r.push(slab(n.trim(), power_of(&p.w, wi).mul(&power_of(&p.s, si)).trim(), gross(p, t), [CUTS; 2]));
        }
        r
    }
    fn push(&mut self, s: Slab) { // a divisor that is not seen to be positive has to be cut, whatever it is worth
        self.heap.push(Wide(if s.d.low() > 0.0 { (s.high[0] - s.low[0]) * s.area() } else { f64::MAX }, self.s.len())); self.s.push(s); }
    /// How much there is to add up, plus and minus alike.
    fn bulk(&self) -> f64 { self.s.iter().filter(|s| s.kids.is_none()).map(|s| s.low[0].abs().max(s.high[0].abs()) * s.area()).sum() }
    fn bounds(&self) -> R { self.s.iter().filter(|s| s.kids.is_none()).fold((0.0, 0.0), |r, s| (r.0 + s.low[0] * s.area(), r.1 + s.high[0] * s.area())) }
    /// Cuts the widest cells until the total is known to one part in `parts`.
    fn sharpen(&mut self, parts: f64, stop: Instant) -> R {
        let mut b = self.bounds();
        let mut k = 0;
        let bulk = self.bulk();
        while (b.1 - b.0) * parts > bulk || self.heap.peek().is_some_and(|w| w.0 == f64::MAX) {
            k += 1;
            if k % 256 == 0 { b = self.bounds(); if Instant::now() > stop { break; } }
            let Some(Wide(w, i)) = self.heap.pop() else { break };
            let s = self.s[i].clone();
            let mut best: Option<(f64, usize, [Slab; 2])> = None;
            for k in 0..2 {
                if s.left[k] == 0 { continue; }
                let mut left = s.left; left[k] -= 1;
                let h = [0.0, 1.0].map(|side| slab(s.n.half(k, side), s.d.half(k, side), s.rough, left));
                let w: f64 = h.iter().map(|s| (s.high[0] - s.low[0]) * s.area()).sum();
                if best.as_ref().is_none_or(|b| w < b.0) { best = Some((w, k, h)); }
            }
            let Some((v, k, [x, y])) = best else { continue };
            self.s[i].kids = Some((k, self.s.len(), self.s.len() + 1));
            self.push(x); self.push(y);
            let c = |s: &Slab| (s.low[0] * s.area(), s.high[0] * s.area());
            let (o, n) = (c(&s), [&self.s[self.s.len() - 2], &self.s[self.s.len() - 1]].map(c));
            b = (b.0 - o.0 + n[0].0 + n[1].0, b.1 - o.1 + n[0].1 + n[1].1);
            let _ = (v, w);
        }
        self.bounds()
    }
}

/// The points so far, each with the node it is known to be in.
type Env = Vec<(usize, Id)>;
/// A place for each point.
type Spots = Vec<(usize, Spot)>;
struct Search<'a> { f: &'a mut Frames, roots: &'a [Id], totals: &'a mut Vec<Total>, parts: f64, steps: usize, look: usize, stop: Instant, most: usize, fail: Option<Spots>, stuck: Option<Spots>, stops: usize, late: bool, hint: Option<(&'a Spots, u32)>, pieces: &'a [(Id, Piece)], last: std::collections::HashMap<usize, Id>, vain: std::collections::HashMap<Vec<usize>, Vec<Id>> }
impl Search<'_> {
    fn at(e: &Env, k: usize) -> Id { e.iter().rev().find(|p| p.0 == k).expect("a point that was never brought in").1 }
    fn hull(&self, e: &Env, k: usize, a: usize) -> R { let n = &self.f.n[Self::at(e, k)]; n.wide.unwrap_or((n.hull[a][0] as f64, n.hull[a][1] as f64)) }
    /// Whether the slopes settle that t is more than 0.
    fn sharp(&self, t: &T, e: &Env) -> Option<Walk> {
        if e.len() > FOUR || !e.iter().any(|p| self.f.n[p.1].lean.is_some()) { return None; }
        let s = slant(t, &|k, a| { let i = e.iter().rposition(|p| p.0 == k).unwrap(); self.f.n[e[i].1].run(a, i) });
        let m = most(&s.1);
        (s.0.0 - m > 1e-9 * (s.0.1.abs() + m)).then_some(Walk::Sharp)
    }
    /// Settles the formula as things stand, without looking closer.
    fn quick(&self, f: &F, e: &Env) -> Option<Walk> {
        match f {
            F::Pos(t) => { let r = range(t, &|k, a| self.hull(e, k, a)); if r.0 > 1e-9 * r.1.abs() { return Some(Walk::Yes); } if r.1 <= 0.0 { return None; } self.sharp(t, e) }
            F::Non(t) => { let r = range(t, &|k, a| self.hull(e, k, a)); if r.0 >= 0.0 && (r.1.abs() < 1e15 || r.0 > 1e-9 * r.1.abs()) { return Some(Walk::Yes); } if r.1 < 0.0 { return None; } self.sharp(t, e) }
            F::Both(a, b) => Some(Walk::Two(Box::new(self.quick(a, e)?), Box::new(self.quick(b, e)?))),
            F::Either(a, b) => self.quick(a, e).map(|w| Walk::First(Box::new(w))).or_else(|| self.quick(b, e).map(|w| Walk::Second(Box::new(w)))),
            _ => None,
        }
    }
    /// How true the formula is at one place, from -1 to 1. None if that takes more than looking.
    fn score(&self, f: &F, m: &impl Fn(usize, usize) -> Option<f64>) -> Option<f64> {
        match f {
            F::Pos(t) | F::Non(t) => {
                let mut v = vec![]; points(t, &mut v);
                if v.iter().any(|&k| m(k, 0).is_none()) { return None; }
                let v = range(t, &|k, a| { let x = m(k, a).unwrap(); (x, x) }).0;
                if v == 0.0 && matches!(f, F::Pos(_)) { return Some(-1e-300); } // nothing is more than itself
                Some(v / bulk(t, &|k, a| m(k, a).unwrap()).max(1.0))
            }
            F::Both(a, b) => match (self.score(a, m), self.score(b, m)) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b).filter(|x| *x < 0.0) },
            F::Either(a, b) => match (self.score(a, m), self.score(b, m)) { (Some(a), Some(b)) => Some(a.max(b)), (a, b) => a.or(b).filter(|x| *x > 0.0) },
            _ => None,
        }
    }
    fn mids(&self, e: &Env, f: &F) -> Option<f64> { self.score(f, &|k, a| self.f.n[Self::at(e, k)].mid.map(|m| m[a])) }
    fn over(&mut self) -> bool {
        if self.steps >= self.look { self.look = self.steps + 32; self.late = Instant::now() > self.stop || self.f.n.len() > ROOM; }
        self.late || self.steps > self.most
    }
    fn spots(&self, e: &Env) -> Spots { e.iter().filter_map(|&(k, i)| Some((k, self.f.n[i].spot?))).collect() }
    fn values(&self, s: &Spots) -> Vec<(usize, [f64; 6])> { s.iter().map(|&(k, s)| (k, values(self.pieces, s))).collect() }
    /// `score` where the formula may ask for some other point: the best that a short search for one comes to.
    fn worth(&mut self, f: &F, s: &Spots, e: &mut Env) -> Option<f64> {
        match f {
            F::Either(a, b) => match (self.worth(a, s, e), self.worth(b, s, e)) { (Some(a), Some(b)) => Some(a.max(b)), (a, b) => a.or(b).filter(|x| *x > 0.0) },
            F::Some(v, on, g) if !deep(g) => {
                let mut best = f64::MIN;
                e.push((*v, self.roots[*on]));
                let scale = self.scale(g, e);
                let mut heap = BinaryHeap::from([Wide(0.0, self.roots[*on])]);
                for _ in 0..300 {
                    let Some(Wide(_, id)) = heap.pop() else { break };
                    e.last_mut().unwrap().1 = id;
                    if let Some(x) = self.mids(e, g) { best = best.max(x); if best > 0.0 { break; } }
                    let Some((a, b)) = self.f.open(id, |a, b| -girth(&a.hull) - girth(&b.hull)) else { continue };
                    for c in [a, b] { e.last_mut().unwrap().1 = c; let (known, x) = self.promise(g, e, &scale); if known != Some(false) { heap.push(Wide(x, c)); } }
                }
                e.pop();
                Some(best.max(-1.0))
            }
            _ => { let v = self.values(s); self.score(f, &|k, a| v.iter().rev().find(|p| p.0 == k).map(|p| p.1[a])) }
        }
    }
    /// From a place where the formula is nearly false, moves the points about to make it false.
    fn dig(&mut self, f: &F, from: Spots) -> Option<Spots> {
        // a node for each point, that holds just the place in question
        let base = self.f.n.len();
        for _ in &from { self.f.n.push(Node { up: Id::MAX, lean: None, wide: None, mid: None, spot: None, hull: [[0; 2]; 6], kids: None, cell: None, cut: None }); }
        let mut worth = |s: &Spots| {
            let mut e: Env = vec![];
            for (i, (k, v)) in self.values(s).into_iter().enumerate() { let n = &mut self.f.n[base + i]; n.mid = Some(v); n.hull = v.map(|x| [x.floor() as i128, x.ceil() as i128]); e.push((k, base + i)); }
            self.worth(f, s, &mut e)
        };
        let (mut at, mut best) = (from.clone(), worth(&from)?);
        let mut seed = 1u64;
        let mut dice = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 11) as f64 / (1u64 << 52) as f64 - 1.0 };
        // again from where it ended, with larger steps, to get off an edge it is caught on
        for start in [0.02, 0.1, 0.01, 0.3, 0.03, 0.1] {
        if best >= 0.0 && start == 0.01 { return None; }
        let mut step = start;
        for _ in 0..200 {
            if step <= 1e-9 { break; }
            let mut better = false;
            for _ in 0..12 * at.len() {
                let mut to = at.clone();
                let one = (dice() + 1.0) * at.len() as f64; // one coordinate, or all of them
                for (j, (_, s)) in to.iter_mut().enumerate() { for k in 0..2 { if one >= at.len() as f64 || (one * 2.0) as usize == 2 * j + k { s.1[k] = (s.1[k] + step * dice()).clamp(0.0, 1.0); } } }
                if let Some(w) = worth(&to) && w < best { (at, best, better) = (to, w, true); }
            }
            step *= if better { 1.5f64.min(0.3 / step) } else { 0.4 };
        }
        }
        (best < 0.0).then_some(at)
    }

    fn go(&mut self, f: &F, e: &mut Env) -> Option<Walk> {
        match f {
            F::Both(a, b) => { let a = self.go(a, e)?; return Some(Walk::Two(Box::new(a), Box::new(self.go(b, e)?))); }
            F::Every(v, on, f) => { e.push((*v, self.roots[*on])); let w = self.go(f, e); e.pop(); return Some(Walk::Next(Box::new(w?))); }
            F::Total { v, on, p, t, f } => {
                let mut u = vec![]; points(t, &mut u);
                assert!(u.iter().all(|k| k == p), "a total that depends on another point is not searched for yet");
                let i = self.totals.iter().position(|x| x.on == *on && &x.t == t).unwrap_or_else(|| { self.totals.push(Total::new(self.f, self.pieces, self.roots[*on], *on, t)); self.totals.len() - 1 });
                let r = self.totals[i].sharpen(self.parts, self.stop);
                // the hull is only written from the sum the logic makes, so a rough one does here
                let slack = 1e-9 * r.0.abs().max(r.1.abs());
                let id = self.f.n.len();
                self.f.n.push(Node { up: Id::MAX, lean: None, mid: None, spot: None, hull: [[0; 2]; 6], kids: None, cell: None, cut: None, wide: Some((r.0 - slack, r.1 + slack)) });
                e.push((*v, id)); let w = self.go(f, e); e.pop();
                return Some(Walk::Measure(i, Box::new(w?)));
            }
            _ => {}
        }
        let mut t = vec![]; terms(f, &mut t);
        let mut some = vec![];
        fn find<'a>(f: &'a F, path: &mut Vec<bool>, out: &mut Vec<(Vec<bool>, &'a F)>) {
            match f { F::Some(..) => out.push((path.clone(), f)), F::Either(a, b) => { path.push(false); find(a, path, out); path.pop(); path.push(true); find(b, path, out); path.pop(); } _ => {} }
        }
        find(f, &mut vec![], &mut some);
        let mut used = vec![]; for t in &t { points(t, &mut used); }
        used.retain(|k| e.iter().any(|p| p.0 == *k));
        self.settle(f, &t, &used, &some, e)
    }
    /// An atom, or an "or" of them and of "some": open the points until each cell is settled.
    fn settle(&mut self, f: &F, t: &[&T], used: &[usize], some: &[(Vec<bool>, &F)], e: &mut Env) -> Option<Walk> {
        self.steps += 1;
        if self.over() { if self.stuck.is_none() { self.stuck = Some(self.spots(e)); } return None; }
        if let Some(w) = self.quick(f, e) { return Some(w); }
        if some.is_empty() && self.mids(e, f).is_some_and(|s| s < 0.0) {
            self.fail = Some(self.spots(e));
            return None;
        }
        for (path, g) in some {
            if let Some(w) = self.pick(g, e, if used.is_empty() { usize::MAX } else { 100 }) {
                return Some(path.iter().rev().fold(w, |w, s| if *s { Walk::Second(Box::new(w)) } else { Walk::First(Box::new(w)) }));
            }
        }
        // A little is for making the cell smaller: a cut that does not is wasted, whatever the terms say.
        // Open the point that the width of the terms is owed to most, and cut it where that narrows them most.
        let env = e.clone();
        let still = |n: &Node| Node { up: Id::MAX, lean: n.lean.clone(), wide: n.wide, mid: None, spot: None, hull: n.hull, kids: None, cell: None, cut: None };
        let wides: Vec<_> = env.iter().map(|&(k, i)| (k, still(&self.f.n[i]))).collect();
        let sharp = env.len() <= FOUR && wides.iter().any(|w| w.1.lean.is_some());
        // the range of a term, with node x for point j if that is given
        let known_as = |t: &T, new: Option<(usize, &Node)>| -> R {
            let node = |k: usize| match new { Some((j, x)) if j == k => Some((0, x)), _ => wides.iter().rev().find(|p| p.0 == k).map(|p| (0, &p.1)) };
            let r = range(t, &|k, a| node(k).map_or((0.0, 0.0), |(_, n)| n.wide.unwrap_or((n.hull[a][0] as f64, n.hull[a][1] as f64))));
            if !sharp { return r; }
            let s = slant(t, &|k, a| node(k).map_or(((0.0, 0.0), 0, [0.0; 2]), |(_, n)| n.run(a, wides.iter().rposition(|p| p.0 == k).unwrap())));
            let m = most(&s.1);
            (r.0.max(s.0.0 - m), r.1.min(s.0.1 + m))
        };
        let mut known: Vec<&&T> = t.iter().filter(|t| { let mut v = vec![]; points(t, &mut v); v.iter().all(|k| used.contains(k)) }).collect();
        // a term whose sign is settled has nothing more to give, however wide it is
        let live = |t: &T| { let r = known_as(t, None); r.0 <= 0.0 && r.1 >= 0.0 };
        if known.iter().any(|t| live(t)) { known.retain(|t| live(t)); }
        let old_: Vec<R> = known.iter().map(|t| known_as(t, None)).collect();
        let gain = |k: usize, a: &Node, b: &Node| -> f64 {
            [a, b].iter().map(|x| known.iter().zip(&old_).map(|(t, &o)| {
                let n = known_as(t, Some((k, x)));
                let w = o.1 - o.0; if w > 0.0 { 1.0 - (n.1 - n.0) / w } else { 0.0 }
            }).sum::<f64>()).sum()
        };
        let mut order: Vec<(f64, usize)> = used.iter().filter(|&&k| self.f.n[Self::at(&env, k)].wide.is_none()).map(|&k| {
            let mut m = still(&self.f.n[Self::at(&env, k)]);
            m.hull = m.hull.map(|r| [(r[0] + r[1]) / 2; 2]);
            if let Some(l) = &mut m.lean { for (l, h) in l.iter_mut().zip(m.hull) { *l = [h[0], h[0], 0, 0]; } }
            (gain(k, &m, &m), k)
        }).collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        // what "some" settles, it settles for one point whatever the others are: do not cut those finer than that one
        if !some.is_empty() {
            let wide = |k: usize| { let n = &self.f.n[Self::at(&env, k)]; if n.kids.is_none() && n.cell.as_ref().is_some_and(|c| c.left == [0; 2]) { 0 } else { (0..3).map(|a| n.hull[a][1] - n.hull[a][0]).max().unwrap() } };
            let most = order.iter().map(|o| wide(o.1)).max().unwrap_or(0);
            order.sort_by_key(|o| wide(o.1) * 2 < most);
        }
        let best = order.iter().find_map(|&(_, k)| Some((k, { let i = Self::at(&env, k); let all = 2.0 * girth(&self.f.n[i].hull).max(1.0); self.f.open(i, |a, b| gain(k, a, b) + 1.0 - (girth(&a.hull) + girth(&b.hull)) / all)? })));
        let Some((k, (l, r))) = best else {
            for (path, g) in some {
                if let Some(w) = self.pick(g, e, 20_000) {
                    return Some(path.iter().rev().fold(w, |w, s| if *s { Walk::Second(Box::new(w)) } else { Walk::First(Box::new(w)) }));
                }
            }
            // too fine to settle: remember it, and look for a clear failure elsewhere
            self.stops += 1;
            let here = self.spots(e);
            if self.hint.is_none() && some.iter().all(|s| matches!(s.1, F::Some(_, _, g) if !deep(g))) && (some.is_empty() || self.stops < 4) { self.fail = self.dig(f, here.clone()); }
            if self.stuck.is_none() { self.stuck = Some(here); }
            return (self.fail.is_none() && self.stops < 30).then_some(Walk::Yes);
        };
        let i = e.iter().rposition(|p| p.0 == k).unwrap();
        let old = e[i].1;
        e[i].1 = l; let a = self.settle(f, t, used, some, e);
        let b = if a.is_some() { e[i].1 = r; self.settle(f, t, used, some, e) } else { None };
        e[i].1 = old;
        Some(Walk::Open(e.len() - 1 - i, Box::new(a?), Box::new(b?)))
    }
    /// From the ranges alone: whether the formula holds all over the cells (true), nowhere (false), or neither, and
    /// how true it may be somewhere, less a little for how false: a wide cell that may hold a clear answer goes before
    /// a narrow one that is nearly a tie. `scale` holds one number for each atom.
    fn promise(&self, f: &F, e: &Env, scale: &[f64]) -> (Option<bool>, f64) {
        match f {
            F::Pos(t) | F::Non(t) => {
                let r = range(t, &|k, a| self.hull(e, k, a));
                let known = if r.0 > 1e-9 * r.1.abs() { Some(true) } else if r.1 < -1e-9 * r.0.abs() || r.1 <= 0.0 && matches!(f, F::Pos(_)) { Some(false) } else { None };
                (known, if r.1 > 0.0 { r.1 / (1.0 + 0.1 * (1.0 + (-r.0).max(0.0) / r.1).log2()) / scale[0] } else { r.1 / scale[0] })
            }
            F::Both(a, b) | F::Either(a, b) => {
                let end = matches!(f, F::Either(..));
                let x = self.promise(a, e, scale);
                if x.0 == Some(end) { return x; }
                let y = self.promise(b, e, &scale[atoms(a)..]);
                (if y.0 == Some(end) || x.0 == y.0 { y.0 } else { None }, if end { x.1.max(y.1) } else { x.1.min(y.1) })
            }
            F::Every(..) | F::Some(..) | F::Total { .. } => (None, 0.0),
        }
    }
    fn scale(&self, g: &F, e: &Env) -> Vec<f64> { let mut t = vec![]; terms(g, &mut t); t.iter().map(|t| range(t, &|k, a| self.hull(e, k, a)).1.abs().max(1.0)).collect() }
    /// A cell all of whose points will do, the most promising first.
    fn pick(&mut self, f: &F, e: &mut Env, tries: usize) -> Option<Walk> {
        let F::Some(v, on, g) = f else { unreachable!() };
        if let Some((h, level)) = self.hint && let Some(&(_, s)) = h.iter().find(|p| p.0 == *v) {
            let (id, path) = self.f.around(self.roots[*on], s, level)?;
            e.push((*v, id));
            let w = self.go(g, e);
            e.pop();
            return Some(Walk::Pick(path, Box::new(w?)));
        }
        // the place that failed is in another half of the claim
        if self.hint.is_some() && e.is_empty() { return None; }
        let never = not(g);
        // no use looking again for the same cells of the points it depends on
        let mut key = vec![*v, tries]; { let mut u = vec![]; let mut t = vec![]; terms(g, &mut t); for t in t { points(t, &mut u); } u.sort(); u.dedup(); key.extend(u.iter().filter(|k| *k != v).filter_map(|&k| e.iter().rev().find(|p| p.0 == k)).map(|p| p.1)); }
        let flat = !deep(g);
        if flat && self.vain.contains_key(&key) { return None; }
        // what served last time often serves again
        if flat && let Some(&id) = self.last.get(v) {
            e.push((*v, id)); let w = self.quick(g, e); e.pop();
            if let Some(w) = w { return Some(Walk::Pick(self.f.way(self.roots[*on], id), Box::new(w))); }
        }
        // what could not be ruled out for a larger cell is all there is to look at for one inside it
        let mut from = vec![self.roots[*on]];
        let mut few = tries;
        if flat { 'found: for k in 2..key.len() {
            let mut near = key.clone();
            for _ in 0..6 {
                near[k] = self.f.n[near[k]].up;
                if near[k] == Id::MAX { break; }
                if let Some(v) = self.vain.get(&near) { from = v.clone(); if tries == 100 { few = 10; } break 'found; }
            }
        } }
        e.push((*v, self.roots[*on]));
        let scale = if flat { self.scale(g, e) } else { vec![] };
        let mut heap = BinaryHeap::new();
        for id in from { e.last_mut().unwrap().1 = id; let (known, s) = if flat { self.promise(g, e, &scale) } else { (None, 0.0) }; if known != Some(false) { heap.push(Wide(s, id)); } }
        e.pop();
        let mut n = 0;
        while let Some(Wide(s, id)) = heap.pop() {
            n += 1; self.steps += 1;
            if n > few || self.over() {
                if flat && n > few { heap.push(Wide(s, id)); self.vain.insert(key, heap.into_iter().map(|w| w.1).collect()); }
                return None;
            }
            e.push((*v, id));
            let mut w = self.quick(g, e);
            if !flat && w.is_none() && self.quick(&never, e).is_some() { e.pop(); continue; }
            if w.is_none() && !flat {
                let (most, fail, stuck, stops) = (self.most, self.fail.take(), self.stuck.take(), self.stops);
                self.most = most.min(self.steps + 20000);
                w = self.go(g, e);
                if self.fail.is_some() || self.stuck.is_some() { w = None; }
                (self.most, self.fail, self.stuck, self.stops) = (most, fail, stuck, stops);
            }
            if let Some(w) = w { e.pop(); self.last.insert(*v, id); return Some(Walk::Pick(self.f.way(self.roots[*on], id), Box::new(w))); }
            let kids = self.f.open(id, |a, b| -girth(&a.hull) - girth(&b.hull));
            e.pop();
            if let Some((a, b)) = kids {
                for c in [a, b] {
                    e.push((*v, c)); let (known, s) = if flat { self.promise(g, e, &scale) } else { (None, self.mids(e, g).unwrap_or(0.0) - 1e-3 * self.f.way(self.roots[*on], c).len() as f64) }; e.pop();
                    if known == Some(true) { n = 0; heap.push(Wide(f64::MAX, c)); } else if known.is_none() { heap.push(Wide(s, c)); }
                }
            }
        }
        if flat { self.vain.insert(key, vec![]); }
        None
    }
}
impl F { fn total(&self) -> bool { match self { F::Total { .. } => true, F::Pos(_) | F::Non(_) => false, F::Both(a, b) | F::Either(a, b) => a.total() || b.total(), F::Every(_, _, f) | F::Some(_, _, f) => f.total() } } }
fn deep(f: &F) -> bool { match f { F::Pos(_) | F::Non(_) => false, F::Both(a, b) | F::Either(a, b) => deep(a) || deep(b), _ => true } }

// ---- the part (this has to be right)
struct Face { kind: String, par: Vec<f64>, sign: f64, sample: Vec<f64>, loops: Vec<Vec<[f64; 2]>>, patches: Vec<([usize; 2], [f64; 4], Vec<[f64; 4]>)> }
fn read_faces(text: &str, body: usize) -> Vec<Face> {
    let (mut b, mut out) = (0, vec![]);
    for line in text.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        let nums = |w: &[&str]| w.iter().map(|x| x.parse::<f64>().unwrap()).collect::<Vec<_>>();
        match w[0] {
            "S" => b += 1,
            "F" if b == body => {
                let bar = w.iter().position(|x| *x == "|").unwrap();
                let tail = nums(&w[bar + 1..]);
                assert!(tail.get(7).copied().unwrap_or(0.0) == 0.0, "offset surfaces are not supported yet");
                out.push(Face { kind: w[1].into(), par: nums(&w[2..bar]), sign: if tail[6] != 0.0 { -1.0 } else { 1.0 }, sample: tail[..6].to_vec(), loops: vec![], patches: vec![] });
            }
            "L" if b == body => { let v = nums(&w[1..]); out.last_mut().unwrap().loops.push(v.chunks(3).map(|c| [c[0], c[1]]).collect()); }
            "P" if b == body => { let v = nums(&w[1..]); out.last_mut().unwrap().patches.push(([v[0] as usize, v[1] as usize], [v[2], v[3], v[4], v[5]], v[6..].chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect())); }
            _ => {}
        }
    }
    out
}
/// How far the faces of a body miss each other where they should meet, as step.py measured it.
fn gap(text: &str, body: usize) -> Option<f64> {
    text.lines().filter(|l| l.starts_with(['S', 'G'])).scan(0, |b, l| { *b += l.starts_with('S') as usize; Some((*b, l)) }).find(|(b, l)| *b == body && l.starts_with('G')).and_then(|(_, l)| l[1..].trim().parse().ok())
}
fn binom(n: usize, k: usize) -> f64 { (0..k).fold(1.0, |a, i| a * (n - i) as f64 / (i + 1) as f64) }
fn power(nu: usize, nv: usize, c: impl Fn(usize, usize) -> f64) -> P {
    let up = |v: Vec<f64>| -> Vec<f64> { let n = v.len() - 1; (0..=n).map(|k| (0..=k).map(|i| binom(n, k) * binom(k, i) * if (k - i) % 2 == 1 { -1.0 } else { 1.0 } * v[i]).sum()).collect() };
    let rows: Vec<Vec<f64>> = (0..nu).map(|i| up((0..nv).map(|j| c(i, j)).collect())).collect();
    P((0..nv).map(|j| up(rows.iter().map(|r| r[j]).collect())).collect()).flip().trim()
}
/// Directions without the factors u, 1 - u, v, 1 - v they share: they vanish where a surface closes to a point, like a cone's tip.
fn bare(mut c: [P; 3]) -> [P; 3] {
    let (id, back) = (P(vec![vec![0.0], vec![1.0]]), P(vec![vec![1.0], vec![-1.0]]));
    for turn in 0..4 {
        // bring the side in question to u = 0
        let to = |q: &P| { let q = if turn > 1 { q.flip() } else { q.clone() }; if turn % 2 == 1 { q.compose(&back, &id.flip()) } else { q } };
        let fro = |q: &P| { let q = if turn % 2 == 1 { q.compose(&back, &id.flip()) } else { q.clone() }; if turn > 1 { q.flip() } else { q } };
        let mut d: [P; 3] = std::array::from_fn(|k| to(&c[k]));
        let big = d.iter().flat_map(|q| q.0.iter().flatten()).fold(0.0f64, |a, x| a.max(x.abs())) * 1e-10;
        let mut any = false;
        while d.iter().any(|q| q.0.len() > 1) && d.iter().all(|q| q.0[0].iter().all(|x| x.abs() <= big)) {
            for q in &mut d { if q.0.len() > 1 { q.0.remove(0); } else { *q = P::num(0.0); } }
            any = true;
        }
        if any { c = std::array::from_fn(|k| fro(&d[k])); }
    }
    c
}
fn surface(f: &Face, n: [usize; 2], h: &[[f64; 4]]) -> Piece {
    let (nu, nv) = (n[0], n[1]);
    let top = h.iter().fold(0.0f64, |a, p| a.max(p[3]));
    let w = power(nu, nv, |i, j| h[i * nv + j][3] / top);
    // from the patch's own middle, so that rounding goes by the size of the patch and not by where it is
    let own = h[h.len() / 2];
    let y: [P; 3] = std::array::from_fn(|k| power(nu, nv, |i, j| (h[i * nv + j][k] - own[k]) * h[i * nv + j][3] / top));
    let x: [P; 3] = std::array::from_fn(|k| y[k].add(&w.times(own[k])).times(UNIT));
    let p = &f.par;
    // the direction from the axis, times something positive, as a polynomial
    let from = |c: &[f64], d: Option<&[f64]>| -> [P; 3] {
        let v: [P; 3] = std::array::from_fn(|k| x[k].times(1.0 / UNIT).add(&w.times(-c[k])));
        let Some(d) = d else { return v };
        let h = (0..3).fold(P::num(0.0), |s, k| s.add(&v[k].times(d[k])));
        std::array::from_fn(|k| v[k].add(&h.times(-d[k])).trim())
    };
    let len = |v: &[P; 3], u: f64, t: f64| v.iter().map(|q| q.at(u, t).powi(2)).sum::<f64>().sqrt();
    let (n, s): ([P; 3], P) = match f.kind.as_str() {
        "plane" => (std::array::from_fn(|k| P::num(p[k])), P::num(1.0)),
        "sphere" => { let v = from(&p[..3], None); let r = len(&v, 0.5, 0.5) / w.at(0.5, 0.5); (v.map(|q| q.times(1.0 / r)), w.clone()) }
        "cyl" => { let v = from(&p[..3], Some(&p[3..6])); let r = len(&v, 0.5, 0.5) / w.at(0.5, 0.5); (v.map(|q| q.times(1.0 / r)), w.clone()) }
        _ => {
            // du x dv of (x, y, z) / w, times w^3
            let d = |q: &P, u: bool| { let g = |p: &P| if u { p.du() } else { p.dv() }; g(q).mul(&w).add(&q.mul(&g(&w)).times(-1.0)).trim() };
            let (a, b): ([P; 3], [P; 3]) = (std::array::from_fn(|k| d(&y[k], true)), std::array::from_fn(|k| d(&y[k], false)));
            let c: [P; 3] = std::array::from_fn(|k| { let (i, j) = ((k + 1) % 3, (k + 2) % 3); a[i].mul(&b[j]).add(&a[j].mul(&b[i]).times(-1.0)).trim() });
            let c = bare(c);
            let r = len(&c, 0.5, 0.5);
            // cones, spheres and tori: make it point the way the shape says, not the way u and v run
            (c.map(|q| q.times(1.0 / r)), P::num(1.0))
        }
    };
    let [a, b, c] = n.map(|q| q.times(DIR * f.sign));
    let [x, y, z] = x;
    Piece { q: [x, y, z, a, b, c], w, s }
}
/// The part of the rectangle inside the outlines, as strips: v from v0 to v1, u between two
/// curves, each a parabola in v given by its value at both ends and halfway. A strip's sides
/// are within `tol` (in u) of the outlines.
type Strip = ([f64; 2], [f64; 3], [f64; 3]);
fn strips(loops: &[Vec<[f64; 2]>], r: [f64; 4], tol: f64) -> Vec<Strip> {
    let mut segs: Vec<[f64; 4]> = vec![];
    let mut next: Vec<[usize; 2]> = vec![]; // the segments before and after, in the outline
    for l in loops {
        let l: Vec<[f64; 2]> = l.iter().enumerate().filter(|(i, p)| **p != l[(i + 1) % l.len()]).map(|(_, p)| *p).collect();
        let (n, o) = (l.len(), segs.len());
        for i in 0..n { let (a, b) = (l[i], l[(i + 1) % n]); segs.push([a[0], a[1], b[0], b[1]]); next.push([o + (i + n - 1) % n, o + (i + 1) % n]); }
    }
    const L: usize = usize::MAX;
    const R: usize = usize::MAX - 1;
    let mut ys = vec![r[2], r[3]];
    for s in &segs {
        ys.push(s[1]);
        for x in [r[0], r[1]] { if (s[0] < x) != (s[2] < x) && s[1] != s[3] { ys.push(s[1] + (x - s[0]) / (s[2] - s[0]) * (s[3] - s[1])); } }
    }
    ys.retain(|y| *y >= r[2] && *y <= r[3]);
    ys.sort_by(f64::total_cmp);
    let small = 1e-9 * (r[3] - r[2]);
    ys.dedup_by(|a, b| *a - *b < small);
    let at = |i: usize, y: f64| if i == L { r[0] } else if i == R { r[1] } else { let s = segs[i]; (s[0] + ((y - s[1]) / (s[3] - s[1])).clamp(0.0, 1.0) * (s[2] - s[0])).clamp(r[0], r[1]) };
    // slabs between neighbouring heights, strung together while both sides carry on
    let mut by_low: Vec<usize> = (0..segs.len()).filter(|&i| segs[i][1] != segs[i][3]).collect();
    by_low.sort_by(|&a, &b| segs[a][1].min(segs[a][3]).total_cmp(&segs[b][1].min(segs[b][3])));
    let (mut from, mut alive) = (0, vec![]);
    let mut open: Vec<Vec<([f64; 2], usize, usize)>> = vec![];
    let mut done = vec![];
    for y in ys.windows(2) {
        let m = 0.5 * (y[0] + y[1]);
        while from < by_low.len() && segs[by_low[from]][1].min(segs[by_low[from]][3]) <= m { alive.push(by_low[from]); from += 1; }
        alive.retain(|&i: &usize| segs[i][1].max(segs[i][3]) > m);
        let mut x: Vec<(f64, usize)> = alive.iter().map(|&i| { let s = segs[i]; (s[0] + (m - s[1]) / (s[3] - s[1]) * (s[2] - s[0]), i) }).collect();
        x.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(x.len() % 2 == 0, "an outline does not close");
        let mut now = vec![];
        for p in x.chunks(2) {
            let (a, b) = (p[0], p[1]);
            if b.0 <= r[0] || a.0 >= r[1] { continue; }
            let (a, b) = (if a.0 <= r[0] { L } else { a.1 }, if b.0 >= r[1] { R } else { b.1 });
            let on = |i: usize, j: usize| i == j || (i < R && j < R && next[i].contains(&j));
            let mut run = match open.iter().position(|o| { let e = o.last().unwrap(); on(e.1, a) && on(e.2, b) }) { Some(k) => open.swap_remove(k), None => vec![] };
            run.push(([y[0], y[1]], a, b));
            now.push(run);
        }
        done.append(&mut open);
        open = now;
    }
    done.append(&mut open);
    let mut out = vec![];
    for run in done {
        let mut i = 0;
        while i < run.len() {
            let strip = |j: usize| -> Option<Strip> {
                let (y0, y1) = (run[i].0[0], run[j].0[1]);
                let m = 0.5 * (y0 + y1);
                let k = i + run[i..=j].partition_point(|s| s.0[1] < m);
                let f: [[f64; 3]; 2] = [0, 1].map(|b| { let g = |s: &([f64; 2], usize, usize)| if b == 0 { s.1 } else { s.2 }; [at(g(&run[i]), y0), at(g(&run[k]), m), at(g(&run[j]), y1)] });
                // between two heights the outline is straight, so the difference is a parabola: its largest value is at an end or at its top
                let good = |b: usize| run[i..=j].iter().all(|s| {
                    let [d0, dm, d1] = [s.0[0], 0.5 * (s.0[0] + s.0[1]), s.0[1]].map(|y| {
                        let t = (y - y0) / (y1 - y0);
                        f[b][0] * (1.0 - t) * (1.0 - 2.0 * t) + f[b][1] * 4.0 * t * (1.0 - t) + f[b][2] * t * (2.0 * t - 1.0) - at(if b == 0 { s.1 } else { s.2 }, y)
                    });
                    let (p, q) = (2.0 * (d0 + d1 - 2.0 * dm), 4.0 * dm - 3.0 * d0 - d1);
                    let top = if p != 0.0 && (0.0..1.0).contains(&(-q / (2.0 * p))) { d0 - q * q / (4.0 * p) } else { 0.0 };
                    [d0, d1, top].iter().all(|d| d.abs() <= tol)
                });
                (good(0) && good(1)).then_some(([y0, y1], f[0], f[1]))
            };
            let (mut best, mut j) = ((i, strip(i)), i);
            let mut step = 1;
            while step > 0 {
                if j + step < run.len() && let Some(s) = strip(j + step) { j += step; best = (j, Some(s)); step *= 2; } else { step /= 2; }
            }
            let s = best.1.expect("one slab has straight sides");
            if (0..3).any(|k| s.2[k] - s.1[k] > 1e-9 * (r[1] - r[0])) { out.push(s); }
            i = best.0 + 1;
        }
    }
    out
}
/// How far a piece of high degree may be from the surface it stands for, in mm, and in radians for a direction.
const NEAR: f64 = 1e-4;
/// How many pieces have a direction that is not of length DIR.
/// At most how large a polynomial is on the unit square: its Bernstein coefficients hold it.
fn most_of(p: &P) -> f64 {
    let up = |p: &P| { let n = p.0.len(); let mut r = p.0.clone();
        // a coefficient of u^i over C(n - 1, i), then sums as in Pascal's triangle
        let mut c = 1.0; for (i, row) in r.iter_mut().enumerate() { for x in row { *x /= c; } c = c * (n - 1 - i) as f64 / (i + 1) as f64; }
        for k in 1..n { for i in (k..n).rev() { for l in 0..r[0].len() { let x = r[i - 1][l]; r[i][l] += x; } } }
        P(r) };
    up(&up(p).flip()).0.iter().flatten().fold(0.0, |a, c| a.max(c.abs()))
}
/// The cubic (in each variable) with the given values at sixteen points.
fn through(g: impl Fn(usize, usize) -> f64) -> P {
    let x: [f64; 4] = std::array::from_fn(|i| (1.0 - (std::f64::consts::PI * (i as f64 + 0.5) / 4.0).cos()) / 2.0);
    // Lagrange's polynomials, by powers
    let one = |i: usize| (0..4).filter(|&j| j != i).fold(P::num(1.0), |p, j| p.mul(&P(vec![vec![-x[j]], vec![1.0]])).times(1.0 / (x[i] - x[j])));
    let l: [P; 4] = std::array::from_fn(one);
    let mut out = P::num(0.0);
    for i in 0..4 { for j in 0..4 { out = out.add(&l[i].mul(&l[j].flip()).times(g(i, j))); } }
    out
}
fn cubic(q: &P, w: &P) -> P {
    let x = |i: usize| (1.0 - (std::f64::consts::PI * (i as f64 + 0.5) / 4.0).cos()) / 2.0;
    through(|i, j| q.at(x(i), x(j)) / w.at(x(i), x(j)))
}
/// How much longer or shorter than DIR a direction gets, as a share of it.
fn stretch(n: &[P], s: &P) -> f64 { most_of(&n.iter().fold(s.mul(s).times(-DIR * DIR), |t, q| t.add(&q.mul(q)))) / (s.low().max(1e-9) * DIR).powi(2) / 2.0 }
/// How far the direction h is, anywhere, from the way of c and from the length DIR. Infinite if it cannot be told.
fn astray(h: &[P], c: &[P]) -> f64 {
    let least = |q: &[P]| { let m: Vec<f64> = q.iter().map(|q| q.at(0.5, 0.5)).collect(); m.iter().map(|x| x * x).sum::<f64>().sqrt() - q.iter().zip(&m).map(|(q, m)| most_of(&q.add(&P::num(-m))).powi(2)).sum::<f64>().sqrt() };
    let (e, o) = (least(h), least(c));
    if e.is_nan() || o.is_nan() || e <= 0.0 || o <= 0.0 || (0..3).map(|k| h[k].at(0.5, 0.5) * c[k].at(0.5, 0.5)).sum::<f64>() <= 0.0 { return f64::INFINITY; }
    // the angle between them, by its sine
    let turn = (0..3).map(|k| { let (i, j) = ((k + 1) % 3, (k + 2) % 3); most_of(&h[i].mul(&c[j]).add(&h[j].mul(&c[i]).times(-1.0))).powi(2) }).sum::<f64>().sqrt();
    (turn / (e * o)).max(stretch(h, &P::num(1.0)))
}
/// The same piece as cubics with directions of length DIR, if that is near enough: proven for all of it. Else how many times too far it is.
fn tame(p: &Piece) -> Result<Piece, f64> {
    let long = |u: f64, v: f64| (3..6).map(|k| p.q[k].at(u, v).powi(2)).sum::<f64>().sqrt() / DIR;
    let x: [f64; 4] = std::array::from_fn(|i| (1.0 - (std::f64::consts::PI * (i as f64 + 0.5) / 4.0).cos()) / 2.0);
    let q: [P; 6] = std::array::from_fn(|k| if k < 3 { cubic(&p.q[k], &p.w) } else { through(|i, j| p.q[k].at(x[i], x[j]) / long(x[i], x[j])) });
    let far = (0..3).map(|k| most_of(&p.q[k].add(&q[k].mul(&p.w).times(-1.0))).powi(2)).sum::<f64>().sqrt() / p.w.low().max(1e-9);
    let mut off = astray(&q[3..], &p.q[3..]);
    // a direction that may still be nothing somewhere is worse than any other, but less so the less it changes
    if off.is_infinite() {
        let turn = (3..6).map(|k| most_of(&p.q[k].add(&P::num(-p.q[k].at(0.5, 0.5)))).powi(2)).sum::<f64>().sqrt();
        off = 1e26 * (turn / DIR / long(0.5, 0.5).max(1e-30)).min(1e30);
    }
    let bad = (far / (NEAR * UNIT)).max(off / NEAR);
    if bad <= 1.0 { Ok(Piece { q, w: P::num(1.0), s: P::num(1.0) }) } else { Err(bad) }
}
/// No piece is this far from tame, unless its direction may be nothing somewhere.
const LOST: f64 = 1e20;
/// How much the direction changes over the piece along one of its variables.
fn changes(p: &Piece, k: usize) -> f64 {
    (3..6).map(|a| { let q = if k == 0 { p.q[a].clone() } else { p.q[a].flip() }; let m = (0..q.0[0].len()).map(|j| -q.0.iter().rev().fold(0.0, |s, r| s * 0.5 + r[j])).collect(); most_of(&q.add(&P(vec![m]))).powi(2) }).sum()
}
fn halve(p: &Piece, k: usize) -> [Piece; 2] {
    [0.0, 1.0].map(|h| { let f = |q: &P| q.half(k, h); Piece { q: std::array::from_fn(|a| f(&p.q[a])), w: f(&p.w), s: f(&p.s) } })
}
/// A piece of high degree as cubic ones, so that what the logic multiplies out stays small.
fn cubics(p: Piece) -> Vec<Piece> {
    // small as it is (cubic, or an arc with straight sides): kept exactly
    let size = |q: &P| q.0.len() * q.0[0].len();
    if p.q.iter().chain([&p.w, &p.s]).all(|q| size(q) <= if size(&p.w) == 1 { 16 } else { 9 }) && stretch(&p.q[3..], &p.s) <= NEAR { return vec![p]; }
    let (mut out, mut todo) = (vec![], vec![(tame(&p), p, 0)]);
    while let Some((t, p, deep)) = todo.pop() {
        if let Ok(q) = t { out.push(q); continue; }
        // near a point where the direction is nothing no cubic will do: that piece stays as it is, its direction no longer than DIR
        if deep > if t.as_ref().is_err_and(|t| *t >= LOST) { 12 } else { 24 } {
            let k = p.s.low().max(1e-9) * DIR / most_of(&(3..6).fold(P::num(0.0), |t, k| t.add(&p.q[k].mul(&p.q[k])))).sqrt();
            let mut p = p; for k_ in 3..6 { p.q[k_] = p.q[k_].times(k); }
            out.push(p); continue;
        }
        let [a, b] = [0, 1].map(|k| halve(&p, k).map(|h| (tame(&h), h, deep + 1)));
        let bad = |x: &[(Result<Piece, f64>, Piece, i32); 2]| x.iter().map(|x| *x.0.as_ref().err().unwrap_or(&0.0)).sum::<f64>();
        // if the direction may be nothing somewhere, in one of the halves too: the way along which it changes most.
        // Such a half outweighs everything else, so that the sums say nothing
        let first = if t.is_err_and(|t| t >= LOST) || bad(&a).max(bad(&b)) >= LOST { changes(&p, 0) >= changes(&p, 1) } else { bad(&a) <= bad(&b) };
        todo.extend(if first { a } else { b });
    }
    out
}
/// The way to halve a piece that makes its divisors clearest of zero.
fn clearer(p: &Piece) -> usize {
    let least = |k: usize| [0.0, 1.0].iter().flat_map(|&h| [&p.w, &p.s].map(|q| q.half(k, h).low() / q.at(0.5, 0.5))).fold(f64::MAX, f64::min);
    (least(1) > least(0)) as usize
}
fn read_part(text: &str, body: usize) -> Vec<Piece> {
    let faces = read_faces(text, body);
    // outlines are followed to half a thousandth of a mm, and closer on a part under 100 mm
    let side = |k: usize| { let v = || faces.iter().flat_map(|f| &f.patches).flat_map(|p| &p.2).map(|h| h[k]); v().fold(f64::MIN, f64::max) - v().fold(f64::MAX, f64::min) };
    let tol = (5e-6 * (0..3).map(side).fold(0.0, f64::max)).min(0.0005);
    at_once(faces.len(), |i| read_face(&faces[i], tol))
}
/// The pieces made by n jobs, so many jobs at a time, in order.
fn at_once(n: usize, job: impl Fn(usize) -> Vec<Piece> + Sync) -> Vec<Piece> {
    let (next, done) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(vec![vec![]; n]));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()).min(8).min(n) {
        s.spawn(|| loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if i >= n { break; }
            let p = job(i); done.lock().unwrap()[i] = p;
        });
    });
    done.into_inner().unwrap().concat()
}
/// Neighbouring patches of a finely divided surface as one cubic, wherever one cubic is within NEAR of them all:
/// a surface is often written with far more patches than its shape needs.
fn merged(f: &Face, shapes: &[Piece]) -> Vec<([f64; 4], Piece)> {
    let whole = |i: usize| (f.patches[i].1, shapes[i].clone());
    let ends = |a: usize| { let mut v: Vec<f64> = f.patches.iter().flat_map(|p| [p.1[a], p.1[a + 1]]).collect(); v.sort_by(f64::total_cmp); v.dedup(); v };
    let (us, vs) = (ends(0), ends(2));
    let (n, m) = (us.len() - 1, vs.len() - 1);
    // only a full grid
    let mut at = vec![usize::MAX; n * m];
    let place = |v: &[f64], x: f64| v.partition_point(|y| *y < x);
    for (i, p) in f.patches.iter().enumerate() { let (a, b) = (place(&us, p.1[0]), place(&vs, p.1[2])); if us[a + 1] == p.1[1] && vs[b + 1] == p.1[3] { at[a * m + b] = i; } }
    if f.patches.len() < 4 || n * m != f.patches.len() || at.contains(&usize::MAX) { return (0..shapes.len()).map(whole).collect(); }
    let x: [f64; 4] = std::array::from_fn(|i| (1.0 - (std::f64::consts::PI * (i as f64 + 0.5) / 4.0).cos()) / 2.0);
    let fit = |[a, b, c, d]: [usize; 4]| -> Option<Piece> {
        let r = [us[a], us[b], vs[c], vs[d]];
        let mut g = [[[0.0; 4]; 4]; 6];
        for i in 0..4 { for j in 0..4 {
            let (u, v) = (r[0] + x[i] * (r[1] - r[0]), r[2] + x[j] * (r[3] - r[2]));
            let (k, l) = ((place(&us, u).max(1) - 1).clamp(a, b - 1), (place(&vs, v).max(1) - 1).clamp(c, d - 1));
            let s = &shapes[at[k * m + l]];
            let (u, v) = ((u - us[k]) / (us[k + 1] - us[k]), (v - vs[l]) / (vs[l + 1] - vs[l]));
            let long = (3..6).map(|k| s.q[k].at(u, v).powi(2)).sum::<f64>().sqrt() / DIR;
            for k in 0..6 { g[k][i][j] = s.q[k].at(u, v) / if k < 3 { s.w.at(u, v) } else { long }; }
        } }
        let q = g.map(|g| through(|i, j| g[i][j]));
        if q.iter().any(|q| q.0.iter().flatten().any(|c| !c.is_finite())) { return None; }
        for k in a..b { for l in c..d {
            let s = &shapes[at[k * m + l]];
            let to = |x: &[f64], k: usize, a: f64, b: f64| P(vec![vec![(x[k] - a) / (b - a)], vec![(x[k + 1] - x[k]) / (b - a)]]);
            let (u, v) = (to(&us, k, r[0], r[1]), to(&vs, l, r[2], r[3]).flip());
            let h: [P; 6] = std::array::from_fn(|k| q[k].compose(&u, &v));
            let far = (0..3).map(|k| most_of(&s.q[k].add(&h[k].mul(&s.w).times(-1.0))).powi(2)).sum::<f64>().sqrt() / s.w.low().max(1e-9);
            if far > NEAR * UNIT { return None; }
            if astray(&h[3..], &s.q[3..]) > NEAR { return None; }
        } }
        Some(Piece { q, w: P::num(1.0), s: P::num(1.0) })
    };
    let (mut out, mut todo) = (vec![], vec![[0, n, 0, m]]);
    while let Some([a, b, c, d]) = todo.pop() {
        if (b - a) * (d - c) == 1 { out.push(whole(at[a * m + c])); continue; }
        if let Some(p) = fit([a, b, c, d]) { out.push(([us[a], us[b], vs[c], vs[d]], p)); continue; }
        // halve the longer way, as lengths on the surface go
        let far = |i: usize, j: usize| { let v = |i: usize| { let s = &shapes[i]; std::array::from_fn::<f64, 3, _>(|k| s.q[k].at(0.5, 0.5) / s.w.at(0.5, 0.5)) }; let (p, q) = (v(i), v(j)); (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>() };
        let (i, j) = ((a + b) / 2, (c + d) / 2);
        let long = far(at[a * m + j.min(d - 1)], at[(b - 1) * m + j.min(d - 1)]) >= far(at[i.min(b - 1) * m + c], at[i.min(b - 1) * m + d - 1]);
        if b - a > 1 && (long || d - c == 1) { todo.extend([[a, i, c, d], [i, b, c, d]]); } else { todo.extend([[a, b, c, j], [a, b, j, d]]); }
    }
    out
}
/// The patches, cut in halves until rounding cannot turn a direction by more than ROUND. A direction is a product of the surface's
/// slopes; written out in powers, one of a high degree is a small sum of huge numbers, and nothing is left of it but noise. Over a
/// smaller patch the high powers fade. The halves are made from the control points, where halving only takes means, so nothing is matched or lost.
const ROUND: f64 = 1e-7;
type Patch = ([usize; 2], [f64; 4], Vec<[f64; 4]>);
fn calm(f: &Face) -> Vec<Patch> {
    let half = |p: &Patch, k: usize| -> [Patch; 2] {
        let ([nu, nv], r, h) = p; let m = (r[2 * k] + r[2 * k + 1]) / 2.0;
        let mut o = [vec![[0.0; 4]; nu * nv], vec![[0.0; 4]; nu * nv]];
        let (n, l) = if k == 0 { (*nu, *nv) } else { (*nv, *nu) };
        for j in 0..l {
            let at = |i: usize| if k == 0 { i * nv + j } else { j * nv + i };
            // with weights multiplied in
            let mut c: Vec<[f64; 4]> = (0..n).map(|i| { let q = h[at(i)]; [q[0] * q[3], q[1] * q[3], q[2] * q[3], q[3]] }).collect();
            let out = |q: [f64; 4]| [q[0] / q[3], q[1] / q[3], q[2] / q[3], q[3]];
            for i in 0..n { o[0][at(i)] = out(c[0]); o[1][at(n - 1 - i)] = out(c[n - 1 - i]); for a in 0..n - 1 - i { c[a] = std::array::from_fn(|x| (c[a][x] + c[a + 1][x]) / 2.0); } }
        }
        let [a, b] = o; let (mut ra, mut rb) = (*r, *r); ra[2 * k + 1] = m; rb[2 * k] = m;
        [([*nu, *nv], ra, a), ([*nu, *nv], rb, b)]
    };
    let noise = |p: &Patch| {
        // measured from the patch's own middle, as rounding goes by how large the numbers are
        let (nu, nv) = (p.0[0], p.0[1]); let c = p.2[p.2.len() / 2]; let top = p.2.iter().fold(0.0f64, |a, q| a.max(q[3]));
        let w = power(nu, nv, |i, j| p.2[i * nv + j][3] / top);
        let x: [P; 3] = std::array::from_fn(|k| power(nu, nv, |i, j| (p.2[i * nv + j][k] - c[k]) * p.2[i * nv + j][3] / top));
        let sum = |q: &P| q.0.iter().flatten().map(|c| c.abs()).sum::<f64>();
        let d = |q: &P, u: bool| { let g = |p: &P| if u { p.du() } else { p.dv() }; (g(q).mul(&w).add(&q.mul(&g(&w)).times(-1.0)), sum(&g(q)) * sum(&w) + sum(q) * sum(&g(&w))) };
        let (a, b): ([_; 3], [_; 3]) = (std::array::from_fn(|k| d(&x[k], true)), std::array::from_fn(|k| d(&x[k], false)));
        let size = |v: &[(P, f64); 3]| v.iter().map(|x| x.1 * x.1).sum::<f64>().sqrt();
        let at = |v: &[(P, f64); 3]| -> [f64; 3] { std::array::from_fn(|k| v[k].0.at(0.5, 0.5)) };
        let (m, n) = (at(&a), at(&b)); let c = [m[1] * n[2] - m[2] * n[1], m[2] * n[0] - m[0] * n[2], m[0] * n[1] - m[1] * n[0]];
        size(&a) * size(&b) * f64::EPSILON / c.iter().map(|x| x * x).sum::<f64>().sqrt()
    };
    let (mut out, mut todo) = (vec![], f.patches.iter().rev().map(|p| (p.clone(), 0)).collect::<Vec<_>>());
    while let Some((p, deep)) = todo.pop() {
        if p.0[0].max(p.0[1]) <= 4 || deep >= 10 || noise(&p) <= ROUND { out.push(p); continue; }
        let [a, b] = [0, 1].map(|k| half(&p, k)); let bad = |x: &[Patch; 2]| noise(&x[0]).max(noise(&x[1]));
        let [x, y] = if p.0[1] == 1 || p.0[0] > 1 && bad(&a) <= bad(&b) { a } else { b };
        todo.push((y, deep + 1)); todo.push((x, deep + 1));
    }
    out
}
/// Which patches of a spline surface to keep. Some files hold strips where the surface runs back over itself, so that its
/// direction turns round. Such a strip narrower than FOLD is left out, as an outline may be off by that much too; a wider one is refused.
const FOLD: f64 = 0.001;
fn unfolded(f: &Face, shapes: &[Piece]) -> Vec<bool> {
    const N: usize = 20;
    let used = |u: f64, v: f64| f.loops.iter().map(|l| (0..l.len()).filter(|&i| { let (a, b) = (l[i], l[(i + 1) % l.len()]); (a[1] > v) != (b[1] > v) && a[0] + (v - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) > u }).count()).sum::<usize>() % 2 == 1;
    let t = |i: usize| i as f64 / N as f64;
    // places and directions on a grid; a direction that is nothing but rounding counts for none
    let grid = |s: &Piece| {
        let g: Vec<([f64; 3], [f64; 3], f64)> = (0..=N).flat_map(|i| (0..=N).map(move |j| (i, j))).map(|(i, j)| {
            let w = s.w.at(t(i), t(j)); let n: [f64; 3] = std::array::from_fn(|k| s.q[k + 3].at(t(i), t(j)));
            (std::array::from_fn(|k| s.q[k].at(t(i), t(j)) / w / UNIT), n, n.iter().map(|x| x * x).sum::<f64>().sqrt())
        }).collect();
        let most = g.iter().fold(0.0f64, |m, x| m.max(x.2)); (g, most * 1e-5)
    };
    let turned = |a: &([f64; 3], [f64; 3], f64), b: &([f64; 3], [f64; 3], f64), la: f64, lb: f64| a.2 > la && b.2 > lb && (0..3).map(|k| a.1[k] * b.1[k]).sum::<f64>() < -0.9 * a.2 * b.2;
    let all: Vec<_> = shapes.iter().map(grid).collect();
    let width = |g: &[([f64; 3], [f64; 3], f64)]| {
        let d = |a: usize, b: usize| (0..3).map(|k| (g[a].0[k] - g[b].0[k]).powi(2)).sum::<f64>().sqrt();
        let along = |u: bool| (0..=N).map(|j| (0..N).map(|i| if u { d(i * (N + 1) + j, (i + 1) * (N + 1) + j) } else { d(j * (N + 1) + i, j * (N + 1) + i + 1) }).sum::<f64>()).fold(0.0, f64::max);
        along(true).min(along(false))
    };
    let mut keep = vec![true; shapes.len()];
    let drop = |i: usize, keep: &mut Vec<bool>, p: [f64; 3]| {
        let w = width(&all[i].0); assert!(w < FOLD, "a face folds back over itself near ({:.3}, {:.3}, {:.3}): the file is broken there", p[0], p[1], p[2]); keep[i] = false;
    };
    for (i, (g, low)) in all.iter().enumerate() {
        let r = f.patches[i].1; let uv = |a: f64, b: f64| (r[0] + (r[1] - r[0]) * a, r[2] + (r[3] - r[2]) * b);
        'patch: for a in 0..=N { for b in 0..=N { for (c, d) in [(a + 1, b), (a, b + 1)] {
            if c > N || d > N { continue; }
            let (p, q) = (&g[a * (N + 1) + b], &g[c * (N + 1) + d]);
            if !turned(p, q, *low, *low) { continue; }
            let (u, v) = uv((t(a) + t(c)) / 2.0, (t(b) + t(d)) / 2.0);
            if used(u, v) { drop(i, &mut keep, p.0); break 'patch; }
        } } }
    }
    // a whole patch may lie the wrong way round between its neighbours: compare across the borders they share
    let mut side = std::collections::HashMap::new();
    for (i, p) in f.patches.iter().enumerate() { let r = p.1; side.insert((true, r[0].to_bits(), r[2].to_bits(), r[3].to_bits()), i); side.insert((false, r[2].to_bits(), r[0].to_bits(), r[1].to_bits()), i); }
    for (i, p) in f.patches.iter().enumerate() { let r = p.1; for (u, key) in [(true, (true, r[1].to_bits(), r[2].to_bits(), r[3].to_bits())), (false, (false, r[3].to_bits(), r[0].to_bits(), r[1].to_bits()))] {
        let Some(&j) = side.get(&key) else { continue };
        if !keep[i] || !keep[j] { continue; }
        for m in 1..N {
            let (a, b) = if u { (&all[i].0[N * (N + 1) + m], &all[j].0[m]) } else { (&all[i].0[m * (N + 1) + N], &all[j].0[m * (N + 1)]) };
            let (x, y) = if u { (r[1], r[2] + (r[3] - r[2]) * t(m)) } else { (r[0] + (r[1] - r[0]) * t(m), r[3]) };
            if turned(a, b, all[i].1, all[j].1) && used(x, y) { let k = if width(&all[i].0) <= width(&all[j].0) { i } else { j }; drop(k, &mut keep, a.0); break; }
        }
    } }
    keep
}
fn read_face(f: &Face, tol: f64) -> Vec<Piece> {
        let mut pace = [1e-9f64; 2];
        for (n, r, h) in &f.patches {
            for i in 0..n[0] { for j in 0..n[1] {
                let d = |a: usize, b: usize| (0..3).map(|k| (h[a][k] - h[b][k]).powi(2)).sum::<f64>().sqrt();
                if i > 0 { pace[0] = pace[0].max(d((i - 1) * n[1] + j, i * n[1] + j) * (n[0] - 1) as f64 / (r[1] - r[0])); }
                if j > 0 { pace[1] = pace[1].max(d(i * n[1] + j - 1, i * n[1] + j) * (n[1] - 1) as f64 / (r[3] - r[2])); }
            } }
        }
        // where step.py took the face's sample point: this place of the middle patch
        let r = f.patches[f.patches.len() / 2].1; let place = (r[0] + (r[1] - r[0]) * 0.513, r[2] + (r[3] - r[2]) * 0.517);
        let f = &Face { kind: f.kind.clone(), par: f.par.clone(), sign: f.sign, sample: f.sample.clone(), loops: f.loops.clone(), patches: if matches!(f.kind.as_str(), "plane" | "cyl" | "sphere") { f.patches.clone() } else { calm(f) } };
        let mut shapes: Vec<Piece> = f.patches.iter().map(|(n, _, h)| surface(f, *n, h)).collect();
        // Which way is out: ask the file's own sample point.
        let at = |s: &Piece, k: usize, u: f64, v: f64| s.q[k].at(u, v) / if k < 3 { &s.w } else { &s.s }.at(u, v);
        let look = |s: &Piece, u: f64, v: f64| {
            let d = (0..3).map(|k| (at(s, k, u, v) / UNIT - f.sample[k]).powi(2)).sum::<f64>().sqrt();
            let c = (0..3).map(|k| at(s, k + 3, u, v) * f.sample[k + 3]).sum::<f64>() / (3..6).map(|k| at(s, k, u, v).powi(2)).sum::<f64>().sqrt();
            (d, c)
        };
        let i = f.patches.iter().position(|p| p.1[0] <= place.0 && place.0 <= p.1[1] && p.1[2] <= place.1 && place.1 <= p.1[3]).unwrap(); let r = f.patches[i].1;
        let best = look(&shapes[i], (place.0 - r[0]) / (r[1] - r[0]), (place.1 - r[2]) / (r[3] - r[2]));
        assert!(best.0 < 0.001 && best.1.abs() > 0.99, "cannot tell which side of a {} face is out: {best:?}", f.kind);
        if best.1 < 0.0 { for s in &mut shapes { for k in 3..6 { s.q[k] = s.q[k].times(-1.0); } } }
        let keep = if f.kind == "spline" { unfolded(f, &shapes) } else { vec![true; shapes.len()] };
        let lean = keep.contains(&false).then(|| {
            let g = f.patches.iter().zip(&keep).filter(|x| *x.1).map(|x| x.0.clone()).collect();
            shapes = shapes.drain(..).zip(&keep).filter(|x| *x.1).map(|x| x.0).collect();
            Face { kind: f.kind.clone(), par: f.par.clone(), sign: f.sign, sample: f.sample.clone(), loops: f.loops.clone(), patches: g }
        });
        let f = lean.as_ref().unwrap_or(f);
        // cut into strips along one way or the other, whichever makes fewer pieces
        let across: Vec<Vec<[f64; 2]>> = f.loops.iter().map(|l| l.iter().map(|p| [p[1], p[0]]).collect()).collect();
        let whole = merged(f, &shapes);
        at_once(whole.len(), |i| {
            let (r, s) = &whole[i];
            let t = Piece { q: std::array::from_fn(|k| s.q[k].flip()), w: s.w.flip(), s: s.s.flip() };
            let (a, b) = (cut_up(&f.loops, *r, s, tol / pace[0]), cut_up(&across, [r[2], r[3], r[0], r[1]], &t, tol / pace[1]));
            if a.len() <= b.len() { a } else { b }
        })
}
fn cut_up(loops: &[Vec<[f64; 2]>], r: [f64; 4], s: &Piece, tol: f64) -> Vec<Piece> {
    let mut out = vec![];
            for (v, a, b) in strips(loops, r, tol) {
                let (fu, fv) = (|x: f64| (x - r[0]) / (r[1] - r[0]), |y: f64| (y - r[2]) / (r[3] - r[2]));
                let (v0, v1) = (fv(v[0]), fv(v[1]));
                let v = P(vec![vec![v0, v1 - v0]]).trim();
                let side = |a: [f64; 3]| { let a = a.map(fu); P(vec![vec![a[0], 4.0 * a[1] - 3.0 * a[0] - a[2], 2.0 * (a[0] + a[2] - 2.0 * a[1])]]) };
                let (a, b) = (side(a), side(b));
                let u = a.add(&b.add(&a.times(-1.0)).mul(&P(vec![vec![0.0], vec![1.0]]))).trim();
                let c = |p: &P| p.compose(&u, &v);
                let mut todo = vec![Piece { q: std::array::from_fn(|k| c(&s.q[k])), w: c(&s.w), s: c(&s.s) }];
                while let Some(p) = todo.pop() {
                    // a wide arc: its divisor has to be seen to be positive
                    if hull(&p, None).is_some() { out.extend(cubics(p)); continue; }
                    let k = clearer(&p);
                    for side in [0.0, 1.0] { let f = |q: &P| q.half(k, side); todo.push(Piece { q: std::array::from_fn(|a| f(&p.q[a])), w: f(&p.w), s: f(&p.s) }); }
                }
            }
    out
}
/// The same pieces with, for a direction, the area each spans per unit square: outward, in units squared.
fn areas(pieces: &[Piece]) -> Vec<Piece> {
    let mut out = vec![];
    for p in pieces {
        let flat = p.w.0.len() * p.w.0[0].len() == 1;
        let d = |q: &P, u: bool| { let g = |p: &P| if u { p.du() } else { p.dv() }; if flat { g(q).times(1.0 / p.w.0[0][0]) } else { g(q).mul(&p.w).add(&q.mul(&g(&p.w)).times(-1.0)).trim() } };
        let (a, b): ([P; 3], [P; 3]) = (std::array::from_fn(|k| d(&p.q[k], true)), std::array::from_fn(|k| d(&p.q[k], false)));
        let c: [P; 3] = std::array::from_fn(|k| { let (i, j) = ((k + 1) % 3, (k + 2) % 3); a[i].mul(&b[j]).add(&a[j].mul(&b[i]).times(-1.0)).trim() });
        let along: f64 = (0..3).map(|k| c[k].at(0.5, 0.5) * p.q[k + 3].at(0.5, 0.5)).sum();
        let c = c.map(|q| q.times(along.signum()));
        let [n, m, l] = c;
        let q = [p.q[0].clone(), p.q[1].clone(), p.q[2].clone(), n, m, l];
        let mut todo = vec![Piece { q, w: p.w.clone(), s: if flat { P::num(1.0) } else { power_of(&p.w, 4) } }];
        while let Some(p) = todo.pop() {
            if hull(&p, None).is_some() { out.push(p); continue; }
            let k = clearer(&p);
            // half the square is half the area
            for side in [0.0, 1.0] { let f = |q: &P| q.half(k, side); todo.push(Piece { q: std::array::from_fn(|a| f(&p.q[a]).times(if a < 3 { 1.0 } else { 0.5 })), w: f(&p.w), s: f(&p.s) }); }
        }
    }
    out
}

// ---- writing it down for the logic
fn shl(n: u128, by: u32) -> String {
    let mut d: Vec<u64> = vec![];
    let mut m = n;
    while m > 0 { d.push((m % 1_000_000_000) as u64); m /= 1_000_000_000; }
    for _ in 0..by { let mut c = 0; for x in &mut d { let y = *x * 2 + c; *x = y % 1_000_000_000; c = y / 1_000_000_000; } if c > 0 { d.push(c); } }
    let mut s = d.last().map_or("0".into(), |x| x.to_string());
    for x in d.iter().rev().skip(1) { write!(s, "{x:09}").unwrap(); }
    s
}
fn pair(n: i128, by: u32) -> String { let s = shl(n.unsigned_abs(), by); if n < 0 { format!("num 0 {s}") } else { format!("num {s} 0") } }
fn poly(p: &P, d: u32) -> String {
    let mut s = String::new();
    for (i, r) in p.0.iter().enumerate() {
        s += "cons (";
        for (j, c) in r.iter().enumerate() { write!(s, "cons ({}) (", pair(whole(*c), CUTS * (d - (i + j) as u32))).unwrap(); }
        s += "nil"; s += &")".repeat(r.len()); s += ") (";
    }
    s + "nil" + &")".repeat(p.0.len())
}
/// `e`: the points brought in so far. In the logic the last one is number 0.
fn term(t: &T, e: &[usize]) -> String {
    let ax = ["x", "y", "z", "nx", "ny", "nz"];
    match t {
        T::Of(k, a) => format!("(of {} {})", e.iter().rev().position(|p| p == k).unwrap(), ax[*a]),
        T::Lit(n) => if n.1 < 0.0 { format!("(lit 0 {})", n.0.magnitude()) } else { format!("(lit {} 0)", n.0) },
        T::Plus(a, b) => format!("(plus {} {})", term(a, e), term(b, e)),
        T::Times(a, b) => format!("(times {} {})", term(a, e), term(b, e)),
        T::Minus(a) => format!("(minus_ {})", term(a, e)),
        T::Square(a) => format!("(square {})", term(a, e)),
    }
}
fn formula(f: &F, e: &mut Vec<usize>) -> String {
    let mut inner = |v: usize, f: &F| { e.push(v); let s = formula(f, e); e.pop(); s };
    match f {
        F::Pos(t) => format!("(positive_ {})", term(t, e)),
        F::Non(t) => format!("(nonneg_ {})", term(t, e)),
        F::Both(a, b) => format!("(both {} {})", formula(a, e), formula(b, e)),
        F::Either(a, b) => format!("(either {} {})", formula(a, e), formula(b, e)),
        F::Every(v, on, f) => format!("(every {on} {})", inner(*v, f)),
        F::Some(v, on, f) => format!("(some {on} {})", inner(*v, f)),
        F::Total { v, on, p, t, f } => { let g = inner(*v, f); e.push(*p); let t = term(t, e); e.pop(); format!("(total {on} {t} {g})") }
    }
}
fn walk(w: &Walk, s: &mut String) {
    let mut one = |name: &str, a: &Walk| { *s += name; *s += " ("; walk(a, s); *s += ")"; };
    match w {
        Walk::Yes => *s += "yes",
        Walk::Sharp => *s += "sharp",
        Walk::Open(k, a, b) => { one(&format!("open_ {k}"), a); one("", b); }
        Walk::Two(a, b) => { one("two", a); one("", b); }
        Walk::First(a) => one("first", a),
        Walk::Second(a) => one("second", a),
        Walk::Next(a) => one("next", a),
        Walk::Pick(p, a) => one(&format!("pick ({}[])", p.iter().map(|b| format!("{b} ∷ ")).collect::<String>()), a),
        Walk::Measure(i, a) => one(&format!("measure adding{i}"), a),
    }
}
/// Which nodes a proof opens.
fn mark(f: &Frames, roots: &[Id], c: &F, w: &Walk, e: &mut Env, used: &mut [bool], leans: &mut [bool]) {
    let mut under = |v: usize, c: &F, w: &Walk, i: Id| { e.push((v, i)); mark(f, roots, c, w, e, used, leans); e.pop(); };
    match (w, c) {
        (Walk::Next(w), F::Every(v, on, c)) => under(*v, c, w, roots[*on]),
        (Walk::Measure(_, w), F::Total { v, f: c, .. }) => under(*v, c, w, usize::MAX),
        (Walk::Pick(path, w), F::Some(v, on, c)) => {
            let mut i = roots[*on];
            let mut way = vec![];
            for side in path { way.push(i); let (a, b) = f.n[i].kids.unwrap(); i = if *side { b } else { a }; }
            under(*v, c, w, i);
            for i in way { used[i] = true; }
        }
        (Walk::Two(v, w), F::Both(a, b)) => { mark(f, roots, a, v, e, used, leans); mark(f, roots, b, w, e, used, leans); }
        (Walk::First(w), F::Either(c, _)) | (Walk::Second(w), F::Either(_, c)) => mark(f, roots, c, w, e, used, leans),
        (Walk::Open(k, v, w), _) => {
            let j = e.len() - 1 - k;
            let i = e[j].1;
            used[i] = true;
            let (a, b) = f.n[i].kids.unwrap();
            e[j].1 = a; mark(f, roots, c, v, e, used, leans);
            e[j].1 = b; mark(f, roots, c, w, e, used, leans);
            e[j].1 = i;
        }
        (Walk::Sharp, F::Pos(t) | F::Non(t)) => { let mut v = vec![]; points(t, &mut v); for k in v { let i = Search::at(e, k); if i != usize::MAX { leans[i] = true; } } }
        (Walk::Yes, _) => {}
        _ => unreachable!("a proof that does not fit its formula"),
    }
}
/// Writes how the total over a piece is bounded, and adds to `sum` what the logic will make of it: least and most, each as (plus, minus).
/// A whole number of any size, as it is.
fn exact(x: f64) -> BigInt { let (m, e) = { let b = x.to_bits(); let e = ((b >> 52) & 2047) as i32; (if e == 0 { 0 } else { (b & ((1 << 52) - 1)) | (1 << 52) }, e - 1075) }; if e >= 0 { BigInt::from(m) << e } else if e > -64 { BigInt::from(m >> -e) } else { 0.into() } }
fn slabs(t: &Total, i: usize, s: &mut String, sum: &mut [BigInt; 4]) {
    let c = &t.s[i];
    if let Some((k, a, b)) = c.kids {
        write!(s, "cut {k} {} (", 1u64 << (c.left[k] - 1)).unwrap(); slabs(t, a, s, sum); *s += ") ("; slabs(t, b, s, sum); *s += ")";
        return;
    }
    // slopes are per half step: the logic multiplies them by 2u - U
    let n = |x: f64| { let (sign, y) = (x < 0.0, exact(x.abs())); if sign { format!("(num 0 {y})") } else { format!("(num {y} 0)") } };
    let f = |v: &[f64; 3], c: f64| format!("{} {} {}", n(c), n((v[1] / 2f64.powi(c_left(t, i, 0) + 1)).round()), n((v[2] / 2f64.powi(c_left(t, i, 1) + 1)).round()));
    let slack = 2f64.powi(CUTS as i32 + 1) + 1e-13 * c.low.iter().chain(&c.high).map(|x| x.abs()).sum::<f64>();
    let (low, high) = ((c.low[0] - slack).floor(), (c.high[0] + slack).ceil());
    for (k, x) in [(0, low), (2, high)] { sum[k + (x < 0.0) as usize] += exact(x.abs()) << (c.left[0] + c.left[1]); }
    write!(s, "flat {} {}", f(&c.low, low), f(&c.high, high)).unwrap();
}
fn c_left(t: &Total, i: usize, k: usize) -> i32 { t.s[i].left[k] as i32 }
fn adding(t: &Total, f: &Frames, i: Id, s: &mut String, sum: &mut [BigInt; 4]) {
    // the groups of pieces, as `tree` has them
    if let (Some((a, b)), None) = (f.n[i].kids, f.n[i].cut) { *s += "pair ("; adding(t, f, a, s, sum); *s += ") ("; adding(t, f, b, s, sum); *s += ")"; return; }
    slabs(t, t.first.iter().find(|p| p.0 == i).unwrap().1, s, sum);
}
fn frame(f: &Frames, i: Id, s: &mut String) {
    let n = &f.n[i];
    let h: String = n.hull.iter().map(|r| format!(" ({}, {})", pair(r[0], 0), pair(r[1], 0))).collect();
    if let Some(l) = &n.lean { write!(s, "lean (leans{}) (", l.iter().map(|r| format!(" (({}, {}), ({}, {}))", pair(r[0], 0), pair(r[1], 0), pair(r[2], 0), pair(r[3], 0))).collect::<String>()).unwrap(); }
    match (n.kids, n.cut) {
        (None, _) => write!(s, "tip (hull{h})").unwrap(),
        (Some((a, b)), c) => {
            match c { Some((k, c)) => write!(s, "split (hull{h}) {k} {c} (").unwrap(), None => write!(s, "join (hull{h}) (").unwrap() }
            frame(f, a, s); *s += ") ("; frame(f, b, s); *s += ")";
        }
    }
    if n.lean.is_some() { *s += ")"; }
}
/// Taken before any piece is cut.
fn tree(f: &Frames, i: Id) -> String { match f.n[i].kids { None => format!("leaf piece{i}"), Some((a, b)) => format!("fork ({}) ({})", tree(f, a), tree(f, b)) } }

/// The pieces as the logic is given them.
fn written(pieces: &[(Id, Piece)]) -> String {
    let mut o = String::new();
    for (i, p) in pieces {
        let d = |v: &[&P]| v.iter().map(|p| p.0.len() + p.0[0].len() - 2).max().unwrap() as u32;
        let (x, y) = (d(&[&p.q[0], &p.q[1], &p.q[2], &p.w]), d(&[&p.q[3], &p.q[4], &p.q[5], &p.s]));
        let l = 1u32 << CUTS;
        let q: String = p.q.iter().enumerate().map(|(a, q)| format!("\n      ({})", poly(q, if a < 3 { x } else { y }))).collect();
        write!(o, "abbrev pub piece{i} : Piece\npiece{i} = record\n  {{ box = by {l} (by {l} one)\n  ; weight = {}\n  ; stretch = {}\n  ; part_of = six{q} }}\n\n", poly(&p.w, x), poly(&p.s, y)).unwrap();
    }
    o
}

/// Writes the proof as several modules, so that the logic holds little of it at a time.
/// A part is written in groups of pieces, a proof in runs of steps, and each is checked in a module of its own.
/// In the text a module starts at a line `-- module NAME`.
fn range_text(s: &[BigInt; 4]) -> String { format!("(num {} {}, num {} {})", s[0], s[1], s[2], s[3]) }
impl Made { fn tree(&self) -> String { match self { Made::Leaf(k, _) => format!("body_{k}"), Made::Join(k, ..) => format!("tree_{k}") } } }
struct Out<'a> { f: &'a Frames, pieces: std::collections::HashMap<Id, &'a Piece>, mods: String, n: usize, groups: Vec<String>, uses: String, names: String, parts: String, all: String, runs: String, run: usize, s: usize, joins: String, run_uses: String, made: Vec<Made>, sums: Vec<[String; 4]> }
/// How the part was grouped into modules, by their numbers.
enum Made { Leaf(usize, Id), Join(usize, Box<Made>, Box<Made>) }
/// The most text in one module.
const MOST: usize = 250_000;
impl<'a> Out<'a> {
    fn all(f: &'a Frames, roots: &[Id], pieces: &'a [(Id, Piece)], totals: &[Total], answers: &[(F, Walk, Option<(Spots, u32)>)]) -> String {
        let n = roots.len();
        let list = |x: &str, from: usize| format!("({}[])", (from..n).map(|b| format!("{x}{b} ∷ ")).collect::<String>());
        let mut o = Out { f, pieces: pieces.iter().map(|(i, p)| (*i, p)).collect(), mods: String::new(), n: 0, groups: vec![], uses: String::new(), names: String::new(), parts: list("body", 0), all: list("frame", 0), runs: String::new(), run: 0, s: 0, joins: String::new(), run_uses: String::new(), made: vec![], sums: vec![] };
        let mut top = String::new();
        for (b, &r) in roots.iter().enumerate() {
            let mut size = std::collections::HashMap::new();
            o.size(r, &mut size);
            let (t, g, p, made) = o.group(r, &size, &mut top);
            o.made.push(made);
            write!(top, "abbrev pub body{b} : Tree\nbody{b} = {t}\n\nabbrev pub frame{b} : Frame\nframe{b} = {g}\n\npub fitted{b} : fits frame{b} body{b} ≡ true\nfitted{b} = {p}\n\n").unwrap();
        }
        o.names = o.groups.iter().map(|g| format!(" body_{g} frame_{g}")).collect();
        write!(o.mods, "-- module Answer_Parts\n{HEAD}{}\n{top}", o.uses).unwrap();
        o.uses += &format!("from geo.Answer_Parts use {}\n", (0..n).map(|b| format!("body{b}, fitted{b}, frame{b}")).chain(top.lines().filter_map(|l| l.strip_prefix("abbrev pub tree_")).map(|l| format!("tree_{}", l.split(' ').next().unwrap()))).collect::<Vec<_>>().join(", "));
        let mut claims = String::new();
        let made = std::mem::take(&mut o.made);
        let mut known = String::new();
        for (i, t) in totals.iter().enumerate() { let (a, b, c, sum) = o.sum(t, i, &made[t.on], &mut claims, &mut known); o.sums.push([a, b, c, range_text(&sum)]); }
        if !totals.is_empty() {
            write!(o.mods, "-- module Answer_Totals\n{HEAD}{}{known}\n{claims}", o.uses).unwrap();
            for (i, t) in totals.iter().enumerate() { if let Made::Join(k, ..) = &made[t.on] { known += &format!("from geo.Answer_Totals use adding_{i}_{k}, adds_{i}_{k}, sum_{i}_{k}\n"); } }
            o.run_uses += &known;
        }
        let fit = (0..n).rev().fold("fit_none".to_string(), |s, k| format!("(fit_more frame{k} {} body{k} {} fitted{k} {s})", list("frame", k + 1), list("body", k + 1)));
        let mut end = String::new();
        for (i, (c, w, _)) in answers.iter().enumerate() {
            let i = i + 1;
            let (s, p) = o.steps(c, w, &mut vec![], &mut vec![]);
            write!(end, "abbrev pub claim{i} : Form\nclaim{i} = {}\n\npub answer{i} {{ℓ}} : (R : Type ℓ) ⦃𝓕 : OrderedField R⦄ → Holds R {} claim{i}\nanswer{i} R = proven R {} claim{i} {} {s} {fit} {p}\n\n", formula(c, &mut vec![]), o.parts, o.parts, o.all).unwrap();
        }
        o.close();
        format!("{}-- module Answer\n{HEAD}{}{}\n{}{end}", o.mods, o.uses, o.run_uses, o.joins)
    }
    fn size(&self, i: Id, s: &mut std::collections::HashMap<Id, usize>) -> usize {
        let n = &self.f.n[i];
        let k = if let Some((a, b)) = n.kids { 200 + self.size(a, s) + self.size(b, s) } else { 200 } + self.pieces.get(&i).map_or(0, |p| written(&[(i, (*p).clone())]).len());
        s.insert(i, k); k
    }
    /// The tree, the frame and the proof that they fit, for a part or a group of it.
    fn group(&mut self, i: Id, size: &std::collections::HashMap<Id, usize>, top: &mut String) -> (String, String, String, Made) {
        let n = &self.f.n[i];
        if size[&i] > MOST && let (Some((a, b)), None) = (n.kids, n.cut) {
            let (t, g, p, m) = self.group(a, size, top);
            let (u, h, q, n_) = self.group(b, size, top);
            let hull: String = n.hull.iter().map(|r| format!(" ({}, {})", pair(r[0], 0), pair(r[1], 0))).collect();
            let k = format!("{}", self.n); self.n += 1;
            write!(top, "abbrev pub hull_{k} : Hull\nhull_{k} = hull{hull}\n\nabbrev pub tree_{k} : Tree\ntree_{k} = fork {t} {u}\n\nabbrev pub join_{k} : Frame\njoin_{k} = join hull_{k} {g} {h}\n\npub fits_{k} : fits join_{k} tree_{k} ≡ true\nunfolding within each less top low add minus scale none map{}\nfits_{k} = fit_join hull_{k} {g} {h} {t} {u} refl {p} {q}\n\n",
                [&g, &h].iter().filter(|x| x.starts_with("frame_")).map(|x| format!(" {x}")).collect::<String>()).unwrap();
            return (format!("tree_{k}"), format!("join_{k}"), format!("fits_{k}"), Made::Join(self.n - 1, Box::new(m), Box::new(n_)));
        }
        let k = self.n; self.n += 1;
        self.groups.push(k.to_string());
        let mut of = vec![];
        fn leaves(o: &Out, i: Id, v: &mut Vec<Id>) { if let (Some((a, b)), None) = (o.f.n[i].kids, o.f.n[i].cut) { leaves(o, a, v); leaves(o, b, v); } else { v.push(i); } }
        leaves(self, i, &mut of);
        fn tree(o: &Out, i: Id) -> String { if let (Some((a, b)), None) = (o.f.n[i].kids, o.f.n[i].cut) { format!("fork ({}) ({})", tree(o, a), tree(o, b)) } else { format!("leaf piece{i}") } }
        let mut g = String::new(); frame(self.f, i, &mut g);
        write!(self.mods, "-- module Answer_{k}\n{HEAD}\n{}unfoldable pub body_{k} : Tree\nbody_{k} = {}\n\nunfoldable pub frame_{k} : Frame\nframe_{k} = {g}\n\npub fitted_{k} : fits frame_{k} body_{k} ≡ true\n{NAMES} body_{k} frame_{k}\nfitted_{k} = refl\n\n",
            written(&of.iter().map(|i| (*i, self.pieces[i].clone())).collect::<Vec<_>>()), tree(self, i)).unwrap();
        self.uses += &format!("from geo.Answer_{k} use body_{k}, fitted_{k}, frame_{k}\n");
        (format!("body_{k}"), format!("frame_{k}"), format!("fitted_{k}"), Made::Leaf(k, i))
    }
    /// A total over a group: how it is bounded, the proof of that, and the proof of what it comes to.
    fn sum(&mut self, t: &Total, j: usize, m: &Made, top: &mut String, known: &mut String) -> (String, String, String, [BigInt; 4]) {
        let mut of = vec![]; points(&t.t, &mut of); let what = term(&t.t, &of[..of.len().min(1)]);
        let (k, sum) = match m {
            Made::Leaf(k, i) => {
                let (mut text, mut sum) = (String::new(), std::array::from_fn(|_| BigInt::ZERO));
                adding(t, self.f, *i, &mut text, &mut sum);
                write!(self.mods, "-- module Answer_Sum{j}_{k}\n{HEAD}from geo.Answer_{k} use body_{k}\n\nunfoldable pub adding_{j}_{k} : Adding\nadding_{j}_{k} = {text}\n\npub adds_{j}_{k} : adds_all adding_{j}_{k} {what} body_{k} ≡ true\n{NAMES} body_{k} adding_{j}_{k}\nadds_{j}_{k} = refl\n\npub sum_{j}_{k} : adding adding_{j}_{k} body_{k} ≡ {}\n{NAMES} body_{k} adding_{j}_{k}\nsum_{j}_{k} = refl\n\n", range_text(&sum)).unwrap();
                writeln!(known, "from geo.Answer_Sum{j}_{k} use adding_{j}_{k}, adds_{j}_{k}, sum_{j}_{k}").unwrap();
                (k, sum)
            }
            Made::Join(k, a, b) => {
                let (tree_a, tree_b) = (a.tree(), b.tree());
                let (a, b) = (self.sum(t, j, a, top, known), self.sum(t, j, b, top, known));
                let sum = std::array::from_fn(|i| &a.3[i] + &b.3[i]);
                write!(top, "abbrev pub adding_{j}_{k} : Adding\nadding_{j}_{k} = pair {} {}\n\npub adds_{j}_{k} : adds_all adding_{j}_{k} {what} (fork {tree_a} {tree_b}) ≡ true\nadds_{j}_{k} = sum_join {} {} {what} {tree_a} {tree_b} {} {}\n\npub sum_{j}_{k} : adding adding_{j}_{k} (fork {tree_a} {tree_b}) ≡ {}\nunfolding plus_range add\nsum_{j}_{k} = total_join {} {} {tree_a} {tree_b} {} {} {} {}\n\n",
                    a.0, b.0, a.0, b.0, a.1, b.1, range_text(&sum), a.0, b.0, range_text(&a.3), range_text(&b.3), a.2, b.2).unwrap();
                (k, sum)
            }
        };
        (format!("adding_{j}_{k}"), format!("adds_{j}_{k}"), format!("sum_{j}_{k}"), sum)
    }
    /// The name of the steps and of the proof that they settle the formula. `at`: the frames so far, as a part and a way into it.
    fn steps(&mut self, c: &F, w: &Walk, at: &mut Vec<(usize, Vec<bool>)>, e: &mut Vec<usize>) -> (String, String) {
        let mut text = String::new(); walk(w, &mut text);
        let k = self.s; self.s += 1;
        let here = format!("({}[])", at.iter().rev().map(|(b, p)| if *b > usize::MAX / 2 { format!("number_frame {} ∷ ", self.sums[usize::MAX - b][3]) } else if p.is_empty() { format!("frame{b} ∷ ") } else { format!("follow ({}[]) frame{b} ∷ ", p.iter().map(|x| format!("{x} ∷ ")).collect::<String>()) }).collect::<String>());
        let what = format!("walk {} {} {} {here} steps_{k} ≡ true", self.parts, self.all, formula(c, e));
        if text.len() > MOST / 2 || text.contains("measure") {
            let mut inner = None;
            match (w, c) {
                (Walk::Open(j, v, w), _) => {
                    let l = at.len() - 1 - j;
                    at[l].1.push(false); let a = self.steps(c, v, at, e); at[l].1.pop();
                    at[l].1.push(true); let b = self.steps(c, w, at, e); at[l].1.pop();
                    inner = Some((format!("open_ {j} {} {}", a.0, b.0), format!("walk_both {} {}", a.1, b.1)));
                }
                (Walk::Two(v, w), F::Both(c, d)) => { let a = self.steps(c, v, at, e); let b = self.steps(d, w, at, e); inner = Some((format!("two {} {}", a.0, b.0), format!("walk_both {} {}", a.1, b.1))); }
                (Walk::First(w), F::Either(c, _)) => { let a = self.steps(c, w, at, e); inner = Some((format!("first {}", a.0), a.1)); }
                (Walk::Second(w), F::Either(_, c)) => { let a = self.steps(c, w, at, e); inner = Some((format!("second {}", a.0), a.1)); }
                (Walk::Next(w), F::Every(v, on, c)) => { at.push((*on, vec![])); e.push(*v); let a = self.steps(c, w, at, e); at.pop(); e.pop(); inner = Some((format!("next {}", a.0), a.1)); }
                (Walk::Measure(j, w), F::Total { v, on, p, t, f }) => {
                    at.push((usize::MAX - j, vec![])); e.push(*v); let a = self.steps(f, w, at, e);
                    let (inner_f, t) = (formula(f, e), term(t, &[*p])); e.pop(); at.pop();
                    let [add, adds, sum, range] = &self.sums[*j];
                    inner = Some((format!("measure {add} {}", a.0), format!("walk_measure {} {} {on} {t} {inner_f} {here} {add} {} {range} refl {adds} {sum} {}", self.parts, self.all, a.0, a.1)));
                }
                (Walk::Pick(p, w), F::Some(v, on, c)) => { at.push((*on, p.clone())); e.push(*v); let a = self.steps(c, w, at, e); at.pop(); e.pop(); inner = Some((format!("pick ({}[]) {}", p.iter().map(|b| format!("{b} ∷ ")).collect::<String>(), a.0), a.1)); }
                _ => {}
            }
            if let Some((s, p)) = inner {
                write!(self.joins, "abbrev pub steps_{k} : Walk\nsteps_{k} = {s}\n\npub walked_{k} : {what}\n{NAMES}{}\nwalked_{k} = {p}\n\n", self.names).unwrap();
                return (format!("steps_{k}"), format!("walked_{k}"));
            }
        }
        if self.runs.len() + text.len() > MOST { self.close(); }
        write!(self.runs, "unfoldable pub steps_{k} : Walk\nsteps_{k} = {text}\n\npub walked_{k} : {what}\n{NAMES}{} steps_{k}\nwalked_{k} = refl\n\n", self.names).unwrap();
        self.run_uses += &format!("from geo.Answer_Run{} use steps_{k}, walked_{k}\n", self.run);
        (format!("steps_{k}"), format!("walked_{k}"))
    }
    fn close(&mut self) {
        if self.runs.is_empty() { return; }
        write!(self.mods, "-- module Answer_Run{}\n{HEAD}{}\n{}", self.run, self.uses, self.runs).unwrap();
        self.runs.clear(); self.run += 1;
    }
}

fn main() {
    std::panic::set_hook(Box::new(|e| {
        let said = e.payload();
        eprintln!("cannot go on: {}", said.downcast_ref::<String>().cloned().or(said.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default());
    }));
    let a: Vec<String> = std::env::args().collect();
    let read = |p: &str| std::fs::read_to_string(p).unwrap();
    let mut r = Reader::new(&read(&a[2]));
    let mut claims = vec![];
    while r.is("require") { claims.push(r.formula()); }
    assert!(r.i == r.w.len() && !claims.is_empty(), "expected require, found {:?}", r.peek());
    let text = read(&a[1]);
    let (mut f, mut roots, mut pieces, mut short) = (Frames { n: vec![] }, vec![], vec![], 0);
    for on in &r.on {
        let part = match on {
            On::Body(b) | On::Area(b) => { let p = read_part(&text, *b); if let Some(g) = gap(&text, *b) && g > 0.001 { println!("note: in the file itself, faces of body {b} miss each other by up to {g:.3} mm; nothing finer than that is certain there{}", if let On::Area(_) = on { ". A total then depends on the point it is measured from: for a volume take one inside the part, dot(p - (x, y, z), area(p)) / 3" } else { "" }); } assert!(!p.is_empty(), "there is no body {b}"); if let On::Area(_) = on { areas(&p) } else { short += p.iter().filter(|p| stretch(&p.q[3..], &p.s) > NEAR).count(); p } }
            On::Range(lo, hi) => { let z = P::num(0.0); vec![Piece { q: [P(vec![vec![*lo as f64], vec![(hi - lo) as f64]]), z.clone(), z.clone(), z.clone(), z.clone(), z], w: P::num(1.0), s: P::num(1.0) }] }
        };
        let n = f.n.len();
        for mut p in part {
            // the very numbers the logic is given
            for q in p.q.iter_mut().chain([&mut p.w, &mut p.s]) { for c in q.0.iter_mut().flatten() { *c = whole(*c) as f64 / (1u64 << FINE) as f64; } }
            pieces.push((f.n.len(), p.clone())); let id = f.n.len(); f.n.push(Node { up: Id::MAX, lean: Some(lean(&p)), wide: None, mid: Some(p.mid()), spot: Some((id, [0.5; 2])), hull: hull(&p, None).unwrap(), kids: None, cell: Some(Cell::new(p, [CUTS; 2])), cut: None }); }
        roots.push(f.tree(&mut (n..f.n.len()).collect::<Vec<_>>()));
    }
    let trees: Vec<String> = roots.iter().map(|&r| tree(&f, r)).collect();
    println!("{} pieces{}", pieces.len(), if short > 0 { format!(", {short} of them with a short direction") } else { String::new() });
    if a[3] == "say" {
        // no search: only what the logic would be asked, for tools/translate.py to compare with the sources
        let asked: String = claims.iter().map(|c| format!("claim {}\n", formula(c, &mut vec![]))).collect();
        let on: String = r.on.iter().zip(&trees).map(|(o, t)| format!("on {o:?} {t}\n")).collect();
        std::fs::write(&a[4], on + &asked + &written(&pieces)).unwrap();
        return;
    }
    let secs: f64 = a[3].parse().unwrap();
    let mut totals = vec![];
    // Each claim, then its opposite if it cannot be proved. `f` keeps what was opened.
    let mut answers: Vec<(F, Walk, Option<(Spots, u32)>)> = vec![];
    let mut code = 0;
    for (i, claim) in claims.iter().enumerate() {
        let t = Instant::now();
        let mut try_ = |c: &F, from: f64, to: f64, note: &mut String, hint: Option<(&Spots, u32)>, stop: Instant| -> Result<Walk, Option<Spots>> {
            let mut parts = from;
            loop {
                let known = totals.len();
                let mut s = Search { f: &mut f, roots: &roots, totals: &mut totals, parts, steps: 0, look: 0, stop, most: usize::MAX, fail: None, stuck: None, stops: 0, late: false, hint, pieces: &pieces, last: Default::default(), vain: Default::default() };
                let w = s.go(c, &mut vec![]);
                *note = format!("{} steps", s.steps);
                let where_ = |v: &Spots| v.iter().map(|&(k, s)| { let v = values(&pieces, s); format!("\n    {} = ({:.4}, {:.4}, {:.4})", r.points[k], v[0] / UNIT, v[1] / UNIT, v[2] / UNIT) }).collect::<String>();
                if s.fail.is_none() && s.stuck.is_none() && let Some(w) = w { return Ok(w); }
                if let Some(v) = s.fail { *note += ", not true at"; *note += &where_(&v); return Err(Some(v)); }
                if Instant::now() > stop { *note += ", out of time at"; if let Some(v) = &s.stuck { *note += &where_(v); } return Err(None); }
                if let Some(v) = s.stuck { *note += ", too close to call at"; *note += &where_(&v); }
                if known == 0 && totals.is_empty() || parts >= to { return Err(None); }
                parts *= 10.0;
            }
        };
        let limit = || Instant::now() + std::time::Duration::from_secs_f64(secs);
        let (mut n1, mut n2) = (String::new(), String::new());
        let bad = match try_(claim, 1e2, 1e2, &mut n1, None, if matches!(claim, F::Some(..)) { Instant::now() + std::time::Duration::from_secs_f64(secs / 4.0) } else { limit() }) {
            Ok(w) => { println!("claim {}: PROVEN, {n1}, {:.3} s", i + 1, t.elapsed().as_secs_f64()); answers.push((claim.clone(), w, None)); continue; }
            Err(bad) => bad,
        };
        let no = not(claim);
        // the opposite holds around a place where the claim does not
        let mut around = None;
        let stop = limit();
        let mut other = bad.as_ref().and_then(|b| (0..=2 * CUTS).step_by(4).find_map(|level| try_(&no, 1e2, 1e2, &mut n2, Some((b, level)), Instant::now() + stop.saturating_duration_since(Instant::now()) / 5).ok().inspect(|_| around = Some((b.clone(), level)))));
        let mut mine = None;
        if other.is_none() { match try_(&no, 1e2, 1e2, &mut n2, None, stop) {
            Ok(w) => other = Some(w),
            // the place where the opposite fails is one the claim asks for
            Err(Some(b)) if matches!(claim, F::Some(..)) => mine = (0..=2 * CUTS).step_by(4).find_map(|level| try_(claim, 1e2, 1e2, &mut n1, Some((&b, level)), Instant::now() + std::time::Duration::from_secs_f64(secs / 10.0)).ok().inspect(|_| around = Some((b.clone(), level)))),
            _ => {}
        } }
        // totals: know them better, a step at a time, until one side is settled
        let mut parts = 1e3;
        while mine.is_none() && other.is_none() && claim.total() && parts <= 1e6 && Instant::now() < stop {
            mine = try_(claim, parts, parts, &mut n1, None, stop).ok();
            if mine.is_some() { around = None; break; }
            other = try_(&no, parts, parts, &mut n2, None, stop).ok();
            parts *= 10.0;
        }
        if let Some(w) = mine { println!("claim {}: PROVEN, {n1}, {:.3} s", i + 1, t.elapsed().as_secs_f64()); answers.push((claim.clone(), w, around)); continue; }
        if let Some(w) = other { println!("claim {}: FAIL, the opposite is proven, {:.3} s; {n1}", i + 1, t.elapsed().as_secs_f64()); answers.push((no, w, around)); code = 2; continue; }
        println!("claim {}: {}, {:.3} s; {n1}{}", i + 1, if n1.contains("not true at") { "FAIL, by a spot only" } else { "UNPROVEN" }, t.elapsed().as_secs_f64(), if n2.is_empty() { String::new() } else { format!("\n  the opposite: {n2}") });
        code = if n1.contains("not true at") { 2 } else { code.max(3) };
    }
    // Hulls have to hold the hulls inside them. Where one grows, the proofs are looked for again.
    while roots.iter().fold(false, |g, &r| f.settle(r) | g) {
        for (c, w, around) in &mut answers {
            let mut s = Search { f: &mut f, roots: &roots, totals: &mut totals, parts: 0.0, steps: 0, look: 0, stop: Instant::now() + std::time::Duration::from_secs_f64(secs), most: usize::MAX, fail: None, stuck: None, stops: 0, late: false, hint: around.as_ref().map(|a| (&a.0, a.1)), pieces: &pieces, last: Default::default(), vain: Default::default() };
            let v = s.go(c, &mut vec![]);
            assert!(s.stuck.is_none() && s.fail.is_none(), "a proof was lost when hulls grew");
            *w = v.expect("a proof was lost when hulls grew");
        }
    }
    // Cells no proof looks into are not written down.
    let (mut used, mut leans) = (vec![false; f.n.len()], vec![false; f.n.len()]);
    for (c, w, _) in &answers { mark(&f, &roots, c, w, &mut vec![], &mut used, &mut leans); }
    for ((n, used), lean) in f.n.iter_mut().zip(used).zip(leans) { if n.cut.is_some() && !used { (n.kids, n.cut) = (None, None); } if !lean { n.lean = None; } }
    if let (Some(out), false) = (a.get(4), answers.is_empty()) { std::fs::write(out, Out::all(&f, &roots, &pieces, &totals, &answers)).unwrap(); }
    std::process::exit(code);
}

/// How many cells to keep at most, so that a search that finds nothing ends before memory does.
const ROOM: usize = 6_000_000;
const NAMES: &str = "unfolding six fits within each less top around atleast1 nonneg times_num lower_half upper_half low under shift shift₀ size resize positive add minus scale none map mul walk settled uses there frame_at tree_at follow range product squared big small hull_of on left right nowhere number_frame plus_range adds adds_all adding ratio plus_ratio times_ratio same lines power one_poly only_last flat_poly area aligned look_at look_of sharply slant times_slant square_slant plus_slopes times_slopes minus_slopes at_point without_sign most swing ranges past least";
const HEAD: &str = "from geo.Prove use Adding, Frame, Walk, adding, adds, adds_all, aligned, around, atleast1, cut, each, first, fit_join, fit_more, fit_none, fits, flat, flat_poly, follow, frame_at, hull, hull_of, join, lean, leans, left, lines, look_at, look_of, measure, next, nonneg, nowhere, number_frame, on, one_poly, only_last, open_, pair, pick, plus_range, plus_ratio, power, proven, ratio, right, same, second, settled, sharp, sharply, split, sum_join, there, times_num, times_ratio, tip, top, total_join, two, walk, walk_both, walk_measure, within, yes
from geo.Range use Hull, big, less, product, range, small, squared, uses
from geo.Slant use at_point, least, minus_slopes, most, past, plus_slopes, ranges, slant, square_slant, swing, times_slant, times_slopes, without_sign
from geo.Poly use Poly, add, cons, map, minus, mul, nil, none, num, scale
from geo.Box use by, low, one, positive, resize, shift, shift₀, size, under
from geo.Shape use Axis, Form, Holds, Piece, Tree, area, both, either, every, fork, leaf, lit, lower_half, minus_, nonneg_, nx, ny, nz, of, plus, positive_, six, some, square, times, total, tree_at, upper_half, x, y, z
from reals.Field.CompleteField use OrderedField
from std.Bool use false, true
from std.List use List, [], ◌∷◌
from std.Path use refl, ◌≡◌
";

#[cfg(test)]
mod tests {
    use super::*;
    /// Random outlines, sharp corners and all: at every height the strips cover what the outline encloses, to within the tolerance.
    #[test]
    fn strips_follow_outlines() {
        let mut seed = 7u64;
        let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 11) as f64 / (1u64 << 53) as f64 };
        for case in 0..3000 {
            let (n, tol) = (3 + (rnd() * 20.0) as usize, 5e-4);
            let l: Vec<[f64; 2]> = (0..n).map(|i| {
                let (a, r) = ((i as f64 + 0.8 * rnd()) / n as f64 * std::f64::consts::TAU, if case % 3 == 0 { 0.8 } else { 0.2 + 0.7 * rnd() });
                let p = [r * a.cos(), r * a.sin()];
                if case % 2 == 0 { p.map(|x| (x * 8.0).round() / 8.0) } else { p }
            }).collect();
            let all = strips(&[l.clone()], [-1.0, 1.0, -1.0, 1.0], tol);
            for _ in 0..60 {
                let y = 2.0 * rnd() - 1.0;
                let mut x: Vec<f64> = (0..n).filter_map(|i| { let (a, b) = (l[i], l[(i + 1) % n]); ((a[1] > y) != (b[1] > y)).then(|| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])) }).collect();
                x.sort_by(f64::total_cmp);
                let want: f64 = x.chunks(2).map(|p| p[1] - p[0]).sum();
                let got: f64 = all.iter().filter(|s| s.0[0] <= y && y < s.0[1]).map(|s| {
                    let t = (y - s.0[0]) / (s.0[1] - s.0[0]);
                    let q = |f: [f64; 3]| f[0] * (1.0 - t) * (1.0 - 2.0 * t) + f[1] * 4.0 * t * (1.0 - t) + f[2] * t * (2.0 * t - 1.0);
                    q(s.2) - q(s.1)
                }).sum();
                assert!((want - got).abs() <= tol * x.len() as f64 + 1e-9, "outline {case} at {y}: {got} instead of {want}");
            }
        }
    }
}
