//! What the runtime does itself: methods that .NET has no code for, or that it has in the machine's language. The functions in `runtime/` say which
//! method they stand for, in a comment above them:
//!
//!     /// .NET: System.Buffer.Memmove(System.Byte&,System.Byte&,System.UIntPtr)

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

#[derive(Debug)]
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
/// Methods that the runtime needs: each one, and whether the class of the object says which one runs.
static NEEDS: Mutex<Vec<(String, bool)>> = Mutex::new(vec![]);
/// Classes of which the runtime makes objects, or arrays of them.
static MAKES: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn makes() -> Vec<Ty> {
    let one = |n: &str| {
        let (e, array) = n.strip_suffix("[]").map_or((n, false), |e| (e, true));
        let t = library_class(e).own();
        if array { Ty::array(t) } else { t }
    };
    MAKES.lock().unwrap().iter().map(|n| one(n)).collect()
}
/// Classes that the program makes objects of by their names: the assembly, and the class. Nothing in the code says so.
static BY_NAME: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
pub fn by_name() -> Vec<Ty> {
    BY_NAME.lock().unwrap().iter().filter_map(|(a, c)| {
        let m = assembly(a)?;
        Some(m.types().iter().find(|t| t.full() == *c).unwrap_or_else(|| panic!("{a} has no {c}")).own())
    }).collect()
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
    v.sort();
    v
}
/// Fields that the runtime reads or writes itself: the name of a constant for each one's place in its object, the class, and the field.
static PLACES: Mutex<Vec<(String, String, String)>> = Mutex::new(vec![]);
pub fn places() -> Vec<(String, u32)> {
    let l = PLACES.lock().unwrap();
    l.iter().map(|(n, c, f)| {
        let t = library_class(c);
        (n.clone(), crate::layout::offset(t.own(), t.field(f)))
    }).collect()
}
/// Types that the runtime names.
static NAMES: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn names() -> Vec<Ty> {
    NAMES.lock().unwrap().iter().map(|n| library_class(n).own()).collect()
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
    let parts = ["System.Diagnostics.FileVersionInfo", "System.ComponentModel.Primitives"];
    parts.iter().filter_map(|a| assembly(a)).find_map(find).unwrap_or_else(|| panic!("the runtime needs {name}, which does not exist"))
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
/// The libraries of the system whose functions the program can call. Those of `System.Native` are part of it, see `runtime/native/dotnet`.
const LIBRARIES: &[&str] = &["libSystem.Native"];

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
    let all: HashMap<String, &'static MDef> = if want.is_empty() { HashMap::new() } else { core().types().iter().filter(|t| want.iter().any(|w| w.0.starts_with(&t.full()))).flat_map(|t| t.methods.iter()).map(|m| (key(m), *m)).collect() };
    want.iter().map(|(n, v)| (*all.get(n).unwrap_or_else(|| panic!("the runtime needs {n}, which does not exist")), *v)).collect()
}

/// Reads the functions of the runtime. More directories can stand behind it, with commas between them, for one program alone.
pub fn read(dirs: &str) {
    let mut all = HashMap::new();
    let (mut gaps, mut filled) = (vec![], vec![]);
    for f in dirs.split(',').flat_map(|d| files(Path::new(d))).into_iter().filter(|p| p.extension().is_some_and(|e| e == "blood")) {
        let text = std::fs::read_to_string(&f).unwrap();
        let mut names: Vec<String> = vec![];
        let mut boxes = false;
        for l in text.lines() {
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
            } else if let Some(n) = l.trim().strip_prefix("// by name: ") {
                let (a, c) = n.trim().split_once(' ').unwrap();
                BY_NAME.lock().unwrap().push((a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// resource: ") {
                let (a, c) = n.trim().split_once(' ').unwrap();
                RESOURCES.lock().unwrap().push((a.into(), c.into()));
            } else if let Some(n) = l.trim().strip_prefix("// no gap: ") {
                filled.push(n.trim().to_string());
            } else if let Some(n) = l.trim().strip_prefix("// gap: ") {
                gaps.push(n.trim().to_string());
            } else if let Some(n) = l.trim().strip_prefix("// uses: ") {
                NEEDS.lock().unwrap().push((n.trim().to_string(), false));
            } else if let Some(n) = l.trim().strip_prefix("// uses virtual: ") {
                NEEDS.lock().unwrap().push((n.trim().to_string(), true));
            } else if let Some(n) = l.trim().strip_prefix("/// .NET: ") {
                names.push(n.trim().to_string());
            } else if let Some(i) = l.find("fn ").filter(|_| !names.is_empty() && !l.trim_start().starts_with("//")) {
                for n in names.drain(..) {
                    assert!(all.insert(n.clone(), Native { boxes, ..header(&l[i + 3..]) }).is_none(), "{n} is there twice");
                }
                boxes = false;
            }
        }
        assert!(names.is_empty(), "{}: no function behind {names:?}", f.display());
    }
    NATIVES.set(all).ok().unwrap();
    GAPS.set(gaps).ok().unwrap();
    FILLED.set(filled).ok().unwrap();
}
/// All files below a directory, in the order of their names.
pub fn files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut l: Vec<_> = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).map(|f| f.unwrap().path()).collect();
    l.sort();
    l.into_iter().flat_map(|p| if p.is_dir() { files(&p) } else { vec![p] }).collect()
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
    all.get(&key(d)).or_else(|| all.get(&format!("{lib}!{name}"))).or_else(|| {
        LIBRARIES.contains(&lib).then(|| {
            let s = d.sig();
            let ty = |t: &Ty| if matches!(t.0.k, Kind::ByRef(_)) { "Loc" } else { t.number().unwrap_or_else(|| panic!("{} takes {t}", d.full())).blood() }.to_string();
            let (params, ret): (Vec<String>, String) = (s.params.iter().map(ty).collect(), ty(&s.ret));
            let mut all = EXTERNS.lock().unwrap();
            let shape = format!("{} {ret}", params.join(" "));
            // The number has to be the same in each run, whoever asks first.
            &all.entry((name, shape.clone()))
                .or_insert_with(|| {
                    let same = d.owner().methods.iter().filter(|m| m.row < d.row && m.import().is_some_and(|i| i.1 == name)).count();
                    let call = if same == 0 { name.to_string() } else { format!("{name}_{}", same + 1) };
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
        Some(("System", "GC")) => n == "SuppressFinalize" || n == "ReRegisterForFinalize",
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
        ("System", "OperatingSystem", "IsWindows" | "IsMacOS" | "IsBrowser" | "IsAndroid" | "IsIOS" | "IsTvOS" | "IsMacCatalyst" | "IsWasi" | "IsFreeBSD" | "IsWatchOS") if m.0.def.sig().params.is_empty() => no,
        ("System", "OperatingSystem", "IsLinux") => yes,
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
