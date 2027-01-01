//! Names in Blood for types, methods and fields. They stay as close to the original as Blood lets them, and are the same in every run.

use crate::reach::Fun;
use crate::types::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Mutex;

/// Words of the language, and types that every program has.
const TAKEN: &[&str] = &[
    "Vec", "Box", "Option", "Result", "Map", "Set", "Ordering", "NotFound", "Eq", "Ord", "Hash", "Show", "Default", "Copy", "Clone", "Discard", "Storable", "Shared", "Mutex", "Atomic", "OrderedMap", "SecureMap", "Overflow",
    "VM", "Th", "Ex", "Loc", "Os", "Mem", "Park", "Gates", "Tables", "Words", "Pairs", "Hardware", "Arr", "Self", "Str", "Object", "Json", "Portable", "Shareable", "Iter", "Tape", "Draw", "Log", "Redacted", "ReadMap", "Row", "StatBuf", "TimeSpec", "PollFd", "Ptr", "Errno",
];
const WORDS: &[&str] = &[
    "as", "break", "catch", "const", "continue", "defer", "else", "enum", "errdefer", "fail", "fails", "false", "fn", "for", "from", "if", "impl", "in", "is", "layer", "let", "linear", "loop", "match", "move", "mut", "namespace", "needs", "priv", "provide", "pub", "recur", "region", "return", "scope", "service", "struct",
    "test", "trait", "true", "try", "type", "view", "where", "while", "with", "fork", "bundle", "extern", "shareable", "requires", "ensures", "assert", "race", "all", "dyn", "self", "use", "copy", "async", "await", "yield", "do", "bool", "str", "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "f32", "f64", "buf", "pkg", "vm", "th", "cx", "sf", "default", "invariant", "budget", "inline", "union", "static", "var", "import", "export", "macro", "derive",
];

/// The name with only letters, digits and `_`.
/// Blood's names have at most 128 bytes. The end of a longer one becomes a number that is made of all of it.
pub fn short_name(n: String) -> String {
    if n.len() <= 110 {
        return n;
    }
    let h = n.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{}_{:08x}", &n[..100], h as u32)
}
pub fn clean(s: &str) -> String {
    let mut r = String::new();
    for c in s.chars() {
        match c {
            c if c.is_ascii_alphanumeric() || c == '_' => r.push(c),
            '<' | '>' | '|' | '$' | '`' => {
                if !r.is_empty() && !r.ends_with('_') {
                    r.push('_');
                }
            }
            '.' | '+' | '-' | '=' | ',' | '/' => {
                if !r.ends_with('_') {
                    r.push('_');
                }
            }
            _ => r.push('u'),
        }
    }
    while r.ends_with('_') && r.len() > 1 {
        r.pop();
    }
    if r.is_empty() || r.starts_with(|c: char| c.is_ascii_digit()) {
        r.insert(0, 'n');
    }
    r
}
/// The name of a local variable or an argument.
pub fn local(s: &str) -> String {
    let mut n = clean(s.trim_start_matches('@'));
    if n.starts_with('_') || n.starts_with(|c: char| c.is_ascii_uppercase()) {
        n = format!("v{n}");
    }
    if WORDS.contains(&n.as_str()) || n == "this" && s != "this" {
        n.push('_');
    }
    n
}
/// The name of a type without what stands around it: `List` for ``List`1``.
fn short(d: &TDef) -> String {
    let n = clean(d.name.split('`').next().unwrap());
    let n = if n.starts_with(|c: char| c.is_ascii_uppercase()) { n } else { format!("T{}", n.trim_start_matches('_')) };
    match d.outer {
        Some(o) => format!("{}_{n}", short(o)),
        None => n,
    }
}

#[derive(Default)]
pub struct Names {
    defs: HashMap<&'static TDef, String>,
    funs: HashMap<Fun, String>,
    /// The types that the written code names, and the functions for fields that it uses.
    used: Mutex<BTreeMap<String, Ty>>,
    accessors: Mutex<BTreeSet<String>>,
}

impl Names {
    /// Gives each definition a name of its own: the short one for the first, with more of its namespace for others.
    pub fn new(mut all: Vec<&'static TDef>) -> Names {
        all.sort_by_key(|d| (d.module.m.name != "System.Private.CoreLib", d.ns.to_string(), d.full(), d.params, d.module.m.name.clone(), d.row));
        all.dedup();
        let mut taken: HashSet<String> = TAKEN.iter().map(|s| s.to_string()).chain(crate::natives::taken()).collect();
        let mut n = Names::default();
        // What the code written by hand calls a type stays its name, whatever else the program has.
        let fixed: HashMap<&'static TDef, String> = crate::natives::called().into_iter().map(|(n, d)| (d, n)).collect();
        taken.extend(fixed.values().cloned());
        let words = crate::natives::words();
        let mut several: HashMap<String, usize> = HashMap::new();
        all.iter().for_each(|d| *several.entry(short(d)).or_default() += 1);
        let mut unclear = vec![];
        for d in all {
            if let Some(name) = fixed.get(d) {
                n.defs.insert(d, name.clone());
                continue;
            }
            let s = match (d.is("System", "Object"), d.is("System", "String")) {
                (true, _) => {
                    n.defs.insert(d, "Object".into());
                    continue;
                }
                (_, true) => {
                    n.defs.insert(d, "Str".into());
                    continue;
                }
                _ => {
                    // Constants for texts, classes and frames begin like this: S1_text, C_Class, FRAME_Struct.
                    let s = short(d);
                    let text = s.strip_prefix('S').is_some_and(|r| { let r = r.trim_start_matches(|c: char| c.is_ascii_digit()); r.len() + 1 < s.len() && (r.is_empty() || r.starts_with('_')) });
                    if text || ["C_", "FRAME_", "K_", "F_", "M_", "T_", "G_", "EX_", "B_", "H_", "W_", "E_", "L_"].iter().any(|p| s.starts_with(p) || format!("{s}_") == **p) { format!("T{s}") } else { s }
                }
            };
            let outer = {
                let mut o = d;
                while let Some(x) = o.outer {
                    o = x;
                }
                o
            };
            let last = clean(outer.ns.rsplit('.').next().unwrap_or(""));
            let tries = [s.clone(), format!("{s}_{}", d.params), format!("{s}_{last}"), format!("{s}_{last}_{}", d.params), format!("{s}_{}_{}", clean(outer.ns), d.params), format!("{s}_{}_{}_{}", clean(&d.module.m.name), clean(outer.ns), d.params)];
            let tries = tries.into_iter().map(short_name);
            let name = tries.chain((2..).map(|i| short_name(format!("{s}_{i}")))).find(|t| !taken.contains(t)).unwrap();
            // The types of the core library get their names first.
            if let Some(f) = words.get(&name).filter(|_| several[&short(d)] > 1 && d.module.m.name != "System.Private.CoreLib") {
                unclear.push(format!("{f}: // called: {name} {} {}", d.module.m.name, d.full()));
            }
            taken.insert(name.clone());
            n.defs.insert(d, name);
        }
        assert!(unclear.is_empty(), "several types could have these names, so the code written by hand has to say which one it means:\n{}", unclear.join("\n"));
        n
    }
    pub fn def(&self, d: &'static TDef) -> &str {
        self.defs.get(d).unwrap_or_else(|| panic!("{} has no name", d.full()))
    }
    /// Whether the program has the class of a type, so that there is a name for it.
    pub fn has(&self, t: Ty) -> bool {
        match t.0.k {
            Kind::Def(d, a) => d.prim.is_some() || self.defs.contains_key(d) && a.iter().all(|t| t.is_ref() || self.has(*t)),
            _ => true,
        }
    }
    /// The Blood type of a value. Classes differ by their definition, and by the structs among their arguments.
    pub fn ty(&self, t: Ty) -> String {
        match t.0.k {
            Kind::ByRef(_) => "Loc".into(),
            Kind::Any(_) => "Object".into(),
            Kind::Array(_) | Kind::Multi(..) => "Arr".into(),
            Kind::Missing(_) => "Object".into(),
            _ => match t.number() {
                Some(p) => p.blood().into(),
                None => self.class(t),
            },
        }
    }
    /// The name of a class or a struct, a number too.
    pub fn class(&self, t: Ty) -> String {
        let n = short_name(self.class_name(t));
        if self.used.lock().unwrap().insert(n.clone(), t.plain()).is_none() && t.is_struct() {
            // Its fields need their types, too.
            for f in crate::emit::fields(t.plain()) {
                self.ty(f.ty);
            }
        }
        n
    }
    pub fn used(&self) -> Vec<(String, Ty)> {
        self.used.lock().unwrap().iter().map(|(n, t)| (n.clone(), *t)).collect()
    }
    pub fn accessor(&self, s: String) {
        self.accessors.lock().unwrap().insert(s);
    }
    pub fn accessors(&self) -> Vec<String> {
        self.accessors.lock().unwrap().iter().cloned().collect()
    }
    fn class_name(&self, t: Ty) -> String {
        match t.0.k {
            Kind::Def(d, a) => {
                let n = self.def(d);
                if a.iter().all(|t| t.is_ref()) {
                    return n.to_string();
                }
                format!("{n}_{}", a.iter().map(|t| self.arg(*t)).collect::<Vec<_>>().join("_"))
            }
            Kind::Array(_) | Kind::Multi(..) => "Arr".into(),
            Kind::Any(_) | Kind::Missing(_) => "Object".into(),
            _ => clean(&t.to_string()),
        }
    }
    fn arg(&self, t: Ty) -> String {
        if t.is_ref() {
            return "R".into();
        }
        match t.0.k {
            Kind::Def(d, []) => d.prim.map_or_else(|| self.def(d).to_string(), |p| p.name().to_string()),
            Kind::Def(..) => self.class(t),
            _ => "U".into(),
        }
    }
    /// The name of a type with all its arguments, for the number of its class.
    pub fn exact(&self, t: Ty) -> String {
        match t.0.k {
            Kind::Def(d, a) => {
                let mut n = self.def(d).to_string();
                for x in a {
                    n.push('_');
                    n.push_str(&self.exact(*x));
                }
                n
            }
            Kind::Array(t) => format!("{}_s", self.exact(t)),
            Kind::Multi(t, r) => format!("{}_s{r}", self.exact(t)),
            Kind::ByRef(t) | Kind::Ptr(t) => format!("{}_p", self.exact(t)),
            Kind::Missing(n) => clean(n),
            _ => clean(&t.to_string()),
        }
    }

    /// Gives all functions names.
    pub fn functions(&mut self, all: &[Fun], lendable: &dyn Fn(Meth) -> u64) {
        // How often a name occurs among the methods of a type decides whether it needs the types of its arguments.
        let mut taken: HashSet<String> = HashSet::new();
        let mut l: Vec<Fun> = all.to_vec();
        l.sort_by_cached_key(|f| (f.meth().0.def.module.m.name.clone(), f.meth().0.def.row, f.meth().exact(), matches!(f, Fun::New(_)), matches!(f, Fun::Code(_, 0)), if let Fun::Code(_, l) = f { *l } else { 0 }));
        for f in l {
            let m = f.meth();
            let d = m.0.def;
            let mut n = match (f, d.name) {
                (Fun::New(_), _) => "new".to_string(),
                (_, ".ctor") => "init".into(),
                (_, ".cctor") => "start".into(),
                (_, n) => {
                    let n = clean(n.rsplit('.').next().filter(|x| !x.is_empty()).unwrap_or(n));
                    if WORDS.contains(&n.as_str()) || n == "new" || n == "init" || n == "start" { format!("{n}_") } else { n }
                }
            };
            let same = |x: &MDef| x.name == d.name && x.row != d.row;
            if d.owner().methods.iter().any(|x| same(x)) {
                for t in &d.sig().params {
                    n.push('_');
                    n.push_str(&self.param(*t));
                }
            }
            if m.0.args.iter().any(|t| !t.is_ref()) || m.0.args.len() > 0 && d.owner().methods.iter().any(|x| same(x)) {
                for t in m.0.args {
                    n.push('_');
                    n.push_str(&self.arg(*t));
                }
            }
            if let Fun::Code(m, l) = f {
                let can = lendable(m);
                if l != can {
                    n.push_str(if l == 0 { "_at" } else { "_part" });
                }
            }
            let n = short_name(n);
            let class = self.class(m.0.owner);
            let mut name = format!("{class}.{n}");
            let mut i = 1;
            while !taken.insert(name.clone()) {
                i += 1;
                name = format!("{class}.{n}_{i}");
            }
            self.funs.insert(f, name);
        }
    }
    pub fn param(&self, t: Ty) -> String {
        match t.0.k {
            Kind::Def(d, _) => match d.prim {
                Some(p) => p.name().to_string(),
                None => clean(d.name.split('`').next().unwrap()),
            },
            Kind::Array(t) => format!("{}s", self.param(t)),
            Kind::Multi(t, r) => format!("{}s{r}", self.param(t)),
            Kind::ByRef(t) => format!("ref_{}", self.param(t)),
            Kind::Ptr(t) => format!("ptr_{}", self.param(t)),
            Kind::Var(n) => format!("T{n}"),
            Kind::MVar(n) => format!("M{n}"),
            _ => "F".into(),
        }
    }
    pub fn fun(&self, f: Fun) -> &str {
        self.funs.get(&f).unwrap_or_else(|| panic!("{f:?} has no name"))
    }
    /// The name of a field, for the functions that read and write it.
    pub fn field(&self, f: &FDef) -> String {
        let n = f.name.strip_prefix('<').and_then(|n| n.split_once(">k__BackingField").map(|x| x.0)).unwrap_or(f.name);
        let mut n = clean(n);
        // Two fields of a type can have names that only differ in what Blood does not allow.
        let same = f.owner().fields.iter().filter(|x| x.row < f.row && clean(x.name.strip_prefix('<').and_then(|n| n.split_once(">k__BackingField").map(|x| x.0)).unwrap_or(x.name)) == n).count();
        if same > 0 {
            n = format!("{n}{}", same + 1);
        }
        if n.starts_with(|c: char| c.is_ascii_digit()) {
            n.insert(0, 'n');
        }
        n
    }
}
