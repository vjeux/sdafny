//! What the runtime does itself: methods that .NET has no code for, or that it has in the machine's language. The functions in `runtime/` say which
//! method they stand for, in a comment above them:
//!
//!     /// .NET: System.Buffer.Memmove(System.Byte&,System.Byte&,System.UIntPtr)
//!
//! A function can also stand for a method only where one certain other method calls it:
//!
//!     /// .NET in Microsoft.Dafny.DafnyOptions.CopyTo: System.Type.GetFields(System.Reflection.BindingFlags)

use crate::ir::*;
use crate::types::*;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// What a function needs, or can do.
pub const VM: u32 = 1;
pub const TH: u32 = 2;
pub const OS: u32 = 4;
pub const FAILS: u32 = 8;
/// The collector can run while it runs.
pub const GC: u32 = 16;

#[derive(Debug, PartialEq)]
pub struct Native {
    /// The function in Blood.
    pub name: String,
    /// The types of its parameters there, and of the result.
    pub params: Vec<String>,
    pub ret: String,
    /// Which of them it borrows.
    pub lent: u64,
    pub fx: u32,
    /// It makes boxes for the elements of arrays.
    pub boxes: bool,
}

static NATIVES: OnceLock<HashMap<String, Native>> = OnceLock::new();
/// The same for calls in one method alone: by the names of both.
static INSIDE: OnceLock<HashMap<(String, String), Native>> = OnceLock::new();
/// The function for a call of a method that another one makes.
pub fn inside(by: Meth, m: Meth) -> Option<&'static Native> {
    let all = INSIDE.get()?;
    if all.is_empty() {
        return None;
    }
    let by = by.0.def.full();
    if !all.keys().any(|k| k.0 == by) {
        return None;
    }
    let k = (by, key(m.0.def));
    let f = all.get(&k)?;
    MET.lock().unwrap().insert(k);
    // Such a function has types for references. What is generic has others for numbers and structs.
    m.0.args.iter().all(|t| t.is_ref()).then_some(f)
}
static MET: Mutex<std::collections::BTreeSet<(String, String)>> = Mutex::new(std::collections::BTreeSet::new());
/// Functions for calls in one method that no method has made: a name could be wrong. Only of methods that the program has.
pub fn unmet(has: &std::collections::HashSet<String>) -> Vec<String> {
    let met = MET.lock().unwrap();
    let mut v: Vec<String> = INSIDE.get().unwrap().keys().filter(|k| !met.contains(*k) && has.contains(&k.0)).map(|k| format!("{}: {}", k.0, k.1)).collect();
    v.sort();
    v
}
/// The files that `read` has read, and whether each belongs to one program alone.
static SOURCES: Mutex<Vec<(std::path::PathBuf, String, bool)>> = Mutex::new(vec![]);
/// The texts of those files.
pub fn sources() -> Vec<String> {
    SOURCES.lock().unwrap().iter().map(|x| x.1.clone()).collect()
}
/// Names behind `/// .NET` in the parts of one program that no assembly has. Nobody would ever call the functions behind them, and nobody would notice.
pub fn lost() -> Vec<String> {
    let all = loaded();
    let has = |n: &str| {
        let c = n.split('(').next().unwrap();
        let c = c.strip_suffix("..cctor").or_else(|| c.strip_suffix("..ctor")).unwrap_or_else(|| c.rsplit_once('.').unwrap().0);
        let mut of = all.iter().flat_map(|m| m.types()).filter(|t| t.full() == c).flat_map(|t| &t.methods);
        of.any(|m| if n.contains('(') { key(m) == n } else { m.full() == n })
    };
    let mut v = vec![];
    for (f, s, _) in SOURCES.lock().unwrap().iter().filter(|x| x.2) {
        for l in s.lines().map(|l| l.trim()) {
            let Some(n) = l.strip_prefix("/// .NET: ").or(l.strip_prefix("/// .NET in ")) else { continue };
            v.extend(n.trim().split(": ").filter(|n| !n.contains('!') && !has(n)).map(|n| format!("{}: {n}", f.display())));
        }
    }
    v
}
/// Calls in code written by hand of static methods whose class has an initializer that must run before. `of` has each such method of the program, and the function that starts its class: that has to stand in front of the call, in the same function.
pub fn unstarted(of: &HashMap<String, String>) -> Vec<String> {
    let mut v = vec![];
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.';
    for (f, s, _) in SOURCES.lock().unwrap().iter() {
        let mut seen: Vec<&str> = vec![];
        for (i, l) in s.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
            if l.starts_with(|c: char| !c.is_whitespace() && c != '}') {
                seen.clear();
            }
            // The names in front of a bracket, from the left to the right.
            for (at, _) in l.match_indices('(') {
                let name = &l[l[..at].rfind(|c| !part(c)).map_or(0, |k| k + 1)..at];
                if name.starts_with("on_") {
                    seen.push(name);
                } else if let Some(start) = of.get(name).filter(|s| !seen.contains(&s.as_str())) {
                    v.push(format!("{}:{}: {name} without {start}", f.display(), i + 1));
                }
            }
        }
    }
    v
}
/// Methods that the runtime needs: each one, and whether the class of the object says which one runs.
static NEEDS: Mutex<Vec<(String, bool)>> = Mutex::new(vec![]);
/// Classes of which the runtime makes objects, or arrays of them.
static MAKES: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn makes() -> Vec<Ty> {
    let one = |n: &str| {
        let (e, array) = n.strip_suffix("[]").map_or((n, false), |e| (e, true));
        // One of another library has the name of that in front.
        let t = e.split_once(' ').map_or_else(|| library_class(e).own(), |(a, c)| written(assembly(a).unwrap(), c).unwrap());
        if array { Ty::array(t) } else { t }
    };
    MAKES.lock().unwrap().iter().map(|n| one(n)).collect()
}
/// Classes that the program makes objects of by their names: the assembly, and the class. Nothing in the code says so.
static BY_NAME: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
pub fn by_name() -> Vec<Ty> {
    BY_NAME.lock().unwrap().iter().filter_map(|(a, c)| written(assembly(a)?, c)).collect()
}
/// A type as .NET writes it, with arguments between brackets: ``System.Collections.Generic.List`1[System.String]``, and with `[]` behind an array. The first name is looked up in the assembly, and those of the arguments where they can be found.
fn written(m: &'static Mod, name: &str) -> Option<Ty> {
    // An argument of the type that a line is about.
    if let Some(n) = name.strip_prefix('!') {
        return Some(Ty::var(n.parse().unwrap()));
    }
    // One of another library can have the name of that in front.
    if let Some((a, n)) = name.split_once(' ').filter(|(a, _)| !a.contains('[')) {
        return written(assembly(a)?, n);
    }
    if let Some(e) = name.strip_suffix("[]") {
        return Some(Ty::array(written(m, e)?));
    }
    let find = |m: &'static Mod, n: &str| m.types().iter().copied().find(|t| t.full() == n);
    let (n, args) = name.split_once('[').map_or((name, None), |(n, a)| (n, Some(a.strip_suffix(']').unwrap())));
    let d = find(m, n).or_else(|| find(core(), n)).unwrap_or_else(|| library_class(n));
    let Some(args) = args else { return Some(d.own()) };
    let (mut l, mut depth, mut from) = (vec![], 0, 0);
    for (i, c) in args.char_indices().chain([(args.len(), ',')]) {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            ',' if depth == 0 => {
                l.push(written(m, args[from..i].trim())?);
                from = i + 1;
            }
            _ => {}
        }
    }
    Some(Ty::def(d, &l))
}
/// Generic methods that the program names only while it runs: the assembly, the name, and the type that is their argument.
static GENERIC: Mutex<Vec<(String, String, String)>> = Mutex::new(vec![]);
/// Each one that the program has, by the number of its method.
pub fn generic() -> Vec<Meth> {
    let mut v: Vec<Meth> = vec![];
    for (a, m, t) in GENERIC.lock().unwrap().iter() {
        let (t_module, t) = t.split_once(' ').unwrap_or((a.as_str(), t.as_str()));
        let (Some(module), Some(t_module)) = (assembly(a), assembly(t_module)) else { continue };
        let (c, n) = m.rsplit_once('.').unwrap();
        let d = module.types().iter().find(|t| t.full() == c).unwrap_or_else(|| panic!("{a} has no {c}"));
        let d = d.methods.iter().find(|x| x.name == n && x.sig().generic == 1).unwrap_or_else(|| panic!("{c} has no generic {n}"));
        let Some(t) = written(t_module, t) else { continue };
        v.push(Meth::new(d, d.owner().own(), &[t]));
    }
    v
}
/// Types whose members the program calls while it runs: see `reflect.rs`.
static REFLECTED: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
pub fn reflected() -> Vec<Ty> {
    let l = REFLECTED.lock().unwrap().clone();
    l.iter().filter_map(|(a, c)| Some(written(assembly(a)?, c).unwrap_or_else(|| panic!("{a} has no {c}")))).collect()
}
/// Types of which the program looks at each class that fits: the assembly with the classes, that of the type, and the type.
static REFLECTED_ALL: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
pub fn reflected_all() -> Vec<Ty> {
    let l = REFLECTED_ALL.lock().unwrap().clone();
    l.iter()
        .filter_map(|(a, c)| {
            let (b, c) = c.split_once(' ').unwrap();
            let to = written(assembly(b)?, c).unwrap_or_else(|| panic!("{b} has no {c}"));
            Some(assembly(a)?.types().iter().filter(|t| t.params == 0 && !t.interface() && !t.is_abstract() && t.own().fits(to)).map(|t| t.own()).collect::<Vec<_>>())
        })
        .flatten()
        .collect()
}
/// Generic types and methods that the program makes for the arguments of other generic types: for each `IRequestHandler<P, R>` a `RequestHandler<P, R>`.
static REFLECTED_WITH: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
pub enum With {
    Type(Ty),
    Method(&'static MDef, Ty, Vec<Ty>),
}
/// Each one with the definition whose arguments stand for `!0` and `!1` in it. Without any, it gets all of them as they are.
pub fn reflected_with() -> Vec<(With, &'static TDef)> {
    let l = REFLECTED_WITH.lock().unwrap().clone();
    let find = |a: &str, c: &str| Some(*assembly(a)?.types().iter().find(|t| t.full() == *c).unwrap_or_else(|| panic!("{a} has no {c}")));
    l.iter()
        .filter_map(|(what, by)| {
            let ((a, c), (b, d)) = (what.split_once(' ').unwrap(), by.split_once(' ').unwrap());
            let by = find(b, d)?;
            let m = assembly(a)?;
            let same = |n: u32| (0..n).map(Ty::var).collect::<Vec<_>>();
            let of = |c: &str| {
                let t = written(m, c).unwrap();
                match t.0.k {
                    Kind::Def(d, []) if d.params > 0 => Ty::def(d, &same(d.params)),
                    _ => t,
                }
            };
            if c.ends_with(']') || m.types().iter().any(|t| t.full() == c) {
                return Some((With::Type(of(c)), by));
            }
            let (c, args) = c.split_once('<').map_or((c, None), |(c, l)| (c, Some(l.strip_suffix('>').unwrap())));
            let (c, n) = c.rsplit_once('.').unwrap();
            let t = of(c);
            let all = &t.tdef().unwrap().methods;
            let found = if let Some(l) = args {
                let l: Vec<Ty> = pieces(l).into_iter().map(|t| written(m, t).unwrap()).collect();
                all.iter().find(|m| m.name == n && m.sig().generic as usize == l.len()).map(|m| (*m, l))
            } else {
                all.iter().find(|m| m.name == n && (m.sig().generic == by.params || m.sig().generic == 0)).map(|m| (*m, same(m.sig().generic)))
            };
            let (m, l) = found.unwrap_or_else(|| panic!("{c} has no {n} for {d}"));
            Some((With::Method(m, t, l), by))
        })
        .collect()
}
/// Methods that the program calls while it runs: the assembly, the class, the method, and its arguments with commas between them.
static REFLECTED_METHODS: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
pub fn reflected_methods() -> Vec<Meth> {
    let l = REFLECTED_METHODS.lock().unwrap().clone();
    let mut v = vec![];
    for (a, n) in l {
        let Some(m) = assembly(&a) else { continue };
        let (n, args) = n.split_once('<').map_or((n.as_str(), None), |(n, l)| (n, Some(l.strip_suffix('>').unwrap())));
        // A constructor has two dots in front of its name.
        let (c, n) = n.strip_suffix("..ctor").map(|c| (c, ".ctor")).unwrap_or_else(|| n.rsplit_once('.').unwrap());
        let t = written(m, c).unwrap_or_else(|| panic!("{a} has no {c}"));
        let args: Vec<Ty> = args.map_or(vec![], |l| pieces(l).into_iter().map(|x| type_named(m, x).unwrap_or_else(|| panic!("no type {x}"))).collect());
        let before = v.len();
        v.extend(t.tdef().unwrap().methods.iter().filter(|x| x.name == n && x.sig().generic as usize == args.len()).map(|x| Meth::new(x, t, &args)));
        assert!(v.len() > before, "{c} has no {n} with {} arguments", args.len());
    }
    v
}
/// Assemblies whose tables the program looks into.
static READS: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn reads() -> Vec<&'static str> {
    READS.lock().unwrap().iter().filter_map(|a| Some(assembly(a)?.m.name.as_str())).collect()
}
/// The parts of a list between commas that stand in no bracket.
fn pieces(s: &str) -> Vec<&str> {
    let (mut l, mut depth, mut from) = (vec![], 0, 0);
    for (i, c) in s.char_indices().chain([(s.len(), ',')]) {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            ',' if depth == 0 => {
                l.push(s[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    l
}
/// A type by the name that attributes have for it: behind a comma can stand its assembly. Without one it is in the same assembly or in the core.
pub fn type_named(m: &'static Mod, name: &str) -> Option<Ty> {
    let p = pieces(name);
    let of = p.get(1).and_then(|a| assembly(a)).unwrap_or(m);
    // The arguments have brackets of their own if they name their assemblies.
    let (n, args) = p[0].split_once('[').filter(|x| !x.1.starts_with(']')).map_or((p[0], None), |(n, a)| (n, a.strip_suffix(']')));
    if let Some(e) = n.strip_suffix("[]") {
        return Some(Ty::array(type_named(of, e)?));
    }
    let find = |m: &'static Mod| {
        // A nested type stands behind a plus, and the one around it is found as a reference finds it, wherever it moved to.
        let mut l = n.split('+');
        let (ns, first) = l.next().unwrap().rsplit_once('.').map_or(("", n.split('+').next().unwrap()), |x| x);
        let mut d = m.find(ns, first)?;
        for x in l {
            d = d.nested.lock().unwrap().iter().find(|t| t.name == x).copied()?;
        }
        Some(d)
    };
    let d = find(of).or_else(|| find(core())).or_else(|| loaded().into_iter().find_map(find))?;
    let args: Vec<Ty> = match args {
        Some(l) => pieces(l).into_iter().map(|a| type_named(of, a.strip_prefix('[').and_then(|a| a.strip_suffix(']')).unwrap_or(a))).collect::<Option<_>>()?,
        None => vec![],
    };
    Some(if args.is_empty() && d.params == 0 { d.own() } else { Ty::def(d, &args) })
}
/// Texts that an attribute gives to the values of an enum: the name of the table, the assembly, the enum, and the attribute.
static TEXTS_ON: Mutex<Vec<(String, String, String, String)>> = Mutex::new(vec![]);
/// Each table: for the values in their order the texts that are the arguments of the attribute, which can be null.
pub fn texts_on() -> Vec<(String, Vec<Vec<Option<String>>>)> {
    let l = TEXTS_ON.lock().unwrap().clone();
    l.iter()
        .filter_map(|(n, a, c, by)| {
            let d = written(assembly(a)?, c).unwrap_or_else(|| panic!("{a} has no {c}")).tdef().unwrap();
            let all = d.fields.iter().filter(|f| f.is_static()).map(|f| {
                let v = f.attributes(by).first().copied().unwrap_or_else(|| panic!("{c}.{} has no {by}", f.name));
                let mut r = crate::meta::Reader::new(&v[2..]);
                // As many texts as the constructor has parameters; the names behind them count as none.
                let mut l = vec![];
                while r.left() > 2 {
                    l.push(r.text().map(String::from));
                }
                l
            });
            Some((n.clone(), all.collect()))
        })
        .collect()
}
/// Names that types have in the code written by hand, where several types could have the same one: the name, the assembly, and the class.
static CALLED: Mutex<Vec<(String, String, String)>> = Mutex::new(vec![]);
pub fn called() -> Vec<(String, &'static TDef)> {
    let l = CALLED.lock().unwrap().clone();
    l.iter().filter_map(|(n, a, c)| Some((n.clone(), written(assembly(a)?, c).unwrap_or_else(|| panic!("{a} has no {c}")).tdef().unwrap()))).collect()
}
/// The words in the code written by hand that begin with a capital letter, each with a file that has it.
pub fn words() -> HashMap<String, String> {
    let mut v = HashMap::new();
    for (f, text, _) in SOURCES.lock().unwrap().iter() {
        for l in text.lines().map(|l| l.split("//").next().unwrap()) {
            // What stands in a text is no name.
            let l: String = l.split('"').step_by(2).collect::<Vec<_>>().join(" ");
            for w in l.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase())) {
                v.entry(w.to_string()).or_insert_with(|| f.display().to_string());
            }
        }
    }
    v
}
/// Files in assemblies that the program can ask for: the assembly, and a name or the beginning of names in front of `*`.
static RESOURCES: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
/// Each one with its assembly and name.
pub fn resources() -> Vec<(String, &'static str, &'static [u8])> {
    let l = RESOURCES.lock().unwrap();
    let mut v: Vec<(String, &'static str, &'static [u8])> = vec![];
    for (a, n) in l.iter() {
        let Some(m) = assembly(a) else { continue };
        let all = m.m.embedded().into_iter().filter(|(x, _)| n.strip_suffix('*').map_or(*x == *n, |p| x.starts_with(p)));
        v.extend(all.map(|(x, d)| (a.clone(), x, d)));
    }
    // Those of one assembly stay in its own order, in which programs get to see them.
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}
/// Fields that the runtime reads or writes itself: the name of a constant for each one's place in its object, the class, and the field.
static PLACES: Mutex<Vec<(String, String, String)>> = Mutex::new(vec![]);
pub fn places() -> Vec<(String, u32)> {
    let l = PLACES.lock().unwrap();
    l.iter()
        .map(|(n, c, f)| {
            // Behind the class there can be a field that is a struct, and the last one is a field of that.
            let (from, c) = c.split_once(' ').filter(|(a, _)| assembly(a).is_some()).map_or((None, c.as_str()), |(a, c)| (Some(a), c));
            let (c, through) = c.split_once(' ').map_or((c, None), |(c, f)| (c, Some(f)));
            let t = from.map_or_else(|| library_class(c), |a| written(assembly(a).unwrap(), c).unwrap().tdef().unwrap());
            let Some(s) = through else { return (n.clone(), crate::layout::offset(t.own(), t.field(f))) };
            let s = Step(t.own(), t.field(s));
            (n.clone(), crate::layout::offset(s.0, s.1) + crate::layout::offset(s.ty(), s.ty().tdef().unwrap().field(f)))
        })
        .collect()
}
/// References that the runtime keeps in objects of a class, behind the fields that the class itself has: the name of a constant for the place, the assembly, and the class.
static ADDED: Mutex<Vec<(String, String, String)>> = Mutex::new(vec![]);
/// Those for one class.
pub fn added(t: Ty) -> Vec<String> {
    let Some(d) = t.tdef() else { return vec![] };
    ADDED.lock().unwrap().iter().filter(|(_, a, c)| d.name == c.rsplit(['.', '+']).next().unwrap() && d.full() == *c && assembly(a).is_some_and(|m| std::ptr::eq(m, d.module))).map(|x| x.0.clone()).collect()
}
/// All of them with their places.
pub fn added_places() -> Vec<(String, u32)> {
    let l = ADDED.lock().unwrap().clone();
    l.iter().map(|(n, a, c)| (n.clone(), crate::layout::layout(written(assembly(a).unwrap(), c).unwrap()).added.iter().find(|x| x.0 == *n).unwrap().1)).collect()
}
/// References of which each thread has its own, for functions that were written by hand: the names of the constants for their places.
static OWN: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn own() -> Vec<String> {
    OWN.lock().unwrap().clone()
}
/// References that all threads share, for functions that were written by hand: the names of the constants for their places.
static SHARED: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn shared() -> Vec<String> {
    SHARED.lock().unwrap().clone()
}
/// Static fields for functions that were written by hand: the name of the constant for the word where the field lies, the assembly, the class, and the field.
static STATIC_FIELDS: Mutex<Vec<(String, String, String, String)>> = Mutex::new(vec![]);
pub fn static_fields() -> Vec<(String, Ty, String)> {
    STATIC_FIELDS.lock().unwrap().iter().map(|(n, a, c, f)| (n.clone(), written(assembly(a).unwrap(), c).unwrap(), f.clone())).collect()
}
/// Fields of which each thread has its own, for functions that were written by hand: the name of the constant for the place, the assembly, the class, and the field.
static OWN_FIELDS: Mutex<Vec<(String, String, String, String)>> = Mutex::new(vec![]);
pub fn own_fields() -> Vec<(String, Ty, String)> {
    OWN_FIELDS.lock().unwrap().iter().map(|(n, a, c, f)| (n.clone(), written(assembly(a).unwrap(), c).unwrap(), f.clone())).collect()
}
/// Functions of other C sources that belong to the program, as Blood declares them.
static SYSTEM: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn system() -> Vec<String> {
    SYSTEM.lock().unwrap().clone()
}
/// What a thread does that was made for an object of a class: the class, and the function.
static WORK: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
pub fn work() -> Vec<(String, String)> {
    WORK.lock().unwrap().clone()
}
/// Classes whose fields the functions that were written by hand read or write by their names.
static FIELDS: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
pub fn with_fields() -> Vec<Ty> {
    FIELDS.lock().unwrap().iter().filter_map(|(a, c)| written(assembly(a)?, c)).collect()
}
/// Types that the runtime names, those of other libraries with their assembly in front.
static NAMES: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn names() -> Vec<Ty> {
    NAMES
        .lock()
        .unwrap()
        .iter()
        .filter_map(|n| match n.split_once(' ') {
            Some((a, c)) => written(assembly(a)?, c),
            None => Some(library_class(n).own()),
        })
        .collect()
}
/// A class of .NET's library, by its whole name. It lies in the core, or in the library after which the beginning of its name is called.
fn library_class(name: &str) -> &'static TDef {
    let find = |m: &'static Mod| m.types().iter().copied().find(|t| t.full() == name);
    if let Some(t) = find(core()) {
        return t;
    }
    let mut n = name;
    while let Some((a, _)) = n.rsplit_once(['.', '+']) {
        if let Some(t) = assembly(a).and_then(find) {
            return t;
        }
        n = a;
    }
    // Some lie in libraries with longer names.
    let parts = ["System.Diagnostics.FileVersionInfo", "System.ComponentModel.Primitives", "System.IO.Compression", "System.Security.Cryptography"];
    // Those that stand in the arguments of a type can come from any assembly that the program looks through.
    let more = READS.lock().unwrap().clone();
    parts.into_iter().map(String::from).chain(more).filter_map(|a| assembly(&a)).find_map(find).unwrap_or_else(|| panic!("the runtime needs {name}, which does not exist"))
}
/// Parts of the library that are not there yet: whole classes, or methods, by the beginning of their names. Who calls one ends the program with a message.
static GAPS: OnceLock<Vec<String>> = OnceLock::new();
/// What is there although a gap has its name.
static FILLED: OnceLock<Vec<String>> = OnceLock::new();
pub fn gap(m: Meth) -> bool {
    static KNOWN: Mutex<Option<HashMap<&'static MDef, bool>>> = Mutex::new(None);
    let d = m.0.def;
    *KNOWN.lock().unwrap().get_or_insert_default().entry(d).or_insert_with(|| {
        let n = key(d);
        let named = |l: &OnceLock<Vec<String>>| l.get().is_some_and(|g| g.iter().any(|g| n.strip_prefix(g.as_str()).is_some_and(|r| r.is_empty() || g.ends_with(['.', '(', '+']))));
        named(&GAPS) && !named(&FILLED)
    })
}
/// Whether the program can call a function of a library directly. Those of `System.Native` are part of it, see `runtime/native/dotnet`, and on a Mac the library of the system itself has the others. Two of these take a struct, which only works for numbers here.
fn callable(lib: &str, name: &str) -> bool {
    match target() {
        System::Linux => lib == "libSystem.Native",
        System::Mac => lib == "libSystem.Native" || ["libc", "libSystem.dylib", "/usr/lib/libproc.dylib"].contains(&lib) && !["setattrlist", "fsetattrlist"].contains(&name),
        // .NET calls the system itself there. Some functions answer with memory of the system, which the program cannot read.
        System::Windows => lib.to_lowercase().strip_suffix(".dll").is_some_and(|l| DLLS.contains(&l)) && !["LsaLookupNames2", "LsaLookupSids", "LsaGetLogonSessionData"].contains(&name),
    }
}
/// The libraries of Windows that .NET calls.
pub const DLLS: &[&str] = &["kernel32", "advapi32", "ntdll", "user32", "shell32", "sspicli", "crypt32", "bcrypt", "ole32", "normaliz", "ucrtbase"];
/// Functions of Windows that the program calls by the same name with `sd_` in front: see runtime/native/windows/system.c.
const OWN_IN_C: &[&str] = &["LocalAlloc", "LocalFree", "CoTaskMemAlloc", "CoTaskMemFree", "malloc", "free", "GetEnvironmentStringsW", "FreeEnvironmentStringsW", "FormatMessageW", "GetUserPreferredUILanguages"];
impl Extern {
    pub fn symbol(&self) -> String {
        if target() == System::Windows && OWN_IN_C.contains(&self.name) { format!("sd_{}", self.name) } else { self.name.to_string() }
    }
}

/// A function in the system's language that a method stands for.
pub struct Extern {
    pub name: &'static str,
    /// Its name in Blood: with a number if the library has it with other types, too.
    pub call: String,
    pub m: &'static MDef,
    pub native: Native,
}
static EXTERNS: Mutex<BTreeMap<(&'static str, String), &'static Extern>> = Mutex::new(BTreeMap::new());
pub fn externs() -> Vec<&'static Extern> {
    EXTERNS.lock().unwrap().values().copied().collect()
}
/// All methods that the runtime needs, in terms of the library.
pub fn needs() -> Vec<(&'static MDef, bool)> {
    let want = NEEDS.lock().unwrap().clone();
    want.iter()
        .map(|(n, v)| {
            // The class is what stands in front of the last dot of the name, which can be that of `.ctor`.
            // A class of another library has the name of that in front.
            let (from, n) = n.split_once(' ').map_or((None, n.as_str()), |(a, n)| (Some(a), n));
            let c = n.split('(').next().unwrap();
            let c = c.strip_suffix("..ctor").unwrap_or_else(|| c.rsplit_once('.').unwrap().0);
            let d = from.map_or_else(|| library_class(c), |a| written(assembly(a).unwrap(), c).unwrap().tdef().unwrap());
            (*d.methods.iter().find(|m| key(m) == n).unwrap_or_else(|| panic!("the runtime needs {n}, which does not exist")), *v)
        })
        .collect()
}

/// Names of types, constants and functions that the runtime itself has: no class of the program can have one of them.
static TAKEN: Mutex<std::collections::BTreeSet<String>> = Mutex::new(std::collections::BTreeSet::new());
pub fn taken() -> Vec<String> {
    TAKEN.lock().unwrap().iter().cloned().collect()
}
/// Reads the functions of the runtime. More directories can stand behind it, with commas between them, for one program alone.
pub fn read(dirs: &str) {
    let mut all = HashMap::new();
    let mut within = HashMap::new();
    let (mut gaps, mut filled) = (vec![], vec![]);
    for (own, f) in dirs.split(',').enumerate().flat_map(|(i, d)| files(Path::new(d)).into_iter().map(move |f| (i > 0, f))).filter(|p| p.1.extension().is_some_and(|e| e == "blood")) {
        let text = std::fs::read_to_string(&f).unwrap();
        SOURCES.lock().unwrap().push((f.clone(), text.clone(), own));
        let mut names: Vec<String> = vec![];
        let mut boxes = false;
        for l in text.lines() {
            // At the beginning of a line: something for the whole program. A method of a type has a dot in its name.
            let word = ["struct ", "enum ", "const ", "service ", "trait ", "type "].iter().find_map(|w| {
                let at = if l.starts_with(w) { 0 } else { l.find(&format!(" {w}"))? + 1 };
                let first = l.starts_with("pub ") || l.starts_with('@') || at == 0;
                first.then(|| l[at + w.len()..].split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap().to_string())
            });
            TAKEN.lock().unwrap().extend(word.filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase())));
            if l.trim() == "// makes boxes for elements" {
                boxes = true;
            } else if let Some(n) = l.trim().strip_prefix("// makes: ") {
                MAKES.lock().unwrap().push(n.trim().to_string());
            } else if let Some(n) = l.trim().strip_prefix("// place: ") {
                let (n, f) = n.split_once(' ').unwrap();
                let (c, f) = f.rsplit_once('.').unwrap();
                PLACES.lock().unwrap().push((n.into(), c.into(), f.trim().into()));
            } else if let Some(n) = l.trim().strip_prefix("// names: ") {
                NAMES.lock().unwrap().push(n.trim().to_string());
            } else if let Some(n) = l.trim().strip_prefix("// texts on: ") {
                let w: Vec<&str> = n.trim().split(' ').collect();
                TEXTS_ON.lock().unwrap().push((w[0].into(), w[1].into(), w[2].into(), w[3].into()));
            } else if let Some(n) = l.trim().strip_prefix("// called: ") {
                let (n, c) = n.trim().split_once(' ').unwrap();
                let (a, c) = c.split_once(' ').unwrap();
                CALLED.lock().unwrap().push((n.into(), a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// adds: ") {
                let (n, c) = n.trim().split_once(' ').unwrap();
                let (a, c) = c.split_once(' ').unwrap();
                ADDED.lock().unwrap().push((n.into(), a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// own field: ") {
                let (n, c) = n.trim().split_once(' ').unwrap();
                let (a, c) = c.split_once(' ').unwrap();
                let (c, f) = c.rsplit_once('.').unwrap();
                OWN_FIELDS.lock().unwrap().push((n.into(), a.into(), c.into(), f.into()));
            } else if let Some(n) = l.trim().strip_prefix("// static field: ") {
                let (n, c) = n.trim().split_once(' ').unwrap();
                let (a, c) = c.split_once(' ').unwrap();
                let (c, f) = c.rsplit_once('.').unwrap();
                STATIC_FIELDS.lock().unwrap().push((n.into(), a.into(), c.into(), f.into()));
            } else if let Some(n) = l.trim().strip_prefix("// system: ") {
                SYSTEM.lock().unwrap().push(n.trim().into());
            } else if let Some(n) = l.trim().strip_prefix("// work: ") {
                let (c, f) = n.trim().split_once(' ').unwrap();
                WORK.lock().unwrap().push((c.into(), f.into()));
            } else if let Some(n) = l.trim().strip_prefix("// own: ") {
                OWN.lock().unwrap().push(n.trim().into());
            } else if let Some(n) = l.trim().strip_prefix("// shared: ") {
                SHARED.lock().unwrap().push(n.trim().into());
            } else if let Some(n) = l.trim().strip_prefix("// fields: ") {
                let (a, c) = n.trim().split_once(' ').unwrap();
                FIELDS.lock().unwrap().push((a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// by name: ") {
                let (a, c) = n.trim().split_once(' ').unwrap();
                BY_NAME.lock().unwrap().push((a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// generic: ") {
                let (a, n) = n.trim().split_once(' ').unwrap();
                let (m, t) = n.split_once(' ').unwrap();
                GENERIC.lock().unwrap().push((a.into(), m.into(), t.into()));
            } else if let Some(n) = l.trim().strip_prefix("// reflects with: ") {
                let (a, c) = n.trim().split_once(" for ").unwrap();
                REFLECTED_WITH.lock().unwrap().push((a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// reflects all: ") {
                let (a, c) = n.trim().split_once(' ').unwrap();
                REFLECTED_ALL.lock().unwrap().push((a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// reflects method: ") {
                let (a, c) = n.trim().split_once(' ').unwrap();
                REFLECTED_METHODS.lock().unwrap().push((a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// reflects: ") {
                let (a, c) = n.trim().split_once(' ').unwrap();
                REFLECTED.lock().unwrap().push((a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// reads: ") {
                READS.lock().unwrap().push(n.trim().into());
            } else if let Some(n) = l.trim().strip_prefix("// resource: ") {
                let (a, c) = n.trim().split_once(' ').unwrap();
                RESOURCES.lock().unwrap().push((a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// no gap: ") {
                filled.push(n.trim().to_string());
            } else if let Some(n) = l.trim().strip_prefix("// gap: ") {
                // Without one of these it would only match a method without a list of arguments, and there is none.
                assert!(n.contains('(') || n.ends_with(['.', '+']), "{}: `{n}` has to go on to a `(`, `.` or `+`", f.display());
                gaps.push(n.trim().to_string());
            } else if let Some(n) = l.trim().strip_prefix("// uses: ") {
                NEEDS.lock().unwrap().push((n.trim().to_string(), false));
            } else if let Some(n) = l.trim().strip_prefix("// uses virtual: ") {
                NEEDS.lock().unwrap().push((n.trim().to_string(), true));
            } else if let Some(n) = l.trim().strip_prefix("/// .NET: ").or(l.trim().strip_prefix("/// .NET in ")) {
                names.push(n.trim().to_string());
            } else if let Some(i) = l.find("fn ").filter(|_| !names.is_empty() && !l.trim_start().starts_with("//")) {
                for n in names.drain(..) {
                    let f = Native { boxes, ..header(&l[i + 3..]) };
                    let had = match n.split_once(": ") {
                        Some((by, m)) => within.insert((by.to_string(), m.to_string()), f).is_some(),
                        None => all.insert(n.clone(), f).is_some(),
                    };
                    assert!(!had, "{n} is there twice");
                }
                boxes = false;
            }
        }
        assert!(names.is_empty(), "{}: no function behind {names:?}", f.display());
    }
    NATIVES.set(all).ok().unwrap();
    INSIDE.set(within).ok().unwrap();
    GAPS.set(gaps).ok().unwrap();
    FILLED.set(filled).ok().unwrap();
}
/// All files below a directory, in the order of their names.
pub fn files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut l: Vec<_> = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).map(|f| f.unwrap().path()).filter(|f| here(f)).collect();
    l.sort();
    l.into_iter().flat_map(|p| if p.is_dir() { files(&p) } else { vec![p] }).collect()
}
/// Whether a file or directory of the runtime is for the system that the program runs on. Some are only for one: `hashes.linux.blood`, or a directory `macos`, and `numbers.arm64.blood` only for one kind of processor. `unix` is for all but Windows, and so are .NET's C sources in `dotnet`.
fn here(f: &Path) -> bool {
    let n = f.file_name().unwrap().to_str().unwrap();
    let of = if f.is_dir() { n } else { n.split('.').rev().nth(1).unwrap_or("") };
    match of {
        "linux" | "macos" | "windows" => of == system_name(),
        "unix" => target() != System::Windows,
        "arm64" | "x64" => (of == "arm64") == is_arm(),
        "dotnet" => !f.is_dir() || target() != System::Windows,
        _ => true,
    }
}
/// The system that the program runs on. .NET's libraries are others for each one, and this is what the core that the translator reads was made for.
#[derive(Clone, Copy, PartialEq)]
pub enum System {
    Linux,
    Mac,
    Windows,
}
pub fn target() -> System {
    static IS: OnceLock<System> = OnceLock::new();
    *IS.get_or_init(|| {
        let has = |n: &str| core().types().iter().any(|t| t.full() == n);
        // `Interop+Kernel32` is in all of them.
        if has("Interop+User32") {
            System::Windows
        } else if has("Interop+libobjc") {
            System::Mac
        } else {
            System::Linux
        }
    })
}
/// Whether .NET's core is made for processors by ARM.
pub fn is_arm() -> bool {
    core().m.is_arm()
}
pub fn system_name() -> &'static str {
    match target() {
        System::Linux => "linux",
        System::Mac => "macos",
        System::Windows => "windows",
    }
}
fn header(l: &str) -> Native {
    let open = l.find('(').unwrap();
    let mut depth = 0;
    let close = open + l[open..].find(|c| { if "([{".contains(c) { depth += 1 } else if ")]}".contains(c) { depth -= 1 } depth == 0 }).unwrap();
    let rest = &l[close + 1..];
    let mut n = Native { name: l[..open].trim().to_string(), params: vec![], ret: "()".into(), lent: 0, fx: 0, boxes: false };
    if let Some(r) = rest.trim_start().strip_prefix("->") {
        n.ret = r.split(" needs ").next().unwrap().split(" fails ").next().unwrap().split(" {").next().unwrap().trim().to_string();
    }
    for p in l[open + 1..close].split(", ").filter(|p| !p.is_empty()) {
        let (name, ty) = p.split_once(": ").unwrap_or_else(|| panic!("a parameter {p}"));
        match ty {
            "VM" => n.fx |= VM,
            "Th" => n.fx |= TH | GC,
            _ => {
                if name.starts_with("mut ") {
                    n.lent |= 1 << n.params.len();
                }
                n.params.push(ty.to_string());
            }
        }
    }
    if rest.contains(" needs {") {
        n.fx |= OS;
    }
    if rest.contains(" fails {") {
        n.fx |= FAILS;
    }
    n
}
/// The function for a method, if the runtime has one.
pub fn of(m: Meth) -> Option<&'static Native> {
    let d = m.0.def;
    let all = NATIVES.get()?;
    if d.flags & 0x2000 == 0 {
        return all.get(&key(d));
    }
    let (lib, name) = d.import()?;
    // Parts of .NET itself have another name on Windows.
    let lib = match lib {
        "System.Globalization.Native" => "libSystem.Globalization.Native",
        "System.IO.Compression.Native" => "libSystem.IO.Compression.Native",
        _ => lib,
    };
    all.get(&key(d)).or_else(|| all.get(&format!("{lib}!{name}"))).or_else(|| {
        callable(lib, name).then(|| {
            let s = d.sig();
            let ty = |t: &Ty| if matches!(t.0.k, Kind::ByRef(_)) { "Loc" } else { t.number().unwrap_or_else(|| panic!("{} takes {t}", d.full())).blood() }.to_string();
            let (params, ret): (Vec<String>, String) = (s.params.iter().map(ty).collect(), ty(&s.ret));
            let mut all = EXTERNS.lock().unwrap();
            let shape = format!("{} {ret}", params.join(" "));
            // The number has to be the same in each run, whoever asks first.
            &all.entry((name, shape.clone()))
                .or_insert_with(|| {
                    let same = d.owner().methods.iter().filter(|m| m.row < d.row && m.import().is_some_and(|i| i.1 == name)).count();
                    let call = match target() {
                        // There several libraries have a function of the system, and not all with the same types. So its types are a part of the name.
                        System::Windows => {
                            let short = |t: &str| match t {
                                "Loc" => "r".to_string(),
                                "()" => "v".to_string(),
                                _ => t.replace("i32", "i").replace("u32", "u").replace("i64", "l").replace("u64", "p"),
                            };
                            format!("{name}_{}_{}", params.iter().map(|t| short(t)).collect::<Vec<_>>().join(""), short(&ret))
                        }
                        _ if same == 0 => name.to_string(),
                        _ => format!("{name}_{}", same + 1),
                    };
                    Box::leak(Box::new(Extern { name, m: d, native: Native { boxes: false, name: format!("Sys.{}", call.trim_start_matches("SystemNative_")), params, ret, lent: 0, fx: VM | TH | OS | GC }, call }))
                })
                .native
        })
    })
}
pub fn key(d: &MDef) -> String {
    let s = d.sig();
    let mut k = d.full();
    k.push('(');
    for (i, t) in s.params.iter().enumerate() {
        if i > 0 {
            k.push(',');
        }
        k.push_str(&t.to_string());
    }
    k.push(')');
    k
}

/// The function that stands for a field: one of a table at an address, which only .NET's own runtime has.
pub fn field(s: Step) -> Option<&'static Native> {
    let d = s.0.tdef()?;
    if d.name != "MethodTable" {
        return None;
    }
    NATIVES.get()?.get(&format!("{}.{}", d.full(), s.1.name))
}

/// Methods that do nothing.
pub fn nothing(m: Meth) -> bool {
    let n = m.0.def.name;
    match m.0.owner.tdef().map(|d| (d.ns, d.name)) {
        Some(("System", "Object")) => n == ".ctor" || n == "Finalize",
        Some(("System", "ValueType" | "Enum" | "Attribute")) => n == ".ctor",
        Some(("System", "Gen2GcCallback")) => n == "Register",
        _ => false,
    }
}

/// Questions about the machine and the settings whose answer is always the same here.
pub fn constant(m: Meth) -> Option<Opd> {
    let d = m.0.owner.tdef()?;
    let yes = Opd::Num(Prim::Bool, 1);
    let no = Opd::Num(Prim::Bool, 0);
    let int = |n: i32| Opd::Num(Prim::I4, n as i64 as u64);
    Some(match (d.ns, d.name, m.0.def.name) {
        ("System.Diagnostics.Tracing", "EventSource", "IsEnabled" | "get_IsSupported") => no,
        ("System", "Environment", "get_ProcessorCount") => return None,
        ("System.Runtime.InteropServices", "Marshal", "get_SystemDefaultCharSize") => int(1),
        // A setting for programs that call Apple's own libraries.
        ("System.Threading", "AutoreleasePool", "get_EnableAutoreleasePool") => no,
        // Settings on Windows: whether its own pool of threads does the work, and its own library for languages compares texts. Both are off.
        ("System.Threading", "ThreadPool", "get_UseWindowsThreadPool") => no,
        ("System.Globalization", "GlobalizationMode", "get_UseNls") => no,
        ("System.Globalization", "CultureData", "get_ShouldUseUserOverrideNlsData") => no,
        ("System", "OperatingSystem", "IsBrowser" | "IsAndroid" | "IsIOS" | "IsTvOS" | "IsMacCatalyst" | "IsWasi" | "IsFreeBSD" | "IsWatchOS") if m.0.def.sig().params.is_empty() => no,
        ("System", "OperatingSystem", "IsWindows") if target() != System::Windows => no,
        ("System", "OperatingSystem", "IsMacOS") if target() != System::Mac => no,
        ("System", "OperatingSystem", "IsLinux") if target() != System::Linux => no,
        ("System", "OperatingSystem", "IsWindows" | "IsMacOS" | "IsLinux") => yes,
        _ => return None,
    })
}
/// The same for fields.
pub fn constant_field(s: Step) -> Option<Opd> {
    let d = s.0.tdef()?;
    match (d.ns, d.name, s.1.name) {
        ("System", "String", "Empty") => Some(Opd::Text(text(&[]))),
        ("System", "IntPtr", "Zero") => Some(Opd::Num(Prim::I, 0)),
        ("System", "UIntPtr", "Zero") => Some(Opd::Num(Prim::U, 0)),
        ("System", "BitConverter", "IsLittleEndian") => Some(Opd::Num(Prim::Bool, 1)),
        _ => None,
    }
}

/// Bytes of the data that a field has in the file.
pub fn data_size(f: &FDef) -> u32 {
    let t = f.ty();
    match t.number() {
        Some(p) => p.size(),
        None => crate::layout::size(t).0,
    }
}

// ---------------------------------------------------------------- texts

type Texts = (HashMap<&'static [u16], u32>, Vec<&'static [u16]>);
static TEXTS: Mutex<Option<Texts>> = Mutex::new(None);
/// The number of a text of the program.
pub fn text(s: &[u16]) -> u32 {
    let mut t = TEXTS.lock().unwrap();
    let (by, all) = t.get_or_insert_default();
    if let Some(i) = by.get(s) {
        return *i;
    }
    let s: &'static [u16] = Vec::leak(s.to_vec());
    all.push(s);
    by.insert(s, all.len() as u32 - 1);
    all.len() as u32 - 1
}
pub fn text_of(n: u32) -> &'static [u16] {
    TEXTS.lock().unwrap().get_or_insert_default().1[n as usize]
}
/// All of them with their numbers, in an order that is the same in each run. The numbers are not: they depend on which method was looked at first.
pub fn texts() -> Vec<(u32, &'static [u16])> {
    let mut v: Vec<(u32, &'static [u16])> = TEXTS.lock().unwrap().get_or_insert_default().1.iter().enumerate().map(|(i, t)| (i as u32, *t)).collect();
    v.sort_by_key(|x| x.1);
    v
}

static MISSING: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());
/// Something that the program could need and that does not exist here.
pub fn note_missing(s: &str) {
    *MISSING.lock().unwrap().entry(s.to_string()).or_default() += 1;
}
pub fn missing() -> BTreeMap<String, u32> {
    MISSING.lock().unwrap().clone()
}
