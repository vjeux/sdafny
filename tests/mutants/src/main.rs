//! Dafny programs with small mistakes, made from good ones. The same list always gives the same files.
//!
//! mutants make LIST OUT --root NAME=DIR ...   writes OUT/mutants/m00001.dfy and so on, checks each against the list, and
//!                                             writes OUT/LIST with the command lines, for dafbench
//! mutants tries SOURCES N SEED --root ...     prints a list with N tries for each source, to choose from
//!
//! LIST has a line for each program: its name, the root and the path of the program that it is made from, the number that
//! decides what is changed, and the first 16 digits of the SHA-256 of the result. SOURCES has the root and the path only.

mod sha256;

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;

/// splitmix64
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn of<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[self.below(v.len())]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Word,
    Name,
    Number,
    Text,
    Char,
    Sign,
    Bracket,
    Attribute,
    Comment,
}
#[derive(Clone, Copy, Debug)]
struct Token {
    kind: Kind,
    from: usize,
    to: usize,
}

const TYPES: &[&str] = &["int", "nat", "bool", "real", "char", "string", "object", "object?", "ORDINAL", "bv8", "bv0", "bv64", "seq<int>", "seq", "set<int>", "iset<nat>", "multiset<int>", "map<int, bool>", "imap<int, int>", "array<int>", "array?<real>", "array2<int>", "int -> int", "int ~> bool", "int --> int", "(int, bool)", "()", "seq<seq<int>>", "set<object>", "set<int -> int>", "fp64", "map<int>", "array", "T", "_"];
const DECLARE: &[&str] = &["method", "function", "predicate", "lemma", "class", "datatype", "codatatype", "type", "newtype", "trait", "module", "const", "iterator", "constructor", "import", "export", "var", "field"];
const MODIFY: &[&str] = &["ghost", "static", "abstract", "opaque", "twostate", "least", "greatest", "opened", "protected", "replaceable", "refines", "nameonly", "older", "new", "extends", "{:axiom}", "{:extern}", "{:opaque}", "{:verify false}", "{:fuel 3}", "{:induction false}", "{:autocontracts}", "{:tailrecursion}", "{:termination false}", "{:print}", "{:nativeType \"byte\"}", "{:trigger 1}", "{:only}", "{:test}", "{:main}", "@Axiom", "@Fuel(3)", "@Unknown", "@Induction(x)"];
const CLAUSE: &[&str] = &["requires", "ensures", "invariant", "decreases", "modifies", "reads", "witness", "yield"];
const STATEMENT: &[&str] = &["if", "while", "for", "forall", "return", "assert", "assume", "expect", "break", "continue", "match", "calc", "print", "modify", "reveal", "hide", "label", "yield", "new", "case", "else", "then", "exists", "forall", "by", "where", "in"];
const VALUE: &[&str] = &["0", "1", "-1", "1.0", "0x10", "1_000", "2147483648", "18446744073709551616", "1e3", "null", "this", "true", "false", "\"text\"", "'c'", "[]", "{}", "iset{}", "map[]", "multiset{}", "*", "_", "()", "(1, 2)", "old(x)", "fresh(x)", "allocated(x)", "unchanged(this)", "|x|", "x => x", "(x: int) => x", "if true then 1 else 2", "new int[3]", "new object", "x.y", "x[0]", "x[0..]", "x[0 := 1]", "set y | y > 0", "forall y :: y > 0", "map y | 0 <= y < 3 :: y", "seq(3, i => i)", "var y := 1; y", "assert false; 1", "a!b", "x as int", "x is int", "f(1)", "f(y := 1)", "D.C", "(ghost 1, 2)", "@Unknown 1", "`x", "this`x", "0.5", "{1, true}", "[1, 'c']"];
const SIGNS: &[&str] = &["+", "-", "*", "/", "%", "==", "!=", "<", "<=", ">", ">=", "&&", "||", "==>", "<==", "<==>", ":=", ":|", ":-", "=", ":", "::", ";", ",", ".", "..", "|", "!", "!!", "&", "^", "<<", ">>", "=>", "->", "~>", "-->", "@", "#", "`", "?", "in", "!in", "==#[1]", "||", "$", "\\", "...", "<-"];
const WORDS: &[&str] = &["abstract", "allocated", "as", "assert", "assume", "bool", "break", "by", "calc", "case", "char", "class", "codatatype", "const", "constructor", "continue", "copredicate", "colemma", "datatype", "decreases", "else", "ensures", "exists", "expect", "export", "extends", "false", "for", "forall", "fresh", "function", "ghost", "greatest", "hide", "if", "imap", "import", "in", "include", "inductive", "int", "invariant", "is", "iset", "iterator", "label", "least", "lemma", "map", "match", "method", "modifies", "modify", "module", "multiset", "nameonly", "nat", "new", "newtype", "null", "object", "old", "older", "opaque", "opened", "ORDINAL", "predicate", "print", "provides", "reads", "real", "refines", "requires", "return", "returns", "reveal", "reveals", "seq", "set", "static", "string", "then", "this", "to", "downto", "trait", "true", "twostate", "type", "unchanged", "var", "where", "while", "witness", "yield", "yields", "opaque", "replaceable", "protected"];
const ODD: &[&str] = &["\u{e9}", "\u{1F600}", "\u{0}", "\t", "\u{b}", "\u{2028}", "\u{feff}", "\u{200b}", "\u{202e}", "\u{ffff}", "\u{301}", "\r", "\\q", "\\u12", "\\U{110000}", "\\U{D800}", "\\u{41}", "\\", "\"", "'", "\n", "*/", "/*", "//", "{:", "\u{a0}", "\u{2264}", "\\0", "\\x41", "\\uD800", "\u{df}", "\u{130}"];

fn tokens(s: &str) -> Vec<Token> {
    let b = s.as_bytes();
    let (mut i, mut out) = (0, vec![]);
    let name = |c: u8| c.is_ascii_alphanumeric() || b"_'?".contains(&c) || c >= 128;
    while i < b.len() {
        let from = i;
        let kind = if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        } else if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            Kind::Comment
        } else if b[i..].starts_with(b"/*") {
            let mut depth = 0;
            loop {
                if b[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if b[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
                if depth == 0 || i >= b.len() {
                    break;
                }
            }
            Kind::Comment
        } else if b[i] == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' && b[i] != b'\n' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
            Kind::Text
        } else if b[i] == b'\'' && b[i + 1..].iter().take(9).any(|c| *c == b'\'') && b.get(i + 1) != Some(&b'\'') {
            i += 1;
            while b[i] != b'\'' {
                i += if b[i] == b'\\' { 2 } else { 1 };
                if i >= b.len() {
                    break;
                }
            }
            i += 1;
            Kind::Char
        } else if b[i].is_ascii_digit() {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.' && b.get(i + 1).is_some_and(|c| c.is_ascii_digit())) {
                i += 1;
            }
            Kind::Number
        } else if name(b[i]) {
            while i < b.len() && name(b[i]) {
                i += 1;
            }
            Kind::Name
        } else if b[i..].starts_with(b"{:") {
            i += 2;
            Kind::Attribute
        } else if b"()[]{}".contains(&b[i]) {
            i += 1;
            Kind::Bracket
        } else {
            let mut n = 1;
            for x in SIGNS {
                if !x.starts_with(char::is_alphabetic) && x.len() > n && b[i..].starts_with(x.as_bytes()) {
                    n = x.len();
                }
            }
            i += n;
            Kind::Sign
        };
        i = i.min(b.len());
        while !s.is_char_boundary(i) {
            i += 1;
        }
        let kind = if kind == Kind::Name && WORDS.contains(&&s[from..i]) { Kind::Word } else { kind };
        out.push(Token { kind, from, to: i });
    }
    out
}

fn splice(s: &str, from: usize, to: usize, by: &str) -> String {
    format!("{}{by}{}", &s[..from], &s[to..])
}

/// One mistake. None if there is no place for this kind of mistake.
fn once(s: &str, d: &mut Dice) -> Option<String> {
    let all = tokens(s);
    let t: Vec<Token> = all.iter().copied().filter(|t| t.kind != Kind::Comment).collect();
    if t.is_empty() {
        return None;
    }
    let text = |k: Token| &s[k.from..k.to];
    let which = |d: &mut Dice, f: &dyn Fn(usize) -> bool| -> Option<usize> {
        let v: Vec<usize> = (0..t.len()).filter(|i| f(*i)).collect();
        if v.is_empty() { None } else { Some(v[d.below(v.len())]) }
    };
    let i = d.below(t.len());
    let k = t[i];
    // to the end of a clause or a statement: `;`, `{`, `}` or another clause at the same depth
    let end = |from: usize, statement: bool| -> usize {
        let mut depth = 0i32;
        for (j, x) in t.iter().enumerate().skip(from) {
            match text(*x) {
                "(" | "[" => depth += 1,
                ")" | "]" => depth -= 1,
                ";" if depth <= 0 => return if statement { x.to } else { x.from },
                "{" | "}" if depth <= 0 && j > from => return x.from,
                w if depth <= 0 && j > from && !statement && CLAUSE.contains(&w) => return x.from,
                _ => {}
            }
            if depth < 0 {
                return x.from;
            }
        }
        s.len()
    };
    Some(match d.below(22) {
        0 => splice(s, k.from, k.to, ""),
        1 => splice(s, k.to, k.to, &format!(" {}", text(k))),
        2 => {
            let n = *t.get(i + 1)?;
            format!("{}{}{}{}{}", &s[..k.from], text(n), &s[k.to..n.from], text(k), &s[n.to..])
        }
        // another one of the same kind
        3 | 4 => {
            let by = match k.kind {
                Kind::Word if DECLARE.contains(&text(k)) => d.of(DECLARE),
                Kind::Word if CLAUSE.contains(&text(k)) => d.of(CLAUSE),
                Kind::Word if STATEMENT.contains(&text(k)) => d.of(STATEMENT),
                Kind::Word => d.of(WORDS),
                Kind::Sign => d.of(SIGNS),
                Kind::Bracket => d.of(&["(", ")", "[", "]", "{", "}", "<", ">"]),
                Kind::Attribute => "{",
                Kind::Number | Kind::Text | Kind::Char => d.of(VALUE),
                Kind::Name => d.of(WORDS),
                Kind::Comment => "",
            };
            splice(s, k.from, k.to, by)
        }
        5 => {
            let i = which(d, &|i| t[i].kind == Kind::Sign)?;
            splice(s, t[i].from, t[i].to, d.of(SIGNS))
        }
        // another name of the file
        6..=8 => {
            let i = which(d, &|i| t[i].kind == Kind::Name)?;
            let j = which(d, &|j| t[j].kind == Kind::Name && text(t[j]) != text(t[i]))?;
            splice(s, t[i].from, t[i].to, text(t[j]))
        }
        // another type
        9 | 10 => {
            let i = which(d, &|i| i > 0 && text(t[i - 1]) == ":" && matches!(t[i].kind, Kind::Name | Kind::Word) || TYPES.contains(&text(t[i])))?;
            splice(s, t[i].from, t[i].to, d.of(TYPES))
        }
        // a clause less, or one that says something else
        11 => {
            let i = which(d, &|i| CLAUSE.contains(&text(t[i])))?;
            splice(s, t[i].from, end(i, false), "")
        }
        12 => {
            let i = which(d, &|i| CLAUSE.contains(&text(t[i])))?;
            let v = d.of(VALUE);
            splice(s, t[i].from, t[i].from, &format!("{} {v}\n", d.of(CLAUSE)))
        }
        // a bracket too many
        13 => splice(s, k.from, k.from, d.of(&["(", ")", "[", "]", "{", "}", "<", ">", "/*", "*/", "{:"])),
        // something unusual in a text or a comment, or in the middle of the program
        14 => {
            let v: Vec<&Token> = all.iter().filter(|x| matches!(x.kind, Kind::Text | Kind::Char | Kind::Comment)).collect();
            let x = if v.is_empty() || d.below(4) == 0 { k } else { *v[d.below(v.len())] };
            let mut at = x.from + 1 + d.below((x.to - x.from).saturating_sub(1));
            while !s.is_char_boundary(at) {
                at -= 1;
            }
            splice(s, at, at, d.of(ODD))
        }
        // a word more before a declaration
        15 | 16 => {
            let i = which(d, &|i| DECLARE.contains(&text(t[i])))?;
            let at = if d.below(3) == 0 { t[i].to } else { t[i].from };
            splice(s, at, at, &format!(" {} ", d.of(MODIFY)))
        }
        // a value instead of a name or a value
        17 | 18 => {
            let i = which(d, &|i| matches!(t[i].kind, Kind::Name | Kind::Number | Kind::Text | Kind::Char) || ["true", "false", "null", "this"].contains(&text(t[i])))?;
            splice(s, t[i].from, t[i].to, d.of(VALUE))
        }
        // a statement twice, or somewhere else, or not at all
        19 | 20 => {
            let i = which(d, &|i| i > 0 && [";", "{", "}"].contains(&text(t[i - 1])) && text(t[i]) != "}")?;
            let e = end(i, true);
            let part = s[t[i].from..e].to_string();
            match d.below(3) {
                0 => splice(s, t[i].from, e, ""),
                1 => splice(s, e, e, &format!("\n{part}")),
                _ => {
                    let j = which(d, &|j| j > 0 && [";", "{", "}"].contains(&text(t[j - 1])))?;
                    splice(s, t[j].from, t[j].from, &format!("{part}\n"))
                }
            }
        }
        // a statement or a declaration that is not there yet
        _ => {
            let i = which(d, &|i| [";", "{", "}"].contains(&text(t[i])))?;
            let v = d.of(VALUE);
            let w = d.of(VALUE);
            let y = d.of(TYPES);
            let new = match d.below(24) {
                0 => format!("var z := {v};"),
                1 => format!("var z: {y} := {v};"),
                2 => format!("x := {v};"),
                3 => format!("assert {v};"),
                4 => format!("return {v};"),
                5 => format!("yield {v};"),
                6 => "break;".to_string(),
                7 => "continue L;".to_string(),
                8 => format!("while {v} {{ }}"),
                9 => format!("for i := {v} to {w} {{ }}"),
                10 => format!("forall i | {v} ensures {w} {{ }}"),
                11 => format!("match {v} {{ case {w} => }}"),
                12 => format!("calc {{ {v}; {w}; }}"),
                13 => format!("print {v};"),
                14 => format!("modify {v};"),
                15 => format!("reveal {v};"),
                16 => format!("var z :| {v};"),
                17 => format!("var z :- {v};"),
                18 => format!("const c: {y} := {v}\n"),
                19 => format!("type Y = z: {y} | {v} witness {w}\n"),
                20 => format!("newtype N = z: {y} | {v}\n"),
                21 => format!("function F(z: {y} := {v}): {} {{ {w} }}\n", d.of(TYPES)),
                22 => format!("datatype D = C(z: {y}) | C(z: {}) {{ const c := {v} }}\n", d.of(TYPES)),
                _ => format!("method M(z: {y}) returns (r: {}) decreases {v} modifies {w} {{ }}\n", d.of(TYPES)),
            };
            splice(s, t[i].to, t[i].to, &format!(" {new} "))
        }
    })
}

/// One mistake, or two in a third of all cases.
fn mutant(s: &str, seed: u64) -> String {
    let mut d = Dice(seed);
    let n = if d.below(3) == 0 { 2 } else { 1 };
    let (mut now, mut made) = (s.to_string(), 0);
    for _ in 0..50 {
        if let Some(x) = once(&now, &mut d).filter(|x| *x != now) {
            now = x;
            made += 1;
            if made == n {
                break;
            }
        }
    }
    now
}

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut roots: HashMap<String, PathBuf> = HashMap::new();
    let mut a: Vec<&str> = vec![];
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--root" {
            let (n, d) = args.get(i + 1).and_then(|x| x.split_once('=')).unwrap_or_else(|| fail("--root NAME=DIR"));
            roots.insert(n.into(), d.into());
            i += 2;
        } else {
            a.push(&args[i]);
            i += 1;
        }
    }
    let read = |root: &str, path: &str| -> String {
        let p = roots.get(root).unwrap_or_else(|| fail(&format!("where is {root}? Use --root {root}=DIR"))).join(path);
        String::from_utf8(std::fs::read(&p).unwrap_or_else(|e| fail(&format!("{}: {e}", p.display())))).unwrap_or_else(|_| fail(&format!("{} is not UTF-8", p.display())))
    };
    match a.as_slice() {
        ["make", list, out] => {
            let dir = PathBuf::from(out).join("mutants");
            std::fs::create_dir_all(&dir).unwrap_or_else(|e| fail(&format!("{}: {e}", dir.display())));
            let mut jobs = String::new();
            let (mut n, mut bad) = (0, 0);
            for l in std::fs::read_to_string(list).unwrap_or_else(|e| fail(&format!("{list}: {e}"))).lines() {
                let c: Vec<&str> = l.split('\t').collect();
                let m = mutant(&read(c[1], c[2]), c[3].parse().unwrap_or_else(|_| fail(l)));
                if !sha256::hex(m.as_bytes()).starts_with(c[4]) {
                    println!("{}: not the same as when the list was made", c[0]);
                    bad += 1;
                }
                std::fs::write(dir.join(format!("{}.dfy", c[0])), m).unwrap_or_else(|e| fail(&format!("{}: {e}", c[0])));
                jobs += &format!("{0}\tmutants\t--allow-warnings\t{0}.dfy\n", c[0]);
                n += 1;
            }
            let name = std::path::Path::new(list).file_name().unwrap_or_else(|| fail(list));
            std::fs::write(PathBuf::from(out).join(name), jobs).unwrap_or_else(|e| fail(&format!("{out}: {e}")));
            println!("{n} programs, {bad} not as they should be");
            std::process::exit((bad > 0) as i32);
        }
        ["tries", sources, n, seed] => {
            let (n, seed): (u64, u64) = (n.parse().unwrap(), seed.parse().unwrap());
            let mut out = std::io::BufWriter::new(std::io::stdout().lock());
            let mut k = 0u64;
            for l in std::fs::read_to_string(sources).unwrap().lines() {
                let (r, p) = l.split_once('\t').unwrap();
                let s = read(r, p);
                for _ in 0..n {
                    k += 1;
                    let x = Dice(seed.wrapping_add(k)).next() >> 24;
                    let m = mutant(&s, x);
                    if m != s {
                        writeln!(out, "t{k:06}\t{r}\t{p}\t{x}\t{}", &sha256::hex(m.as_bytes())[..16]).unwrap();
                    }
                }
            }
        }
        _ => fail("mutants make LIST OUT --root NAME=DIR ... | mutants tries SOURCES N SEED --root NAME=DIR ..."),
    }
}
