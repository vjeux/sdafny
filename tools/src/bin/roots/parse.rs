//! Reads the part of Blood that sDafny is written in: enough to know in which order things happen, and what each variable gets.

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Id(String),
    Num(String),
    Text,
    P(&'static str),
    End,
}
pub struct Tok {
    pub t: T,
    pub line: u32,
    /// It is the first one on its line.
    pub first: bool,
}

#[derive(Clone, Debug)]
pub enum E {
    /// A number, a text, or something else without a reference in it.
    Plain,
    Num(String),
    Var(String),
    Field(Box<E>, String),
    /// `a.b.c(…)`: the whole name, the arguments, and which of them are lent.
    Call(String, Vec<(bool, E)>, u32),
    /// The same behind an expression that is no name.
    Method(Box<E>, String, Vec<(bool, E)>, u32),
    Index(Box<E>, Box<E>),
    /// Arithmetic. With an object and numbers, the result is a place in the object.
    Op(Vec<E>),
    /// `a - b`
    Minus(Box<E>, Box<E>),
    /// Products and quotients. They are never places.
    Times(Vec<E>),
    /// `a == b`
    Eq(Box<E>, Box<E>),
    /// Other comparisons, and all that gives no place of an object.
    Test(Vec<E>),
    /// `a && b`, `a || b`: the second one may not run.
    Short(Box<E>, Box<E>),
    /// `a ?? b`
    Else(Box<E>, Box<E>),
    /// `e?`: goes to the next handler if it failed.
    Up(Box<E>),
    If(Box<E>, Vec<S>, Vec<S>),
    Match(Box<E>, Vec<(Pat, Vec<S>)>),
    Block(Vec<S>),
    Make(String, Vec<(String, E)>),
    /// `[a, b]`, `(a, b)`
    List(Vec<E>),
    Try(Vec<S>, String, Vec<S>),
    Return(Option<Box<E>>),
    Fail(Box<E>),
    Break,
    Continue,
}
/// What an arm of a `match` is for: numbers, and whether there is something else than numbers.
#[derive(Clone, Debug, Default)]
pub struct Pat {
    pub nums: Vec<i64>,
    pub other: bool,
}
#[derive(Clone, Debug)]
pub struct S {
    pub line: u32,
    pub k: K,
}
#[derive(Clone, Debug)]
pub enum K {
    /// The names, the type if there is one, and the value.
    Let(Vec<String>, String, E),
    /// `a = b`; with an operator in front of `=` it is a number.
    Set(E, bool, E),
    Do(E),
    While(E, Vec<S>),
    Loop(Vec<S>),
    For(Vec<String>, E, Vec<S>),
}
pub struct Param {
    pub name: String,
    pub ty: String,
    pub lent: bool,
}
pub struct Fun {
    pub name: String,
    pub params: Vec<Param>,
    pub ret: String,
    pub body: Vec<S>,
    pub line: u32,
}
#[derive(Default)]
pub struct File {
    pub funs: Vec<Fun>,
    /// Functions of the system, and which of their arguments are places in the memory of the program.
    pub system: Vec<(String, Vec<bool>)>,
    /// Structs with their fields and types.
    pub structs: Vec<(String, Vec<(String, String)>)>,
}

const PUNCT: [&str; 48] = [
    ">>=", "<<=", "...", "->", "=>", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "..", "??", "(", ")", "{", "}", "[", "]", ",", ";", ":", ".", "?", "=", "<", ">", "+", "-", "*", "/", "%", "&", "|", "^", "!", "@", "~",
];

pub fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let b = s.as_bytes();
    let (mut i, mut line, mut first) = (0, 1, true);
    let mut v = vec![];
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            first = true;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // `b"…"`: a text that is read as bytes.
        let bytes = c == b'b' && matches!(b.get(i + 1), Some(b'"' | b'\''));
        i += bytes as usize;
        let (at, c) = (i, b[i]);
        let t = if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            T::Id(s[at..i].to_string())
        } else if c.is_ascii_digit() {
            // `0..n` is a range, `0.5` is a number.
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.' && b.get(i + 1).is_some_and(|c| c.is_ascii_digit()) || (b[i] == b'-' || b[i] == b'+') && matches!(b[i - 1], b'e' | b'E') && !s[at..i].starts_with("0x")) {
                i += 1;
            }
            T::Num(s[at..i].to_string())
        } else if c == b'"' || c == b'\'' {
            i += 1;
            while i < b.len() && b[i] != c {
                if b[i] == b'\\' {
                    i += 1;
                }
                if b[i] == b'\n' {
                    return Err(format!("line {line}: a text without an end"));
                }
                i += 1;
            }
            i += 1;
            T::Text
        } else {
            let p = PUNCT.iter().find(|p| b[i..].starts_with(p.as_bytes())).ok_or_else(|| format!("line {line}: {:?}", s[i..].chars().next()))?;
            i += p.len();
            T::P(p)
        };
        v.push(Tok { t, line, first });
        first = false;
    }
    v.push(Tok { t: T::End, line, first: true });
    Ok(v)
}

pub struct Reader {
    v: Vec<Tok>,
    i: usize,
}
type R<X> = Result<X, String>;

impl Reader {
    fn t(&self) -> &T {
        &self.v[self.i].t
    }
    fn ahead(&self, n: usize) -> &T {
        &self.v[(self.i + n).min(self.v.len() - 1)].t
    }
    fn line(&self) -> u32 {
        self.v[self.i].line
    }
    fn first(&self) -> bool {
        self.v[self.i].first
    }
    fn is(&self, p: &str) -> bool {
        matches!(self.t(), T::P(q) if *q == p)
    }
    fn word(&self, w: &str) -> bool {
        matches!(self.t(), T::Id(x) if x == w)
    }
    fn eat(&mut self, p: &str) -> bool {
        let y = self.is(p);
        self.i += y as usize;
        y
    }
    fn eat_word(&mut self, w: &str) -> bool {
        let y = self.word(w);
        self.i += y as usize;
        y
    }
    fn wrong<X>(&self, what: &str) -> R<X> {
        Err(format!("line {}: {what}, not {:?}", self.line(), self.t()))
    }
    fn need(&mut self, p: &str) -> R<()> {
        if self.eat(p) { Ok(()) } else { self.wrong(&format!("`{p}` expected")) }
    }
    fn id(&mut self) -> R<String> {
        match self.t().clone() {
            T::Id(x) => {
                self.i += 1;
                Ok(x)
            }
            _ => self.wrong("a name expected"),
        }
    }
    /// `a.b.c`
    fn path(&mut self) -> R<String> {
        let mut s = self.id()?;
        while self.is(".") && matches!(self.ahead(1), T::Id(_)) {
            self.i += 1;
            s = format!("{s}.{}", self.id()?);
        }
        Ok(s)
    }
    fn ty(&mut self) -> R<String> {
        if self.eat("(") {
            let mut l = vec![];
            while !self.eat(")") {
                l.push(self.ty()?);
                self.eat(",");
            }
            return Ok(format!("({})", l.join(", ")));
        }
        if self.eat("[") {
            let t = self.ty()?;
            if self.eat(";") {
                self.i += 1;
            }
            self.need("]")?;
            return Ok(format!("[{t}]"));
        }
        self.eat_word("view");
        let mut s = self.path()?;
        if self.eat("<") {
            let mut l = vec![];
            while !self.is(">") && !self.is(">>") {
                l.push(self.ty()?);
                self.eat(",");
            }
            // `>>` closes two.
            if self.is(">>") { self.v[self.i].t = T::P(">") } else { self.i += 1 }
            s = format!("{s}<{}>", l.join(", "));
        }
        Ok(s)
    }
    /// Skips to behind the bracket that belongs to the one here.
    fn skip(&mut self) -> R<()> {
        let mut deep = 0;
        loop {
            match self.t() {
                T::P("(" | "[" | "{") => deep += 1,
                T::P(")" | "]" | "}") => deep -= 1,
                T::End => return self.wrong("a bracket without its end"),
                _ => {}
            }
            self.i += 1;
            if deep == 0 {
                return Ok(());
            }
        }
    }

    fn block(&mut self) -> R<Vec<S>> {
        self.need("{")?;
        let mut v = vec![];
        loop {
            while self.eat(";") {}
            if self.eat("}") {
                return Ok(v);
            }
            v.push(self.stm()?);
            if !self.is(";") && !self.is("}") && !self.first() {
                return self.wrong("the end of a statement expected");
            }
        }
    }
    fn names(&mut self) -> R<Vec<String>> {
        if !self.eat("(") {
            self.eat_word("mut");
            return Ok(vec![self.id()?]);
        }
        let mut v = vec![];
        while !self.eat(")") {
            v.extend(self.names()?);
            self.eat(",");
        }
        Ok(v)
    }
    fn stm(&mut self) -> R<S> {
        let line = self.line();
        let k = if self.eat_word("let") {
            let n = self.names()?;
            let t = if self.eat(":") { self.ty()? } else { String::new() };
            self.need("=")?;
            K::Let(n, t, self.expr(true)?)
        } else if self.eat_word("while") {
            let c = self.expr(false)?;
            K::While(c, self.block()?)
        } else if self.eat_word("loop") {
            K::Loop(self.block()?)
        } else if self.eat_word("for") {
            let n = self.names()?;
            if !self.eat_word("in") {
                return self.wrong("`in` expected");
            }
            let e = self.expr(false)?;
            K::For(n, e, self.block()?)
        } else if self.eat_word("defer") {
            // It only gives a lock back.
            K::Do(self.expr(true)?)
        } else if self.eat_word("assert") {
            K::Do(E::Test(vec![self.expr(true)?]))
        } else {
            let e = self.expr(true)?;
            if self.eat("=") {
                K::Set(e, false, self.expr(true)?)
            } else if matches!(self.t(), T::P("+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | ">>=" | "<<=")) {
                self.i += 1;
                K::Set(e, true, self.expr(true)?)
            } else {
                K::Do(e)
            }
        };
        Ok(S { line, k })
    }

    /// `make`: whether `Name { … }` can stand here. It can't in front of a block.
    fn expr(&mut self, make: bool) -> R<E> {
        let a = self.short(make, 0)?;
        if self.eat("??") {
            return Ok(E::Else(Box::new(a), Box::new(self.expr(make)?)));
        }
        if self.eat("..") {
            let b = if matches!(self.t(), T::P("]" | ")")) { E::Plain } else { self.short(make, 0)? };
            return Ok(E::Test(vec![a, b]));
        }
        Ok(a)
    }
    fn short(&mut self, make: bool, level: usize) -> R<E> {
        if level == 2 {
            return self.binary(make);
        }
        let op = ["||", "&&"][level];
        let mut a = self.short(make, level + 1)?;
        while self.eat(op) {
            a = E::Short(Box::new(a), Box::new(self.short(make, level + 1)?));
        }
        Ok(a)
    }
    /// All other operators work out both sides, from the left to the right.
    fn binary(&mut self, make: bool) -> R<E> {
        let a = self.unary(make)?;
        let mut l = vec![a];
        let (mut test, mut times, mut last) = (false, false, "");
        while !self.first() {
            let T::P(op @ ("==" | "!=" | "<" | ">" | "<=" | ">=" | "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "<<" | ">>")) = *self.t() else { break };
            test |= matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=");
            times |= matches!(op, "*" | "/" | "%");
            last = op;
            self.i += 1;
            l.push(self.unary(make)?);
        }
        Ok(match l.len() {
            1 => l.pop().unwrap(),
            2 if last == "==" || last == "-" => {
                let b = Box::new(l.pop().unwrap());
                let a = Box::new(l.pop().unwrap());
                if last == "-" { E::Minus(a, b) } else { E::Eq(a, b) }
            }
            _ if test => E::Test(l),
            2 if times => E::Times(l),
            _ => E::Op(l),
        })
    }
    fn unary(&mut self, make: bool) -> R<E> {
        if matches!(self.t(), T::P("-" | "!" | "~")) {
            self.i += 1;
            return Ok(E::Test(vec![self.unary(make)?]));
        }
        let mut e = self.simple(make)?;
        loop {
            if self.eat("?") {
                e = E::Up(Box::new(e));
            } else if self.is(".") && matches!(self.ahead(1), T::Id(_)) {
                self.i += 1;
                let line = self.line();
                let n = self.id()?;
                if self.is("(") && !self.first() {
                    let mut a = self.args()?;
                    if let Some(c) = if make { self.closure()? } else { None } {
                        a.push((false, c));
                    }
                    e = E::Method(Box::new(e), n, a, line);
                } else {
                    e = E::Field(Box::new(e), n);
                }
            } else if let (true, T::Num(n)) = (self.is("."), self.ahead(1).clone()) {
                // `p.0`: one of several values.
                self.i += 2;
                e = E::Index(Box::new(e), Box::new(E::Num(n)));
            } else if self.is("[") && !self.first() {
                self.i += 1;
                let k = self.expr(true)?;
                self.need("]")?;
                e = E::Index(Box::new(e), Box::new(k));
            } else {
                return Ok(e);
            }
        }
    }
    /// `{ x => …`: code that a function gets. What it takes has no reference.
    fn closure(&mut self) -> R<Option<E>> {
        let k = matches!(self.ahead(1), T::Id(m) if m == "move") as usize;
        let (true, T::Id(n), T::P("=>")) = (self.is("{"), self.ahead(k + 1).clone(), self.ahead(k + 2)) else { return Ok(None) };
        self.i += k + 3;
        let line = self.line();
        let e = self.expr(true)?;
        self.need("}")?;
        Ok(Some(E::Block(vec![S { line, k: K::Let(vec![n], String::new(), E::Plain) }, S { line, k: K::Do(e) }])))
    }
    fn args(&mut self) -> R<Vec<(bool, E)>> {
        self.need("(")?;
        let mut v = vec![];
        while !self.eat(")") {
            let lent = self.eat_word("mut");
            self.eat_word("move");
            v.push((lent, self.expr(true)?));
            if !self.eat(",") && !self.is(")") {
                return self.wrong("`,` expected");
            }
        }
        Ok(v)
    }
    /// The types of a call: `min<u64>(`. Nothing if it is a comparison.
    fn types(&mut self) {
        if !self.is("<") {
            return;
        }
        let (at, was) = (self.i, self.v[self.i..].iter().take(40).map(|t| t.t.clone()).collect::<Vec<_>>());
        self.i += 1;
        let mut good = true;
        while good && !self.is(">") {
            good = self.ty().is_ok();
            self.eat(",");
        }
        self.i += 1;
        if !good || !self.is("(") {
            self.i = at;
            was.into_iter().enumerate().for_each(|(k, t)| self.v[at + k].t = t);
        }
    }
    fn simple(&mut self, make: bool) -> R<E> {
        let line = self.line();
        match self.t().clone() {
            T::Num(n) => {
                self.i += 1;
                Ok(E::Num(n))
            }
            T::Text => {
                self.i += 1;
                Ok(E::Plain)
            }
            // `.None`, `.Some(x)`
            T::P(".") => {
                self.i += 1;
                self.id()?;
                if self.is("(") { Ok(E::List(self.args()?.into_iter().map(|a| a.1).collect())) } else { Ok(E::Plain) }
            }
            T::P("(") => {
                self.i += 1;
                let mut v = vec![];
                while !self.eat(")") {
                    v.push(self.expr(true)?);
                    if !self.eat(",") && !self.is(")") {
                        return self.wrong("`,` expected");
                    }
                }
                Ok(match v.len() {
                    0 => E::Plain,
                    1 => v.pop().unwrap(),
                    _ => E::List(v),
                })
            }
            T::P("[") => {
                self.i += 1;
                let mut v = vec![];
                while !self.eat("]") {
                    v.push(self.expr(true)?);
                    if !self.eat(",") && !self.eat(";") && !self.is("]") {
                        return self.wrong("`,` expected");
                    }
                }
                Ok(E::List(v))
            }
            T::P("{") => Ok(E::Block(self.block()?)),
            T::Id(w) => match w.as_str() {
                "true" | "false" => {
                    self.i += 1;
                    Ok(E::Var(w))
                }
                "if" => {
                    self.i += 1;
                    let c = self.expr(false)?;
                    let a = self.block()?;
                    let mut b = vec![];
                    if self.eat_word("else") {
                        b = if self.word("if") { vec![S { line: self.line(), k: K::Do(self.simple(true)?) }] } else { self.block()? };
                    }
                    Ok(E::If(Box::new(c), a, b))
                }
                "match" => {
                    self.i += 1;
                    let c = self.expr(false)?;
                    self.need("{")?;
                    let mut arms = vec![];
                    while !self.eat("}") {
                        // A pattern: numbers, names, `_`.
                        let mut p = Pat::default();
                        while !self.eat("=>") {
                            match self.t() {
                                T::End => return self.wrong("`=>` expected"),
                                T::Num(n) => match n.parse() { Ok(n) => p.nums.push(n), _ => p.other = true },
                                T::P("|") => {}
                                _ => p.other = true,
                            }
                            self.i += 1;
                        }
                        let line = self.line();
                        arms.push((p, if self.is("{") { self.block()? } else { vec![S { line, k: K::Do(self.expr(true)?) }] }));
                        self.eat(",");
                    }
                    Ok(E::Match(Box::new(c), arms))
                }
                "try" => {
                    self.i += 1;
                    let a = self.block()?;
                    if !self.eat_word("catch") {
                        return self.wrong("`catch` expected");
                    }
                    self.need("{")?;
                    let n = self.id()?;
                    self.need("=>")?;
                    let line = self.line();
                    let b = if self.is("{") { self.block()? } else { vec![S { line, k: K::Do(self.expr(true)?) }] };
                    self.eat(",");
                    self.need("}")?;
                    Ok(E::Try(a, n, b))
                }
                "provide" => {
                    self.i += 1;
                    self.skip()?;
                    Ok(E::Block(self.block()?))
                }
                "return" => {
                    self.i += 1;
                    if self.first() || matches!(self.t(), T::P(";" | "}" | "," | ")")) {
                        return Ok(E::Return(None));
                    }
                    Ok(E::Return(Some(Box::new(self.expr(true)?))))
                }
                "fail" => {
                    self.i += 1;
                    Ok(E::Fail(Box::new(self.expr(true)?)))
                }
                "break" => {
                    self.i += 1;
                    Ok(E::Break)
                }
                "continue" => {
                    self.i += 1;
                    Ok(E::Continue)
                }
                _ => {
                    let n = self.path()?;
                    self.types();
                    // A block that runs beside this one, or for each element. It has no name, so its code stands here.
                    if (n == "fork" || n == "scope") && self.is("{") {
                        return Ok(E::Block(self.block()?));
                    }
                    if self.is("(") && !self.first() {
                        let mut a = self.args()?;
                        if let Some(c) = if make { self.closure()? } else { None } {
                            a.push((false, c));
                        }
                        return Ok(E::Call(n, a, line));
                    }
                    if make && self.is("{") && n.rsplit('.').next().unwrap().starts_with(|c: char| c.is_ascii_uppercase()) {
                        self.i += 1;
                        let mut f = vec![];
                        while !self.eat("}") {
                            let k = self.id()?;
                            f.push((k.clone(), if self.eat(":") { self.expr(true)? } else { E::Var(k) }));
                            self.eat(",");
                        }
                        return Ok(E::Make(n, f));
                    }
                    let mut p = n.split('.');
                    let mut e = E::Var(p.next().unwrap().to_string());
                    for f in p {
                        e = E::Field(Box::new(e), f.to_string());
                    }
                    Ok(e)
                }
            },
            _ => self.wrong("an expression expected"),
        }
    }

    fn fun(&mut self) -> R<Fun> {
        let line = self.line();
        let name = self.path()?;
        if self.eat("<") {
            while !self.eat(">") {
                self.i += 1;
            }
        }
        self.need("(")?;
        let mut params = vec![];
        while !self.eat(")") {
            let lent = self.eat_word("mut");
            self.eat_word("move");
            let name = self.id()?;
            self.need(":")?;
            params.push(Param { name, ty: self.ty()?, lent });
            self.eat(",");
        }
        let ret = if self.eat("->") { self.ty()? } else { String::new() };
        while self.word("needs") || self.word("fails") {
            self.i += 1;
            self.skip()?;
        }
        Ok(Fun { name, params, ret, body: self.block()?, line })
    }
}

pub fn file(s: &str) -> R<File> {
    let mut r = Reader { v: lex(s)?, i: 0 };
    let mut f = File::default();
    while *r.t() != T::End {
        if r.eat("@") {
            r.id()?;
            if r.is("(") {
                r.skip()?;
            }
        } else if r.eat_word("pub") || r.eat_word("priv") || r.eat_word("shareable") || r.eat_word("extern") {
        } else if r.eat_word("namespace") {
            r.path()?;
        } else if r.eat_word("fn") {
            f.funs.push(r.fun()?);
        } else if r.eat_word("struct") {
            let n = r.path()?;
            r.need("{")?;
            let mut l = vec![];
            while !r.eat("}") {
                r.eat_word("pub");
                let k = r.id()?;
                r.need(":")?;
                l.push((k, r.ty()?));
                r.eat(",");
            }
            f.structs.push((n, l));
        } else if r.eat_word("const") {
            r.path()?;
            r.need(":")?;
            r.ty()?;
            r.need("=")?;
            r.expr(true)?;
        } else if r.eat_word("service") {
            let of = r.path()?;
            r.need("{")?;
            while !r.eat("}") {
                if !r.eat_word("fn") {
                    return r.wrong("`fn` expected");
                }
                let name = r.path()?;
                r.need("(")?;
                let mut l = vec![];
                while !r.eat(")") {
                    if r.eat("@") {
                        r.id()?;
                    }
                    let n = r.id()?;
                    r.need(":")?;
                    let t = r.ty()?;
                    // Those that the translator adds are called `a0`, `a1`. There a number with 64 bits and a sign is a handle or a length, and one without is a pointer.
                    let made = n.strip_prefix('a').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
                    l.push(t == "u64" && (made || matches!(n.as_str(), "at" | "to" | "from_" | "p" | "whole")));
                    r.eat(",");
                }
                if r.eat("->") {
                    r.ty()?;
                }
                r.need("=")?;
                r.expr(true)?;
                r.need(";")?;
                f.system.push((format!("{of}.{name}"), l));
            }
        } else {
            return r.wrong("a definition expected");
        }
    }
    Ok(f)
}
