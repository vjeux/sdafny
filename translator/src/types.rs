//! Types, methods and fields of the whole program, as the .NET runtime sees them: generic types with their arguments, which method a
//! virtual call reaches, what can be cast to what. `tests/types` compares all of this with what .NET itself says.
//!
//! Everything here lives until the end of the program, so a type is a reference, and two types are the same if the references are.

use crate::meta::*;
use std::collections::HashMap;
use std::fmt::{self, Write};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

// ---------------------------------------------------------------- what the files define

/// An assembly.
pub struct Mod {
    pub m: Module,
    pub types: OnceLock<Vec<&'static TDef>>,
    pub methods: OnceLock<Vec<&'static MDef>>,
    pub fields: OnceLock<Vec<&'static FDef>>,
    by_name: OnceLock<HashMap<(&'static str, &'static str), &'static TDef>>,
    /// Types that moved to other assemblies.
    forwards: HashMap<(&'static str, &'static str), u32>,
    refs: Vec<OnceLock<Ty>>,
}

pub struct TDef {
    pub module: &'static Mod,
    pub row: u32,
    pub name: &'static str,
    pub ns: &'static str,
    pub flags: u32,
    pub outer: Option<&'static TDef>,
    pub nested: Mutex<Vec<&'static TDef>>,
    /// Parameters of a generic type, with those of the types around it.
    pub params: u32,
    /// Bits for each: 1 covariant, 2 contravariant.
    pub variance: Vec<u32>,
    pub fields: Vec<&'static FDef>,
    pub methods: Vec<&'static MDef>,
    pub prim: Option<Prim>,
    value: OnceLock<bool>,
    number: OnceLock<Option<Prim>>,
    nullable: OnceLock<bool>,
    parent: OnceLock<Option<Ty>>,
    interfaces: OnceLock<Vec<Ty>>,
    impls: OnceLock<Vec<(Meth, Meth)>>,
    /// Size in bytes that the program asks for, or 0, and the largest number that fields have to lie at multiples of, or 0.
    pub size: u32,
    pub pack: u32,
    blurs: OnceLock<u32>,
}

pub struct MDef {
    pub module: &'static Mod,
    pub row: u32,
    pub owner: OnceLock<&'static TDef>,
    pub name: &'static str,
    pub flags: u32,
    pub how: u32,
    pub rva: u32,
    sig: OnceLock<Sig>,
    blurs: OnceLock<u32>,
}

pub struct FDef {
    pub module: &'static Mod,
    pub row: u32,
    pub owner: OnceLock<&'static TDef>,
    pub name: &'static str,
    pub flags: u32,
    ty: OnceLock<Ty>,
    /// Its place in bytes, where the program says it.
    pub at: Option<u32>,
    pub rva: Option<u32>,
}

/// The types that the processor knows. In .NET they are also structs with methods.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Prim {
    Void,
    Bool,
    Char,
    I1,
    U1,
    I2,
    U2,
    I4,
    U4,
    I8,
    U8,
    R4,
    R8,
    I,
    U,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Sig {
    pub this: bool,
    pub generic: u32,
    pub params: Vec<Ty>,
    pub ret: Ty,
}

macro_rules! by_address {
    ($t:ty) => {
        impl PartialEq for $t {
            fn eq(&self, o: &Self) -> bool {
                std::ptr::eq(self, o)
            }
        }
        impl Eq for $t {}
        impl Hash for $t {
            fn hash<H: Hasher>(&self, h: &mut H) {
                (self as *const Self as usize).hash(h)
            }
        }
    };
}
by_address!(TDef);
by_address!(MDef);
by_address!(FDef);

const NEWSLOT: u32 = 0x100;

// ---------------------------------------------------------------- types that do not matter

// LINQ has a class for each pair of a source and a result: `SelectListIterator<Source, Result>`. And when somebody selects from its result again, it makes one for the same source and the new result. So every source meets every result that can come in some number of steps, and a program with a few thousand lambdas gets 200,000 classes. But what the source is only matters where its elements are read, which is the same code for all references. Nobody sees the class. So all references are `object` there.
const BLURRED: &[(&str, u32)] = &[
    ("System.Linq.Enumerable+SelectArrayIterator`2", 1),
    ("System.Linq.Enumerable+SelectEnumerableIterator`2", 1),
    ("System.Linq.Enumerable+SelectIListIterator`2", 1),
    ("System.Linq.Enumerable+SelectIPartitionIterator`2", 1),
    ("System.Linq.Enumerable+SelectListIterator`2", 1),
    ("System.Linq.Enumerable+SelectListPartitionIterator`2", 1),
    ("System.Linq.Enumerable+WhereSelectArrayIterator`2", 1),
    ("System.Linq.Enumerable+WhereSelectEnumerableIterator`2", 1),
    ("System.Linq.Enumerable+WhereSelectListIterator`2", 1),
    // Two functions, one behind the other: the source and what stands between them.
    ("System.Linq.Utilities+<>c__DisplayClass2_0`3", 3),
    ("System.Linq.Utilities.CombineSelectors", 3),
];
/// What stood in the place of an `object`: methods of its interfaces can be called for it.
static SHARP: Mutex<Vec<(&'static TDef, usize, Ty)>> = Mutex::new(vec![]);
static SHARP_SEEN: Mutex<Option<std::collections::HashSet<(&'static TDef, usize, Ty)>>> = Mutex::new(None);
/// Those that came since the last time, in an order that is the same in each run.
pub fn sharp() -> Vec<(&'static TDef, usize, Ty)> {
    let mut v = std::mem::take(&mut *SHARP.lock().unwrap());
    v.sort_by_cached_key(|(d, i, t)| (d.row, *i, t.exact()));
    v
}
fn blur(t: Ty) -> Ty {
    match t.0.k {
        _ if t.is_ref() => Ty::object(),
        Kind::Def(d, a) if !a.is_empty() => Ty::def(d, &a.iter().map(|t| blur(*t)).collect::<Vec<_>>()),
        _ => t,
    }
}
fn blurred(bits: u32, args: &[Ty], note: impl Fn(usize, Ty)) -> Option<Vec<Ty>> {
    if bits == 0 || args.is_empty() {
        return None;
    }
    let mut some = None;
    for (i, t) in args.iter().enumerate().filter(|(i, t)| bits >> i & 1 != 0 && !t.0.any && !t.0.open) {
        let b = blur(*t);
        if b != *t {
            note(i, *t);
            some.get_or_insert_with(|| args.to_vec())[i] = b;
        }
    }
    some
}
impl TDef {
    /// Which of its arguments do not matter.
    pub fn blurs(&'static self) -> u32 {
        *self.blurs.get_or_init(|| if self.params > 0 && self.module.m.name == "System.Linq" { BLURRED.iter().find(|b| b.0 == self.full()).map_or(0, |b| b.1) } else { 0 })
    }
    fn blurred(&'static self, args: &[Ty]) -> Option<Vec<Ty>> {
        blurred(self.blurs(), args, |i, t| {
            if SHARP_SEEN.lock().unwrap().get_or_insert_default().insert((self, i, t)) {
                SHARP.lock().unwrap().push((self, i, t));
            }
        })
    }
}
impl MDef {
    fn blurred(&'static self, args: &[Ty]) -> Option<Vec<Ty>> {
        if args.is_empty() {
            return None;
        }
        let bits = *self.blurs.get_or_init(|| if self.module.m.name == "System.Linq" { BLURRED.iter().find(|b| b.0 == self.full()).map_or(0, |b| b.1) } else { 0 });
        blurred(bits, args, |_, _| {})
    }
}

impl TDef {
    pub fn interface(&self) -> bool {
        self.flags & 0x20 != 0
    }
    pub fn is_abstract(&self) -> bool {
        self.flags & 0x80 != 0
    }
    pub fn sealed(&self) -> bool {
        self.flags & 0x100 != 0
    }
    pub fn explicit(&self) -> bool {
        self.flags & 0x18 == 0x10
    }
    pub fn before_field_init(&self) -> bool {
        self.flags & 0x10_0000 != 0
    }
    /// The type itself, with its own parameters as arguments.
    pub fn own(&'static self) -> Ty {
        Ty::def(self, &(0..self.params).map(Ty::var).collect::<Vec<_>>())
    }
    pub fn is(&self, ns: &str, name: &str) -> bool {
        self.name == name && self.ns == ns && self.outer.is_none()
    }
    /// The whole name, as reflection writes it.
    pub fn full(&self) -> String {
        match self.outer {
            Some(o) => format!("{}+{}", o.full(), self.name),
            None if self.ns.is_empty() => self.name.to_string(),
            None => format!("{}.{}", self.ns, self.name),
        }
    }
    pub fn method(&'static self, name: &str) -> &'static MDef {
        self.methods.iter().find(|m| m.name == name).unwrap_or_else(|| panic!("{} has no method {name}", self.full()))
    }
    /// The constructor without arguments.
    pub fn empty_ctor(&self) -> &'static MDef {
        self.methods.iter().find(|m| m.name == ".ctor" && m.sig().params.is_empty()).unwrap_or_else(|| panic!("{} has no constructor without arguments", self.full()))
    }
    pub fn field(&'static self, name: &str) -> &'static FDef {
        self.fields.iter().find(|m| m.name == name).unwrap_or_else(|| panic!("{} has no field {name}", self.full()))
    }
    pub fn parent(&'static self) -> Option<Ty> {
        *self.parent.get_or_init(|| {
            let v = self.module.m.get(TYPE_DEF, self.row, 3);
            let (t, r) = Kinds::TypeDefOrRef.read(v);
            (r != 0).then(|| self.module.type_token((t as u32) << 24 | r))
        })
    }
    /// The interfaces that the declaration names.
    pub fn interfaces(&'static self) -> &'static [Ty] {
        self.interfaces.get_or_init(|| {
            let m = &self.module.m;
            // The table is sorted by class.
            let n = m.rows(INTERFACE_IMPL);
            let (mut a, mut z) = (1, n + 1);
            while a < z {
                let k = (a + z) / 2;
                if m.get(INTERFACE_IMPL, k, 0) < self.row { a = k + 1 } else { z = k }
            }
            (a..=n).take_while(|&i| m.get(INTERFACE_IMPL, i, 0) == self.row).map(|i| self.module.coded_type(m.get(INTERFACE_IMPL, i, 1))).collect()
        })
    }
    /// Its properties in the order of the program: the name, what reads it, and what writes it.
    pub fn properties(&'static self) -> Vec<(&'static str, &'static MDef, Option<&'static MDef>)> {
        let m = &self.module.m;
        let Some(map) = (1..=m.rows(PROPERTY_MAP)).find(|r| m.get(PROPERTY_MAP, *r, 0) == self.row) else { return vec![] };
        m.list(PROPERTY_MAP, map, 1, PROPERTY)
            .filter_map(|p| {
                let of = |kind: u32| {
                    (1..=m.rows(METHOD_SEMANTICS)).find(|r| m.get(METHOD_SEMANTICS, *r, 0) & kind != 0 && Kinds::HasSemantics.read(m.get(METHOD_SEMANTICS, *r, 2)) == (PROPERTY, p)).map(|r| {
                        let row = m.get(METHOD_SEMANTICS, r, 1);
                        *self.methods.iter().find(|d| d.row == row).unwrap()
                    })
                };
                Some((m.str(PROPERTY, p, 1), of(2)?, of(1)))
            })
            .collect()
    }
    /// The same for all of them: the row, and what reads and writes it, if there is something.
    pub fn all_properties(&'static self) -> Vec<(u32, Option<&'static MDef>, Option<&'static MDef>)> {
        let m = &self.module.m;
        let Some(map) = (1..=m.rows(PROPERTY_MAP)).find(|r| m.get(PROPERTY_MAP, *r, 0) == self.row) else { return vec![] };
        m.list(PROPERTY_MAP, map, 1, PROPERTY)
            .map(|p| {
                // Sorted by what they belong to.
                let key = |r: u32| m.get(METHOD_SEMANTICS, r, 2);
                let (mut a, mut z) = (1, m.rows(METHOD_SEMANTICS) + 1);
                while a < z {
                    let k = (a + z) / 2;
                    if key(k) < (p << 1 | 1) { a = k + 1 } else { z = k }
                }
                let mut found = [None, None];
                for r in (a..=m.rows(METHOD_SEMANTICS)).take_while(|r| key(*r) == p << 1 | 1) {
                    let row = m.get(METHOD_SEMANTICS, r, 1);
                    let d = self.methods.iter().find(|d| d.row == row).copied();
                    match m.get(METHOD_SEMANTICS, r, 0) {
                        2 => found[0] = d,
                        1 => found[1] = d,
                        _ => {}
                    }
                }
                (p, found[0], found[1])
            })
            .collect()
    }
    /// Methods that the class names for others: what runs, and what it stands for.
    pub fn impls(&'static self) -> &'static [(Meth, Meth)] {
        self.impls.get_or_init(|| {
            let m = &self.module.m;
            let n = m.rows(METHOD_IMPL);
            let (mut a, mut z) = (1, n + 1);
            while a < z {
                let k = (a + z) / 2;
                if m.get(METHOD_IMPL, k, 0) < self.row { a = k + 1 } else { z = k }
            }
            let method = |v: u32| {
                let (t, r) = Kinds::MethodDefOrRef.read(v);
                match self.module.method_token((t as u32) << 24 | r) {
                    Called::Method(m) => m,
                    Called::Array(..) => panic!("an override of an array's method"),
                }
            };
            (a..=n).take_while(|&i| m.get(METHOD_IMPL, i, 0) == self.row).map(|i| (method(m.get(METHOD_IMPL, i, 1)), method(m.get(METHOD_IMPL, i, 2)))).collect()
        })
    }
    /// Values of the attributes of this type with that name.
    pub fn attributes(&self, name: &str) -> Vec<&'static [u8]> {
        self.module.attributes((TYPE_DEF as u32) << 24 | self.row, name)
    }
    /// The classes of its attributes.
    pub fn attribute_types(&self) -> Vec<Ty> {
        self.module.attribute_types((TYPE_DEF as u32) << 24 | self.row)
    }
    /// Whether a class that extends one with this attribute has it, too: nothing or `true` for the setting `Inherited` of its `[AttributeUsage]`. What a class above it says does not count.
    pub fn inherited(&'static self) -> bool {
        self.attributes("AttributeUsageAttribute").first().is_none_or(|v| !v.windows(10).any(|w| &w[..9] == b"Inherited" && w[9] == 0))
    }
}

impl MDef {
    pub fn is_static(&self) -> bool {
        self.flags & 0x10 != 0
    }
    pub fn is_final(&self) -> bool {
        self.flags & 0x20 != 0
    }
    pub fn is_virtual(&self) -> bool {
        self.flags & 0x40 != 0
    }
    pub fn is_abstract(&self) -> bool {
        self.flags & 0x400 != 0
    }
    pub fn public(&self) -> bool {
        self.flags & 7 == 6
    }
    pub fn private(&self) -> bool {
        self.flags & 7 == 1
    }
    pub fn pinvoke(&self) -> bool {
        self.flags & 0x2000 != 0
    }
    /// The runtime itself has the code: an internal call, or a method of a delegate.
    pub fn internal(&self) -> bool {
        self.how & 0x1000 != 0
    }
    pub fn runtime(&self) -> bool {
        self.how & 3 == 3
    }
    pub fn synchronized(&self) -> bool {
        self.how & 0x20 != 0
    }
    pub fn owner(&self) -> &'static TDef {
        self.owner.get().unwrap()
    }
    pub fn sig(&self) -> &Sig {
        self.sig.get_or_init(|| self.module.sig(&mut Reader::new(self.module.m.blob(METHOD_DEF, self.row, 4))))
    }
    pub fn full(&self) -> String {
        format!("{}.{}", self.owner().full(), self.name)
    }
    pub fn param_names(&self) -> Vec<&'static str> {
        let m = &self.module.m;
        let mut v = vec![""; self.sig().params.len()];
        for r in m.list(METHOD_DEF, self.row, 5, PARAM) {
            let n = m.get(PARAM, r, 1) as usize;
            if n > 0 && n <= v.len() {
                v[n - 1] = m.str(PARAM, r, 2);
            }
        }
        v
    }
    pub fn attributes(&self, name: &str) -> Vec<&'static [u8]> {
        self.module.attributes((METHOD_DEF as u32) << 24 | self.row, name)
    }
    /// The function of a native library that stands behind the method.
    pub fn import(&self) -> Option<(&'static str, &'static str)> {
        let m = &self.module.m;
        (1..=m.rows(IMPL_MAP))
            .find(|&r| Kinds::MemberForwarded.read(m.get(IMPL_MAP, r, 1)) == (METHOD_DEF, self.row))
            .map(|r| (m.str(MODULE_REF, m.get(IMPL_MAP, r, 3), 0), m.str(IMPL_MAP, r, 2)))
    }
}

impl FDef {
    pub fn is_static(&self) -> bool {
        self.flags & 0x10 != 0
    }
    pub fn literal(&self) -> bool {
        self.flags & 0x40 != 0
    }
    pub fn init_only(&self) -> bool {
        self.flags & 0x20 != 0
    }
    pub fn owner(&self) -> &'static TDef {
        self.owner.get().unwrap()
    }
    pub fn ty(&self) -> Ty {
        *self.ty.get_or_init(|| {
            let mut r = Reader::new(self.module.m.blob(FIELD, self.row, 2));
            assert_eq!(r.u8(), 6);
            self.module.ty(&mut r)
        })
    }
    /// The value of a constant, as the bytes of the file, and its type.
    pub fn constant(&self) -> Option<(u32, &'static [u8])> {
        let m = &self.module.m;
        (1..=m.rows(CONSTANT)).find(|&r| Kinds::HasConstant.read(m.get(CONSTANT, r, 2)) == (FIELD, self.row)).map(|r| (m.get(CONSTANT, r, 0), m.blob(CONSTANT, r, 3)))
    }
    pub fn attributes(&self, name: &str) -> Vec<&'static [u8]> {
        self.module.attributes((FIELD as u32) << 24 | self.row, name)
    }
}

// ---------------------------------------------------------------- the program

/// Where the assemblies lie. The first directory that has one counts.
static DIRS: OnceLock<Vec<PathBuf>> = OnceLock::new();
static MODS: Mutex<Option<HashMap<String, Option<&'static Mod>>>> = Mutex::new(None);

pub fn look_in(dirs: Vec<PathBuf>) {
    DIRS.set(dirs).ok().unwrap();
}

/// All assemblies that were needed so far.
pub fn loaded() -> Vec<&'static Mod> {
    MODS.lock().unwrap().iter().flat_map(|m| m.values()).flatten().copied().collect()
}
/// The assembly with that name, if there is one.
pub fn assembly(name: &str) -> Option<&'static Mod> {
    if let Some(m) = MODS.lock().unwrap().get_or_insert_default().get(name) {
        return *m;
    }
    let found = DIRS.get().unwrap().iter().map(|d| d.join(format!("{name}.dll"))).find(|p| p.exists()).and_then(|p| Module::assembly(&p));
    let loaded = found.map(Mod::load);
    // Another thread may have been faster.
    *MODS.lock().unwrap().get_or_insert_default().entry(name.to_string()).or_insert(loaded)
}
pub fn core() -> &'static Mod {
    static CORE: OnceLock<&'static Mod> = OnceLock::new();
    CORE.get_or_init(|| assembly("System.Private.CoreLib").expect("System.Private.CoreLib.dll"))
}

impl Mod {
    fn load(m: Module) -> &'static Mod {
        let mut forwards = HashMap::new();
        for r in 1..=m.rows(EXPORTED_TYPE) {
            let (t, a) = Kinds::Implementation.read(m.get(EXPORTED_TYPE, r, 4));
            if t == ASSEMBLY_REF {
                forwards.insert((m.str(EXPORTED_TYPE, r, 3), m.str(EXPORTED_TYPE, r, 2)), a);
            }
        }
        let refs = (0..m.rows(TYPE_REF)).map(|_| OnceLock::new()).collect();
        let me: &'static Mod = Box::leak(Box::new(Mod { m, types: OnceLock::new(), methods: OnceLock::new(), fields: OnceLock::new(), by_name: OnceLock::new(), forwards, refs }));
        let m = &me.m;
        let mut places = HashMap::new();
        for r in 1..=m.rows(FIELD_LAYOUT) {
            places.insert(m.get(FIELD_LAYOUT, r, 1), m.get(FIELD_LAYOUT, r, 0));
        }
        let mut data = HashMap::new();
        for r in 1..=m.rows(FIELD_RVA) {
            data.insert(m.get(FIELD_RVA, r, 1), m.get(FIELD_RVA, r, 0));
        }
        let fields: Vec<&'static FDef> = (1..=m.rows(FIELD))
            .map(|r| &*Box::leak(Box::new(FDef { module: me, row: r, owner: OnceLock::new(), name: m.str(FIELD, r, 1), flags: m.get(FIELD, r, 0), ty: OnceLock::new(), at: places.get(&r).copied(), rva: data.get(&r).copied() })))
            .collect();
        let methods: Vec<&'static MDef> = (1..=m.rows(METHOD_DEF))
            .map(|r| {
                &*Box::leak(Box::new(MDef {
                    module: me,
                    row: r,
                    owner: OnceLock::new(),
                    name: m.str(METHOD_DEF, r, 3),
                    flags: m.get(METHOD_DEF, r, 2),
                    how: m.get(METHOD_DEF, r, 1),
                    rva: m.get(METHOD_DEF, r, 0),
                    blurs: OnceLock::new(), sig: OnceLock::new(),
                }))
            })
            .collect();
        let mut generic: HashMap<u32, Vec<u32>> = HashMap::new();
        for r in 1..=m.rows(GENERIC_PARAM) {
            let (t, o) = Kinds::TypeOrMethodDef.read(m.get(GENERIC_PARAM, r, 2));
            if t == TYPE_DEF {
                generic.entry(o).or_default().push(m.get(GENERIC_PARAM, r, 1) & 3);
            }
        }
        let outer: HashMap<u32, u32> = (1..=m.rows(NESTED_CLASS)).map(|r| (m.get(NESTED_CLASS, r, 0), m.get(NESTED_CLASS, r, 1))).collect();
        let sizes: HashMap<u32, u32> = (1..=m.rows(CLASS_LAYOUT)).map(|r| (m.get(CLASS_LAYOUT, r, 2), m.get(CLASS_LAYOUT, r, 1))).collect();
        let packs: HashMap<u32, u32> = (1..=m.rows(CLASS_LAYOUT)).map(|r| (m.get(CLASS_LAYOUT, r, 2), m.get(CLASS_LAYOUT, r, 0))).collect();
        let mut types: Vec<&'static TDef> = vec![];
        let mut by_name = HashMap::new();
        for r in 1..=m.rows(TYPE_DEF) {
            let (name, ns) = (m.str(TYPE_DEF, r, 1), m.str(TYPE_DEF, r, 2));
            let variance = generic.remove(&r).unwrap_or_default();
            // A type stands behind the one that it is in.
            let around = outer.get(&r).map(|&o| types[o as usize - 1]);
            let t: &'static TDef = Box::leak(Box::new(TDef {
                module: me,
                row: r,
                name,
                ns,
                flags: m.get(TYPE_DEF, r, 0),
                outer: around,
                nested: Mutex::new(vec![]),
                params: variance.len() as u32,
                variance,
                fields: m.list(TYPE_DEF, r, 4, FIELD).map(|i| fields[i as usize - 1]).collect(),
                methods: m.list(TYPE_DEF, r, 5, METHOD_DEF).map(|i| methods[i as usize - 1]).collect(),
                prim: if ns == "System" && around.is_none() && m.name == "System.Private.CoreLib" { Prim::named(name) } else { None },
                value: OnceLock::new(),
                number: OnceLock::new(),
                nullable: OnceLock::new(),
                parent: OnceLock::new(),
                interfaces: OnceLock::new(),
                blurs: OnceLock::new(), impls: OnceLock::new(),
                size: sizes.get(&r).copied().unwrap_or(0),
                pack: packs.get(&r).copied().unwrap_or(0),
            }));
            t.fields.iter().for_each(|f| f.owner.set(t).ok().unwrap());
            t.methods.iter().for_each(|f| f.owner.set(t).ok().unwrap());
            match around {
                Some(o) => o.nested.lock().unwrap().push(t),
                None => {
                    by_name.insert((ns, name), t);
                }
            }
            types.push(t);
        }
        me.types.set(types).ok().unwrap();
        me.methods.set(methods).ok().unwrap();
        me.fields.set(fields).ok().unwrap();
        me.by_name.set(by_name).ok().unwrap();
        me
    }

    /// The method that a program begins with.
    pub fn entry(&'static self) -> Option<&'static MDef> {
        let t = self.m.entry;
        if t >> 24 != METHOD_DEF as u32 {
            return None;
        }
        self.types().iter().flat_map(|t| t.methods.iter()).find(|d| d.row == t & 0xffffff).copied()
    }
    pub fn types(&self) -> &'static [&'static TDef] {
        unsafe { &*(self.types.get().unwrap().as_slice() as *const _) }
    }

    /// A type of this assembly, or one that has moved from here to another.
    pub fn find(&'static self, ns: &str, name: &str) -> Option<&'static TDef> {
        if let Some(t) = self.by_name.get().unwrap().get(&(ns, name)) {
            return Some(t);
        }
        let a = self.forwards.get(&(ns, name))?;
        assembly(self.m.str(ASSEMBLY_REF, *a, 6))?.find(ns, name)
    }

    pub fn coded_type(&'static self, v: u32) -> Ty {
        let (t, r) = Kinds::TypeDefOrRef.read(v);
        self.type_token((t as u32) << 24 | r)
    }

    /// The type that a token means. That of a generic type alone means its definition, without arguments.
    pub fn type_token(&'static self, token: u32) -> Ty {
        let (table, row) = ((token >> 24) as u8, token & 0xff_ffff);
        match table {
            TYPE_DEF => Ty::def(self.types()[row as usize - 1], &[]),
            TYPE_REF => *self.refs[row as usize - 1].get_or_init(|| {
                let (name, ns) = (self.m.str(TYPE_REF, row, 1), self.m.str(TYPE_REF, row, 2));
                let (t, r) = Kinds::ResolutionScope.read(self.m.get(TYPE_REF, row, 0));
                let found = match t {
                    TYPE_REF => match self.type_token((TYPE_REF as u32) << 24 | r).0.k {
                        Kind::Def(o, _) => o.nested.lock().unwrap().iter().find(|t| t.name == name).copied(),
                        _ => None,
                    },
                    ASSEMBLY_REF => assembly(self.m.str(ASSEMBLY_REF, r, 6)).and_then(|a| a.find(ns, name)),
                    _ => self.find(ns, name),
                };
                match found {
                    Some(t) => Ty::def(t, &[]),
                    None => Ty::missing(&format!("{ns}.{name}")),
                }
            }),
            TYPE_SPEC => self.ty(&mut Reader::new(self.m.blob(TYPE_SPEC, row, 0))),
            _ => panic!("{}: {token:#x} is no type", self.m.name),
        }
    }

    /// Reads a type from a signature.
    pub fn ty(&'static self, r: &mut Reader) -> Ty {
        let token = |r: &mut Reader| {
            let v = r.compressed();
            self.coded_type(v)
        };
        match r.u8() {
            1 => Ty::prim(Prim::Void),
            2 => Ty::prim(Prim::Bool),
            3 => Ty::prim(Prim::Char),
            4 => Ty::prim(Prim::I1),
            5 => Ty::prim(Prim::U1),
            6 => Ty::prim(Prim::I2),
            7 => Ty::prim(Prim::U2),
            8 => Ty::prim(Prim::I4),
            9 => Ty::prim(Prim::U4),
            0xa => Ty::prim(Prim::I8),
            0xb => Ty::prim(Prim::U8),
            0xc => Ty::prim(Prim::R4),
            0xd => Ty::prim(Prim::R8),
            0xe => Ty::string(),
            0xf => Ty::ptr(self.ty(r)),
            0x10 => Ty::byref(self.ty(r)),
            0x11 | 0x12 => token(r),
            0x13 => Ty::var(r.compressed()),
            0x14 => {
                let t = self.ty(r);
                let rank = r.compressed();
                for _ in 0..r.compressed() {
                    r.compressed();
                }
                for _ in 0..r.compressed() {
                    r.signed();
                }
                Ty::multi(t, rank)
            }
            0x15 => {
                r.u8();
                let t = token(r);
                let n = r.compressed();
                let args: Vec<Ty> = (0..n).map(|_| self.ty(r)).collect();
                match t.0.k {
                    Kind::Def(d, _) => Ty::def(d, &args),
                    _ => t,
                }
            }
            0x16 => Ty::named("System", "TypedReference"),
            0x18 => Ty::prim(Prim::I),
            0x19 => Ty::prim(Prim::U),
            0x1b => Ty::function(self.sig(r)),
            0x1c => Ty::object(),
            0x1d => Ty::array(self.ty(r)),
            0x1e => Ty::mvar(r.compressed()),
            // Marks that only the C# compiler looks at.
            0x1f | 0x20 => {
                r.compressed();
                self.ty(r)
            }
            0x41 | 0x45 => self.ty(r),
            k => panic!("{}: a type of the kind {k:#x}", self.m.name),
        }
    }

    pub fn sig(&'static self, r: &mut Reader) -> Sig {
        let how = r.u8();
        let generic = if how & 0x10 != 0 { r.compressed() } else { 0 };
        let n = r.compressed();
        let ret = self.ty(r);
        Sig { this: how & 0x20 != 0, generic, params: (0..n).map(|_| self.ty(r)).collect(), ret }
    }

    /// The types of a method's locals, and whether they are pinned.
    pub fn locals(&'static self, token: u32) -> Vec<(Ty, bool)> {
        if token == 0 {
            return vec![];
        }
        let mut r = Reader::new(self.m.blob(STAND_ALONE_SIG, token & 0xff_ffff, 0));
        assert_eq!(r.u8(), 7);
        (0..r.compressed())
            .map(|_| {
                let mut pinned = false;
                while matches!(r.peek(), 0x45 | 0x1f | 0x20) {
                    pinned |= r.peek() == 0x45;
                    if r.u8() != 0x45 {
                        r.compressed();
                    }
                }
                (self.ty(&mut r), pinned)
            })
            .collect()
    }

    /// The method that a token means, in terms of the parameters of the method that has it.
    pub fn method_token(&'static self, token: u32) -> Called {
        let (table, row) = ((token >> 24) as u8, token & 0xff_ffff);
        match table {
            METHOD_DEF => {
                let d = self.methods.get().unwrap()[row as usize - 1];
                Called::Method(Meth::new(d, d.owner().own(), &[]))
            }
            METHOD_SPEC => {
                let (t, r) = Kinds::MethodDefOrRef.read(self.m.get(METHOD_SPEC, row, 0));
                let mut b = Reader::new(self.m.blob(METHOD_SPEC, row, 1));
                assert_eq!(b.u8(), 0xa);
                let args: Vec<Ty> = (0..b.compressed()).map(|_| self.ty(&mut b)).collect();
                match self.method_token((t as u32) << 24 | r) {
                    Called::Method(m) => Called::Method(Meth::new(m.0.def, m.0.owner, &args)),
                    a => a,
                }
            }
            MEMBER_REF => {
                let name = self.m.str(MEMBER_REF, row, 1);
                let sig = self.sig(&mut Reader::new(self.m.blob(MEMBER_REF, row, 2)));
                let owner = self.member_parent(row);
                if let Kind::Multi(..) | Kind::Array(..) = owner.0.k {
                    return Called::Array(owner, name, sig);
                }
                let mut t = Some(owner);
                while let Some(k) = t {
                    if let Kind::Def(d, _) = k.0.k {
                        if let Some(m) = d.methods.iter().find(|m| m.name == name && *m.sig() == sig) {
                            return Called::Method(Meth::new(m, k, &[]));
                        }
                    }
                    t = k.parent();
                }
                panic!("{}: {owner} has no method {name}{sig}", self.m.name)
            }
            _ => panic!("{}: {token:#x} is no method", self.m.name),
        }
    }

    /// The type that a reference to a member names.
    fn member_parent(&'static self, row: u32) -> Ty {
        let (t, r) = Kinds::MemberRefParent.read(self.m.get(MEMBER_REF, row, 0));
        self.type_token((t as u32) << 24 | r)
    }

    pub fn field_token(&'static self, token: u32) -> (Ty, &'static FDef) {
        let (table, row) = ((token >> 24) as u8, token & 0xff_ffff);
        if table == FIELD {
            let f = self.fields.get().unwrap()[row as usize - 1];
            return (f.owner().own(), f);
        }
        assert_eq!(table, MEMBER_REF);
        let name = self.m.str(MEMBER_REF, row, 1);
        let owner = self.member_parent(row);
        let mut t = Some(owner);
        while let Some(k) = t {
            if let Kind::Def(d, _) = k.0.k {
                if let Some(f) = d.fields.iter().find(|f| f.name == name) {
                    return (k, f);
                }
            }
            t = k.parent();
        }
        panic!("{}: {owner} has no field {name}", self.m.name)
    }

    /// Whether a token of a member stands for a field.
    pub fn is_field(&self, token: u32) -> bool {
        let (table, row) = ((token >> 24) as u8, token & 0xff_ffff);
        table == FIELD || table == MEMBER_REF && self.m.blob(MEMBER_REF, row, 2)[0] == 6
    }

    /// The values of all attributes with a name that stand at something.
    pub fn attributes(&self, token: u32, name: &str) -> Vec<&'static [u8]> {
        let want = ((token >> 24) as u8, token & 0xff_ffff);
        let mut all = vec![];
        for r in self.attributes_of(want) {
            if self.attribute_name(r) == name {
                all.push(self.m.blob(CUSTOM_ATTRIBUTE, r, 2));
            }
        }
        all
    }
    fn attributes_of(&self, want: (u8, u32)) -> Vec<u32> {
        // Sorted by the number of what they stand at.
        let n = self.m.rows(CUSTOM_ATTRIBUTE);
        let key = |v: u32| (v >> 5, v & 31);
        let mine = |r| Kinds::HasCustomAttribute.read(self.m.get(CUSTOM_ATTRIBUTE, r, 0)) == want;
        let (mut a, mut z) = (1, n + 1);
        while a < z {
            let k = (a + z) / 2;
            if key(self.m.get(CUSTOM_ATTRIBUTE, k, 0)).0 < want.1 { a = k + 1 } else { z = k }
        }
        (a..=n).take_while(|&r| key(self.m.get(CUSTOM_ATTRIBUTE, r, 0)).0 == want.1).filter(|&r| mine(r)).collect()
    }
    /// The classes of all attributes that something has.
    pub fn attribute_types(&'static self, token: u32) -> Vec<Ty> {
        self.attributes_of(((token >> 24) as u8, token & 0xff_ffff))
            .into_iter()
            .map(|r| {
                let (t, c) = Kinds::CustomAttributeType.read(self.m.get(CUSTOM_ATTRIBUTE, r, 1));
                if t == METHOD_DEF { self.methods.get().unwrap()[c as usize - 1].owner().own() } else { self.member_parent(c) }
            })
            .collect()
    }
    /// The constructors of all attributes that something has, with their values. One whose class no file has is left out.
    pub fn attribute_values(&'static self, token: u32) -> Vec<(Meth, &'static [u8])> {
        self.attributes_of(((token >> 24) as u8, token & 0xff_ffff))
            .into_iter()
            .filter_map(|r| {
                let (t, c) = Kinds::CustomAttributeType.read(self.m.get(CUSTOM_ATTRIBUTE, r, 1));
                Some((self.method_known((t as u32) << 24 | c)?, self.m.blob(CUSTOM_ATTRIBUTE, r, 2)))
            })
            .collect()
    }
    /// The same for everything in the assembly that has attributes.
    pub fn all_attribute_values(&'static self) -> Vec<(Meth, &'static [u8])> {
        (1..=self.m.rows(CUSTOM_ATTRIBUTE))
            .filter_map(|r| {
                let (t, c) = Kinds::CustomAttributeType.read(self.m.get(CUSTOM_ATTRIBUTE, r, 1));
                Some((self.method_known((t as u32) << 24 | c)?, self.m.blob(CUSTOM_ATTRIBUTE, r, 2)))
            })
            .collect()
    }
    /// The method that a token means, if the files have it.
    pub fn method_known(&'static self, token: u32) -> Option<Meth> {
        let row = token & 0xff_ffff;
        if (token >> 24) as u8 == MEMBER_REF {
            let owner = self.member_parent(row);
            let name = self.m.str(MEMBER_REF, row, 1);
            let sig = self.sig(&mut Reader::new(self.m.blob(MEMBER_REF, row, 2)));
            owner.tdef()?.methods.iter().find(|m| m.name == name && *m.sig() == sig)?;
        }
        match self.method_token(token) {
            Called::Method(m) => Some(m),
            Called::Array(..) => None,
        }
    }
    fn attribute_name(&self, r: u32) -> &'static str {
        let (t, c) = Kinds::CustomAttributeType.read(self.m.get(CUSTOM_ATTRIBUTE, r, 1));
        if t == METHOD_DEF {
            return self.methods.get().unwrap()[c as usize - 1].owner().name;
        }
        let (t, p) = Kinds::MemberRefParent.read(self.m.get(MEMBER_REF, c, 0));
        match t {
            TYPE_REF => self.m.str(TYPE_REF, p, 1),
            TYPE_DEF => self.m.str(TYPE_DEF, p, 1),
            _ => "",
        }
    }
}

/// What a call names: a method, or one of those that only arrays have.
#[derive(Clone)]
pub enum Called {
    Method(Meth),
    Array(Ty, &'static str, Sig),
}

impl Prim {
    fn named(name: &str) -> Option<Prim> {
        use Prim::*;
        Some(match name {
            "Void" => Void,
            "Boolean" => Bool,
            "Char" => Char,
            "SByte" => I1,
            "Byte" => U1,
            "Int16" => I2,
            "UInt16" => U2,
            "Int32" => I4,
            "UInt32" => U4,
            "Int64" => I8,
            "UInt64" => U8,
            "Single" => R4,
            "Double" => R8,
            "IntPtr" => I,
            "UIntPtr" => U,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        use Prim::*;
        match self {
            Void => "Void",
            Bool => "Boolean",
            Char => "Char",
            I1 => "SByte",
            U1 => "Byte",
            I2 => "Int16",
            U2 => "UInt16",
            I4 => "Int32",
            U4 => "UInt32",
            I8 => "Int64",
            U8 => "UInt64",
            R4 => "Single",
            R8 => "Double",
            I => "IntPtr",
            U => "UIntPtr",
        }
    }
    /// Bytes in an array.
    pub fn size(self) -> u32 {
        use Prim::*;
        match self {
            Void => 0,
            Bool | I1 | U1 => 1,
            Char | I2 | U2 => 2,
            I4 | U4 | R4 => 4,
            I8 | U8 | R8 | I | U => 8,
        }
    }
    /// The type in Blood.
    pub fn blood(self) -> &'static str {
        use Prim::*;
        match self {
            Void => "()",
            Bool => "bool",
            Char | U2 => "u16",
            I1 => "i8",
            U1 => "u8",
            I2 => "i16",
            I4 => "i32",
            U4 => "u32",
            I8 | I => "i64",
            U8 | U => "u64",
            R4 => "f32",
            R8 => "f64",
        }
    }
}

// ---------------------------------------------------------------- types

#[derive(Clone, Copy)]
pub struct Ty(pub &'static TyData);
pub struct TyData {
    pub k: Kind,
    /// It has parameters in it that nobody has filled yet.
    pub open: bool,
    /// It stands for different types, because it is in code that classes share.
    pub any: bool,
    /// How deep types stand in each other in it.
    pub deep: u32,
    parent: OnceLock<Option<Ty>>,
    all: OnceLock<Vec<Ty>>,
    slots: OnceLock<Vec<Slot>>,
    pub layout: OnceLock<crate::layout::Layout>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A class, struct or interface with its arguments. A generic one without any is the definition.
    Def(&'static TDef, &'static [Ty]),
    Array(Ty),
    /// An array with several dimensions.
    Multi(Ty, u32),
    ByRef(Ty),
    Ptr(Ty),
    /// A parameter of the type, or of the method.
    Var(u32),
    MVar(u32),
    Fn(&'static Sig),
    /// Some class, in code that all classes share: which argument of the type (0) or of the method (1) it is, and behind that which argument of that one.
    Any(&'static [u8]),
    /// Named by the program, but no assembly has it.
    Missing(&'static str),
}
impl PartialEq for Ty {
    fn eq(&self, o: &Ty) -> bool {
        std::ptr::eq(self.0, o.0)
    }
}
impl Eq for Ty {}
impl Hash for Ty {
    fn hash<H: Hasher>(&self, h: &mut H) {
        (self.0 as *const TyData as usize).hash(h)
    }
}

/// The arguments for shared code. `at` says where they stand.
fn shapes(a: &[Ty], at: &[u8]) -> Vec<Ty> {
    a.iter()
        .enumerate()
        .map(|(i, t)| {
            let mut p = at.to_vec();
            p.push(i as u8);
            match t.0.k {
                _ if t.is_ref() => Ty::any(&p),
                Kind::Def(_, []) => *t,
                Kind::Def(d, b) => Ty::def(d, &shapes(b, &p)),
                _ => *t,
            }
        })
        .collect()
}

const SHARDS: usize = 64;
static TYPES: [Mutex<Option<HashMap<Kind, Ty>>>; SHARDS] = [const { Mutex::new(None) }; SHARDS];
static METHS: [Mutex<Option<HashMap<(&'static MDef, Ty, &'static [Ty]), Meth>>>; SHARDS] = [const { Mutex::new(None) }; SHARDS];
fn shard<T: Hash>(t: &T) -> usize {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    t.hash(&mut h);
    h.finish() as usize % SHARDS
}
fn leak(v: &[Ty]) -> &'static [Ty] {
    if v.is_empty() { &[] } else { Box::leak(v.to_vec().into_boxed_slice()) }
}

macro_rules! well_known {
    ($f:ident, $ns:expr, $name:expr) => {
        pub fn $f() -> Ty {
            static T: OnceLock<Ty> = OnceLock::new();
            *T.get_or_init(|| Ty::named($ns, $name))
        }
    };
}

impl Ty {
    fn intern(k: Kind) -> Ty {
        let mut s = TYPES[shard(&k)].lock().unwrap();
        let s = s.get_or_insert_default();
        if let Some(t) = s.get(&k) {
            return *t;
        }
        let k = if let Kind::Def(d, a) = k { Kind::Def(d, leak(a)) } else { k };
        let open = match k {
            Kind::Def(_, a) => a.iter().any(|t| t.0.open),
            Kind::Array(t) | Kind::Multi(t, _) | Kind::ByRef(t) | Kind::Ptr(t) => t.0.open,
            Kind::Var(_) | Kind::MVar(_) => true,
            Kind::Fn(s) => s.ret.0.open || s.params.iter().any(|t| t.0.open),
            Kind::Missing(_) | Kind::Any(_) => false,
        };
        let any = match k {
            Kind::Def(_, a) => a.iter().any(|t| t.0.any),
            Kind::Array(t) | Kind::Multi(t, _) | Kind::ByRef(t) | Kind::Ptr(t) => t.0.any,
            Kind::Any(_) => true,
            _ => false,
        };
        let deep = match k {
            Kind::Def(_, a) => a.iter().map(|t| t.0.deep + 1).max().unwrap_or(0),
            Kind::Array(t) | Kind::Multi(t, _) | Kind::ByRef(t) | Kind::Ptr(t) => t.0.deep + 1,
            _ => 0,
        };
        let t = Ty(Box::leak(Box::new(TyData { k, open, any, deep, parent: OnceLock::new(), all: OnceLock::new(), slots: OnceLock::new(), layout: OnceLock::new() })));
        s.insert(k, t);
        t
    }
    pub fn def(d: &'static TDef, args: &[Ty]) -> Ty {
        let blurred = d.blurred(args);
        let args = blurred.as_deref().unwrap_or(args);
        // The slice only has to live until it has been looked up: `intern` copies it.
        Ty::intern(Kind::Def(d, unsafe { std::mem::transmute::<&[Ty], &'static [Ty]>(args) }))
    }
    pub fn array(t: Ty) -> Ty {
        Ty::intern(Kind::Array(t))
    }
    pub fn multi(t: Ty, rank: u32) -> Ty {
        Ty::intern(Kind::Multi(t, rank))
    }
    pub fn byref(t: Ty) -> Ty {
        Ty::intern(Kind::ByRef(t))
    }
    pub fn ptr(t: Ty) -> Ty {
        Ty::intern(Kind::Ptr(t))
    }
    pub fn var(n: u32) -> Ty {
        Ty::intern(Kind::Var(n))
    }
    pub fn mvar(n: u32) -> Ty {
        Ty::intern(Kind::MVar(n))
    }
    fn function(s: Sig) -> Ty {
        static SIGS: Mutex<Option<HashMap<Sig, &'static Sig>>> = Mutex::new(None);
        let s = *SIGS.lock().unwrap().get_or_insert_default().entry(s.clone()).or_insert_with(|| Box::leak(Box::new(s)));
        Ty::intern(Kind::Fn(s))
    }
    fn any(path: &[u8]) -> Ty {
        static PATHS: Mutex<Option<HashMap<Vec<u8>, &'static [u8]>>> = Mutex::new(None);
        let p = *PATHS.lock().unwrap().get_or_insert_default().entry(path.to_vec()).or_insert_with(|| Box::leak(path.to_vec().into_boxed_slice()));
        Ty::intern(Kind::Any(p))
    }
    fn missing(name: &str) -> Ty {
        static NAMES: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
        let n = *NAMES.lock().unwrap().get_or_insert_default().entry(name.to_string()).or_insert_with(|| Box::leak(name.to_string().into_boxed_str()));
        Ty::intern(Kind::Missing(n))
    }
    pub fn prim(p: Prim) -> Ty {
        static P: OnceLock<HashMap<Prim, Ty>> = OnceLock::new();
        use Prim::*;
        P.get_or_init(|| [Void, Bool, Char, I1, U1, I2, U2, I4, U4, I8, U8, R4, R8, I, U].iter().map(|&p| (p, Ty::named("System", p.name()))).collect())[&p]
    }
    /// A type of .NET's core library that is no generic one, or the definition of one that is.
    pub fn named(ns: &str, name: &str) -> Ty {
        Ty::def(core().find(ns, name).unwrap_or_else(|| panic!("no type {ns}.{name}")), &[])
    }
    well_known!(object, "System", "Object");
    well_known!(string, "System", "String");
    well_known!(array_class, "System", "Array");
    well_known!(value_type, "System", "ValueType");
    well_known!(enum_class, "System", "Enum");
    well_known!(delegate, "System", "MulticastDelegate");
    well_known!(nullable, "System", "Nullable`1");
    well_known!(runtime_type, "System", "RuntimeType");
    well_known!(exception, "System", "Exception");

    pub fn tdef(self) -> Option<&'static TDef> {
        match self.0.k {
            Kind::Def(d, _) => Some(d),
            _ => None,
        }
    }
    pub fn args(self) -> &'static [Ty] {
        match self.0.k {
            Kind::Def(_, a) => a,
            _ => &[],
        }
    }
    pub fn is_def(self, ns: &str, name: &str) -> bool {
        self.tdef().is_some_and(|d| d.is(ns, name))
    }
    pub fn as_prim(self) -> Option<Prim> {
        self.tdef().and_then(|d| d.prim)
    }
    pub fn is_void(self) -> bool {
        self.as_prim() == Some(Prim::Void)
    }
    /// What an enum is stored as.
    pub fn underlying(self) -> Option<Prim> {
        let d = self.tdef()?;
        *d.number.get_or_init(|| {
            if d.parent()? != Ty::enum_class() {
                return None;
            }
            d.fields.iter().find(|f| !f.is_static()).and_then(|f| f.ty().as_prim())
        })
    }
    /// The number that a value of this type is, enums too.
    pub fn number(self) -> Option<Prim> {
        match self.0.k {
            Kind::Def(d, _) if d.prim.is_some() => d.prim,
            Kind::Ptr(_) | Kind::Fn(_) => Some(Prim::U),
            _ => self.underlying(),
        }
    }
    /// Whether values are copied, and not referred to.
    pub fn is_value(self) -> bool {
        match self.0.k {
            Kind::Def(d, _) => {
                d.prim.is_some() || *d.value.get_or_init(|| {
                    let p = d.parent();
                    p == Some(Ty::value_type()) && Ty::def(d, &[]) != Ty::enum_class() || p == Some(Ty::enum_class())
                })
            }
            Kind::Ptr(_) | Kind::Fn(_) => true,
            _ => false,
        }
    }
    pub fn is_ref(self) -> bool {
        match self.0.k {
            Kind::Def(..) => !self.is_value(),
            Kind::Array(_) | Kind::Multi(..) | Kind::Missing(_) | Kind::Any(_) => true,
            _ => false,
        }
    }
    /// A struct that is no number.
    pub fn is_struct(self) -> bool {
        self.is_value() && self.number().is_none()
    }
    pub fn is_interface(self) -> bool {
        self.tdef().is_some_and(|d| d.interface())
    }
    pub fn is_delegate(self) -> bool {
        self.tdef().is_some_and(|d| d.parent() == Some(Ty::delegate()))
    }
    pub fn nullable_of(self) -> Option<Ty> {
        match self.0.k {
            Kind::Def(d, [a]) if *d.nullable.get_or_init(|| Ty::def(d, &[]) == Ty::nullable()) => Some(*a),
            _ => None,
        }
    }

    /// The type as a text that no other type has: names alone can be the same in two assemblies.
    pub fn exact(self) -> String {
        let mut s = self.to_string();
        fn homes(t: Ty, s: &mut String) {
            match t.0.k {
                Kind::Def(d, a) => {
                    write!(s, " {}:{}", d.module.m.name, d.row).unwrap();
                    a.iter().for_each(|t| homes(*t, s));
                }
                Kind::Array(t) | Kind::Multi(t, _) | Kind::ByRef(t) | Kind::Ptr(t) => homes(t, s),
                _ => {}
            }
        }
        homes(self, &mut s);
        s
    }

    /// The type with arguments in the place of parameters.
    pub fn with(self, c: &[Ty], m: &[Ty]) -> Ty {
        if !self.0.open {
            return self;
        }
        match self.0.k {
            Kind::Def(d, a) => Ty::def(d, &a.iter().map(|t| t.with(c, m)).collect::<Vec<_>>()),
            Kind::Array(t) => Ty::array(t.with(c, m)),
            Kind::Multi(t, r) => Ty::multi(t.with(c, m), r),
            Kind::ByRef(t) => Ty::byref(t.with(c, m)),
            Kind::Ptr(t) => Ty::ptr(t.with(c, m)),
            Kind::Var(n) => c.get(n as usize).copied().unwrap_or(self),
            Kind::MVar(n) => m.get(n as usize).copied().unwrap_or(self),
            Kind::Fn(s) => Ty::function(Sig { params: s.params.iter().map(|t| t.with(c, m)).collect(), ret: s.ret.with(c, m), ..*s }),
            Kind::Missing(_) | Kind::Any(_) => self,
        }
    }

    /// The type with `object` for all that stands for any class.
    pub fn any_as_object(self) -> Ty {
        match self.0.k {
            _ if !self.0.any => self,
            Kind::Def(d, a) => Ty::def(d, &a.iter().map(|t| t.any_as_object()).collect::<Vec<_>>()),
            _ => Ty::object(),
        }
    }
    /// Whether an argument of the class (0) or the method (1) is in the type, in code that classes share.
    pub fn stands_for(self, what: u8, i: u8) -> bool {
        match self.0.k {
            Kind::Any(p) => p[0] == what && p[1] == i,
            Kind::Def(_, a) => a.iter().any(|t| t.stands_for(what, i)),
            Kind::Array(t) | Kind::Multi(t, _) | Kind::ByRef(t) | Kind::Ptr(t) => t.stands_for(what, i),
            _ => false,
        }
    }
    /// The type in the code for it: any class in its arguments is the same there.
    pub fn shape(self) -> Ty {
        match self.0.k {
            Kind::Def(_, []) => self,
            Kind::Def(d, a) => Ty::def(d, &shapes(a, &[0])),
            _ => self,
        }
    }
    /// The type that this one stands for in code that classes share, for one of the types or methods with that code.
    pub fn fill(self, c: &[Ty], m: &[Ty]) -> Ty {
        if !self.0.any {
            return self;
        }
        match self.0.k {
            Kind::Def(d, a) => Ty::def(d, &a.iter().map(|t| t.fill(c, m)).collect::<Vec<_>>()),
            Kind::Array(t) => Ty::array(t.fill(c, m)),
            Kind::Multi(t, r) => Ty::multi(t.fill(c, m), r),
            Kind::ByRef(t) => Ty::byref(t.fill(c, m)),
            Kind::Ptr(t) => Ty::ptr(t.fill(c, m)),
            Kind::Any(p) => p[2..].iter().fold(if p[0] == 0 { c[p[1] as usize] } else { m[p[1] as usize] }, |t, i| t.args()[*i as usize]),
            _ => self,
        }
    }
    /// The type without the difference between classes: what values of it are in Blood.
    pub fn plain(self) -> Ty {
        let of = |t: Ty| if t.is_ref() { Ty::object() } else { t.plain() };
        match self.0.k {
            Kind::Def(_, []) => self,
            Kind::Def(d, a) => Ty::def(d, &a.iter().map(|t| of(*t)).collect::<Vec<_>>()),
            Kind::Array(t) => Ty::array(of(t)),
            Kind::Multi(t, r) => Ty::multi(of(t), r),
            Kind::ByRef(t) => Ty::byref(t.plain()),
            Kind::Ptr(t) => Ty::ptr(t.plain()),
            Kind::Any(_) => Ty::object(),
            _ => self,
        }
    }

    pub fn parent(self) -> Option<Ty> {
        *self.0.parent.get_or_init(|| match self.0.k {
            Kind::Def(d, a) => d.parent().map(|p| p.with(a, &[])),
            Kind::Array(_) | Kind::Multi(..) => Some(Ty::array_class()),
            _ => None,
        })
    }
    /// The next type above that has no open parameters: a generic definition extends one that has some.
    pub fn above(self) -> Option<Ty> {
        self.chain().skip(1).find(|t| !t.0.open)
    }
    /// The type and those that it extends.
    pub fn chain(self) -> impl Iterator<Item = Ty> {
        std::iter::successors(Some(self), |t| t.parent())
    }

    /// Whether the runtime calls something when nothing leads to an object any more.
    pub fn has_finalizer(self) -> bool {
        !self.is_value() && !self.is_interface() && self.chain().filter_map(|t| t.tdef()).any(|d| !d.is("System", "Object") && d.methods.iter().any(|m| m.name == "Finalize" && m.is_virtual() && m.sig().params.is_empty()))
    }

    /// The interfaces that the declaration itself names, each with those behind it.
    fn declared(self) -> Vec<Ty> {
        fn add(t: Ty, v: &mut Vec<Ty>) {
            if let Kind::Def(d, a) = t.0.k {
                for i in d.interfaces() {
                    let i = i.with(a, &[]);
                    if !v.contains(&i) {
                        v.push(i);
                        add(i, v);
                    }
                }
            }
        }
        let mut v = vec![];
        add(self, &mut v);
        if let Kind::Array(e) = self.0.k {
            for n in ["IList`1", "ICollection`1", "IEnumerable`1", "IReadOnlyList`1", "IReadOnlyCollection`1"] {
                v.push(Ty::def(core().find("System.Collections.Generic", n).unwrap(), &[e]));
            }
        }
        v
    }
    /// All interfaces that it has, in .NET's order: those of the class that it extends come first.
    pub fn interfaces(self) -> &'static [Ty] {
        self.0.all.get_or_init(|| {
            let mut v = self.parent().map(|p| p.interfaces().to_vec()).unwrap_or_default();
            for i in self.declared() {
                if !v.contains(&i) {
                    v.push(i);
                }
            }
            v
        })
    }

    /// Whether an object of this type can stand where the other one is wanted.
    pub fn fits(self, to: Ty) -> bool {
        // Types can ask for each other without an end: .NET says no then.
        thread_local!(static DEEP: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        if DEEP.get() > 100 {
            return false;
        }
        DEEP.set(DEEP.get() + 1);
        let yes = self.fits_(to);
        DEEP.set(DEEP.get() - 1);
        yes
    }
    fn fits_(self, to: Ty) -> bool {
        if self == to {
            return true;
        }
        if let Some(t) = to.nullable_of() {
            return self == t;
        }
        if to == Ty::object() {
            return !matches!(self.0.k, Kind::ByRef(_) | Kind::Ptr(_));
        }
        if self.is_interface() && self.varies(to) {
            return true;
        }
        if to.is_interface() {
            if self.interfaces().iter().any(|i| i.varies(to)) {
                return true;
            }
            // An array also stands for a list of what its elements fit into.
            if let (Kind::Array(e), Kind::Def(d, [t])) = (self.0.k, to.0.k) {
                return ["IList`1", "ICollection`1", "IEnumerable`1", "IReadOnlyList`1", "IReadOnlyCollection`1"].iter().any(|n| d.is("System.Collections.Generic", n)) && e.element_fits(*t);
            }
            return false;
        }
        if let (Kind::Array(a), Kind::Array(b)) = (self.0.k, to.0.k) {
            return a.element_fits(b);
        }
        if let (Kind::Multi(a, n), Kind::Multi(b, k)) = (self.0.k, to.0.k) {
            return n == k && a.element_fits(b);
        }
        self.chain().any(|t| t.varies(to))
    }
    fn element_fits(self, to: Ty) -> bool {
        if self == to {
            return true;
        }
        if self.is_ref() && to.is_ref() {
            return self.fits(to);
        }
        // Numbers of the same size count as the same in arrays, whatever sign they have.
        let plain = |t: Ty| t.number().map(|p| match p {
            Prim::U1 => Prim::I1,
            Prim::U2 => Prim::I2,
            Prim::U4 => Prim::I4,
            Prim::U8 => Prim::I8,
            Prim::U => Prim::I,
            p => p,
        });
        self.is_value() && to.is_value() && plain(self).is_some() && plain(self) == plain(to)
    }
    /// The same type, or one that only differs in arguments that may.
    pub fn varies(self, to: Ty) -> bool {
        if self == to {
            return true;
        }
        let (Kind::Def(a, x), Kind::Def(b, y)) = (self.0.k, to.0.k) else { return false };
        a == b
            && x.len() == y.len()
            && a.variance.iter().any(|v| *v != 0)
            && x.iter().zip(y).zip(&a.variance).all(|((x, y), v)| x == y || x.is_ref() && y.is_ref() && (*v == 1 && x.fits(*y) || *v == 2 && y.fits(*x)))
    }

    // ------------------------------------------------------------ virtual methods

    /// The place of a method among the virtual ones: where it was declared, or the one that it has taken over by its name.
    fn slot_in(all: &[Slot], m: Meth) -> Option<usize> {
        all.iter().rposition(|s| s.decl.0.def == m.0.def || s.also.contains(&m.0.def))
    }
    /// The virtual methods of a class: who declared each one, and what runs. As `MethodTableBuilder` and `ClassLoader` in .NET work them out.
    pub fn slots(self) -> &'static [Slot] {
        self.0.slots.get_or_init(|| {
            let above: &[Slot] = self.parent().map_or(&[], |p| p.slots());
            let mut v: Vec<Slot> = above.to_vec();
            let Kind::Def(d, args) = self.0.k else { return v };
            // Which method overrides which one is settled for the definition: in `B<U> : A<U>`, `F(U)` stays another one than `F(int)`, also in a `B<int>`.
            if !args.is_empty() && self != d.own() {
                return d.own().slots().iter().map(|s| Slot { decl: s.decl.with(args, &[]), runs: s.runs.with(args, &[]), also: s.also.clone() }).collect();
            }
            // `PlaceVirtualMethods`: by the name and the types that the place was declared with, not by those of what runs there. The last one counts.
            for m in d.methods.iter().filter(|m| m.is_virtual() && !m.is_static()) {
                let me = Meth::open(m, self);
                let old = if m.flags & NEWSLOT == 0 { above.iter().rposition(|s| s.decl.0.def.name == m.name && s.decl.sig() == me.sig()) } else { None };
                match old {
                    Some(i) => {
                        v[i].runs = me;
                        v[i].also.push(m);
                    }
                    None => v.push(Slot { decl: me, runs: me, also: vec![] }),
                }
            }
            // `PlaceMethodImpls`: what the class says itself about places.
            for (body, decl) in d.impls() {
                let decl = decl.with(args, &[]);
                if !decl.0.owner.is_interface() && !decl.0.def.is_static() {
                    // One of its own methods can stand in the place of another one.
                    let all: &[Slot] = if decl.0.owner == self { &v } else { decl.0.owner.slots() };
                    let Some(i) = Self::slot_in(all, decl) else {
                        crate::natives::note_missing(&format!("{decl} is not virtual, but {body} stands for it"));
                        continue;
                    };
                    v[i].runs = Meth::open(body.0.def, body.0.owner.with(args, &[]));
                }
            }
            // `SetupMethodTable2`: where a method runs that has another place of its own, whatever runs in that one runs here, too.
            loop {
                let mut more = false;
                for i in 0..v.len() {
                    let own = Self::slot_in(&v, v[i].runs).unwrap_or(i);
                    if v[own].runs.0.def != v[i].runs.0.def {
                        v[i].runs = v[own].runs;
                        more = true;
                    }
                }
                if !more {
                    break;
                }
            }
            // `PropagateCovariantReturnMethodImplSlots`: the other way round, a method that stands in one of several such places stands in all of them, if the attribute is there.
            let placed = |m: Meth| m.0.owner.tdef().is_some_and(|d| d.impls().iter().any(|(b, _)| b.0.def == m.0.def));
            let kept = |m: Meth| placed(m) && !m.0.def.attributes("PreserveBaseOverridesAttribute").is_empty();
            for i in 0..above.len() {
                let (now, had) = (v[i].runs, above[i].runs);
                if now.0.def == had.0.def || !placed(now) || !kept(now) && !self.chain().skip(1).any(|k| k.slots().get(i).is_some_and(|s| kept(s.runs))) {
                    continue;
                }
                for s in v[i..above.len()].iter_mut().filter(|s| s.runs.0.def == had.0.def) {
                    s.runs = now;
                }
            }
            v
        })
    }

    /// What runs when somebody calls this method of an object of this type. None if there is nothing: an abstract class.
    pub fn runs(self, m: Meth) -> Option<Meth> {
        if m.0.owner.is_interface() {
            return self.runs_interface(m);
        }
        if !m.0.def.is_virtual() {
            return Some(m);
        }
        let s = self.slots()[m.slot()].runs;
        (!s.0.def.is_abstract()).then(|| Meth::new(s.0.def, s.0.owner, m.0.args))
    }

    fn runs_interface(self, m: Meth) -> Option<Meth> {
        if let (Kind::Array(e), Some(d)) = (self.0.k, m.0.owner.tdef()) {
            if d.params == 1 && d.ns == "System.Collections.Generic" {
                let h = core().find("System", "SZArrayHelper").unwrap();
                // As in .NET, a `uint[]` that stands for an `IEnumerable<int>` has an enumerator for `int`. For classes all but the enumerator is the code for `object`, so that `Contains` takes any object and asks for `Equals(object)`. The enumerator gets to know the elements from the array.
                let e = if e.is_value() { m.0.owner.args()[0] } else if m.0.def.name != "GetEnumerator" { Ty::object() } else { e };
                return h.methods.iter().find(|x| x.name == m.0.def.name).map(|x| Meth::new(x, Ty::def(h, &[]), &[e]));
            }
        }
        // As in .NET: from the class up, and for each one first what it has for the very interface, then what it has for another one that fits.
        for k in self.chain() {
            let Kind::Def(d, args) = k.0.k else { continue };
            let what = |i: Ty| {
                d.impls()
                    .iter()
                    .find(|(_, decl)| decl.0.def == m.0.def && decl.0.owner.with(args, &[]) == i)
                    .map(|(b, _)| Meth::open(b.0.def, b.0.owner.with(args, &[])))
                    .or_else(|| k.implements(m.0.def, i))
            };
            // What a class names itself comes in the order of its declaration, those of its interfaces included.
            let found = what(m.0.owner).or_else(|| k.interfaces().iter().filter(|i| **i != m.0.owner && i.varies(m.0.owner)).find_map(|i| what(*i)));
            if let Some(f) = found {
                let f = if f.0.def.is_virtual() { self.slots()[f.slot()].runs } else { f };
                return (!f.0.def.is_abstract()).then(|| Meth::new(f.0.def, f.0.owner, m.0.args));
            }
        }
        self.runs_default(Meth::open(m.0.def, m.0.owner), m.0.args)
    }
    /// The method of a class or of one above it that stands for one of an interface by its name, if the class has something to say about that: `MethodTableBuilder::PlaceInterfaceMethods` in .NET.
    fn implements(self, want: &'static MDef, i: Ty) -> Option<Meth> {
        let Kind::Def(d, args) = self.0.k else { return None };
        // The signatures are compared in terms of the definition. In a `C<int> : I<int>`, `F(int)` is another one than `F(T)`.
        let own = d.own();
        let open = own.declared().into_iter().find(|x| x.with(args, &[]) == i);
        let above = own.parent().filter(|p| p.interfaces().iter().any(|x| x.with(args, &[]) == i));
        let (to, named) = match (open, above) {
            (Some(x), _) => (x, d.interfaces().iter().any(|n| n.with(args, &[]) == i)),
            // What an abstract class has left open.
            (None, Some(p)) if p.tdef()?.is_abstract() => (*p.interfaces().iter().find(|x| x.with(args, &[]) == i)?, false),
            _ => return None,
        };
        let to = Meth::open(want, to);
        let of = |k: Ty| k.tdef()?.methods.iter().filter(|m| m.is_virtual() && !m.is_static() && m.public() && m.name == want.name).map(|m| Meth::open(m, k)).find(|m| m.sig() == to.sig());
        // From the last place of the class above to the first. So of two methods that only the arguments of the class make the same, the one declared last counts.
        let inherited = || {
            let fits = |s: &&Slot| s.also.last().unwrap_or(&s.decl.0.def).public() && s.decl.0.def.name == want.name && s.decl.sig() == to.sig();
            own.parent()?.slots().iter().rfind(fits).map(|s| s.decl)
        };
        // One that the class above has already is only looked for again if the class names it, and then only in the class itself.
        let found = match above {
            Some(p) if !named && (!p.tdef()?.is_abstract() || p.with(args, &[]).runs_in_class(want, i)) => None,
            Some(_) => of(own),
            None => of(own).or_else(inherited),
        };
        found.map(|f| f.with(args, &[]))
    }
    /// Whether a class or one above it has something for a method of an interface.
    fn runs_in_class(self, m: &'static MDef, i: Ty) -> bool {
        self.chain().any(|k| {
            let Kind::Def(d, args) = k.0.k else { return false };
            d.impls().iter().any(|(_, decl)| decl.0.def == m && decl.0.owner.with(args, &[]) == i) || k.implements(m, i).is_some()
        })
    }
    /// What the interfaces themselves have for a method that no class has: `MethodTable::FindDefaultInterfaceImplementation` in .NET. First for the very interface, then for one that fits.
    fn runs_default(self, want: Meth, args: &[Ty]) -> Option<Meth> {
        let to = want.0.owner;
        let has = |i: Ty, varied: bool| -> Option<Meth> {
            let Kind::Def(d, a) = i.0.k else { return None };
            if i == to || varied && i.varies(to) {
                return (!want.0.def.is_abstract()).then(|| Meth::open(want.0.def, i));
            }
            d.impls()
                .iter()
                .find(|(_, decl)| decl.0.def == want.0.def && { let o = decl.0.owner.with(a, &[]); o == to || varied && o.varies(to) })
                .map(|(body, _)| Meth::open(body.0.def, body.0.owner.with(a, &[])))
        };
        for varied in [false, true] {
            if varied && to.tdef()?.variance.iter().all(|v| *v == 0) {
                return None;
            }
            let mut all: Vec<Option<(Ty, Meth)>> = vec![];
            for k in self.chain() {
                let from = k.parent().map_or(0, |p| p.interfaces().len());
                for &i in &k.interfaces()[from..] {
                    let Some(m) = has(i, varied) else { continue };
                    let (mut put, mut finer) = (true, false);
                    for c in all.iter_mut() {
                        let Some((o, _)) = *c else { continue };
                        if o == i {
                            put = false;
                            break;
                        }
                        if varied && o.tdef() == i.tdef() {
                            continue;
                        }
                        if i.fits(o) {
                            *c = (!finer).then_some((i, m));
                            (finer, put) = (true, false);
                        } else if o.fits(i) {
                            put = false;
                            break;
                        }
                    }
                    if put {
                        all.push(Some((i, m)));
                    }
                }
            }
            let mut left = all.into_iter().flatten();
            let Some((i, best)) = left.next() else { continue };
            // With several, .NET throws an `AmbiguousImplementationException`.
            if !varied && left.any(|(o, _)| o != i) {
                return None;
            }
            return (!best.0.def.is_abstract()).then(|| Meth::new(best.0.def, best.0.owner, args));
        }
        None
    }

    /// The method that a type has for a static one of an interface.
    pub fn runs_static(self, m: Meth) -> Option<Meth> {
        let i = m.0.owner;
        let want = Meth::open(m.0.def, i);
        for k in self.chain() {
            let Kind::Def(d, args) = k.0.k else { continue };
            for (body, decl) in d.impls() {
                if decl.0.def == m.0.def && decl.0.owner.with(args, &[]) == i {
                    return Some(Meth::new(body.0.def, body.0.owner.with(args, &[]), m.0.args));
                }
            }
        }
        self.runs_default(want, m.0.args)
    }
}

/// The type as a message writes it.
impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.0.k {
            Kind::Def(d, a) => {
                write!(f, "{}", d.full())?;
                if !a.is_empty() {
                    write!(f, "<")?;
                    for (i, t) in a.iter().enumerate() {
                        write!(f, "{}{t}", if i > 0 { "," } else { "" })?;
                    }
                    write!(f, ">")?;
                }
                Ok(())
            }
            Kind::Array(t) => write!(f, "{t}[]"),
            Kind::Multi(t, n) => write!(f, "{t}[{}]", ",".repeat(n as usize - 1)),
            Kind::ByRef(t) => write!(f, "{t}&"),
            Kind::Ptr(t) => write!(f, "{t}*"),
            Kind::Var(n) => write!(f, "!{n}"),
            Kind::MVar(n) => write!(f, "!!{n}"),
            Kind::Fn(s) => write!(f, "fn{s}"),
            Kind::Any(p) => write!(f, "${}{}", if p[0] == 0 { "T" } else { "M" }, p[1..].iter().map(|i| i.to_string()).collect::<Vec<_>>().join(".")),
            Kind::Missing(n) => write!(f, "?{n}"),
        }
    }
}
impl fmt::Debug for Ty {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self}")
    }
}
impl fmt::Display for Sig {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "(")?;
        for (i, t) in self.params.iter().enumerate() {
            write!(f, "{}{t}", if i > 0 { "," } else { "" })?;
        }
        write!(f, "):{}", self.ret)
    }
}

// ---------------------------------------------------------------- methods

#[derive(Clone)]
pub struct Slot {
    pub decl: Meth,
    pub runs: Meth,
    /// The methods of classes on the way that have taken it over by their name.
    pub also: Vec<&'static MDef>,
}

/// A method with the type that it belongs to, and with its own arguments.
#[derive(Clone, Copy)]
pub struct Meth(pub &'static MethData);
pub struct MethData {
    pub def: &'static MDef,
    pub owner: Ty,
    pub args: &'static [Ty],
    sig: OnceLock<Sig>,
    slot: OnceLock<usize>,
}
impl PartialEq for Meth {
    fn eq(&self, o: &Meth) -> bool {
        std::ptr::eq(self.0, o.0)
    }
}
impl Eq for Meth {}
impl Hash for Meth {
    fn hash<H: Hasher>(&self, h: &mut H) {
        (self.0 as *const MethData as usize).hash(h)
    }
}
impl Meth {
    pub fn new(def: &'static MDef, owner: Ty, args: &[Ty]) -> Meth {
        let blurred = def.blurred(args);
        let args = blurred.as_deref().unwrap_or(args);
        let args: &'static [Ty] = unsafe { std::mem::transmute::<&[Ty], &'static [Ty]>(args) };
        let mut s = METHS[shard(&(def, owner, args))].lock().unwrap();
        let s = s.get_or_insert_default();
        if let Some(m) = s.get(&(def, owner, args)) {
            return *m;
        }
        let args = leak(args);
        let m = Meth(Box::leak(Box::new(MethData { def, owner, args, sig: OnceLock::new(), slot: OnceLock::new() })));
        s.insert((def, owner, args), m);
        m
    }
    /// The method of a type, with its own parameters as arguments.
    pub fn open(def: &'static MDef, owner: Ty) -> Meth {
        Meth::new(def, owner, &(0..def.sig().generic).map(Ty::mvar).collect::<Vec<_>>())
    }
    pub fn with(self, c: &[Ty], m: &[Ty]) -> Meth {
        Meth::new(self.0.def, self.0.owner.with(c, m), &self.0.args.iter().map(|t| t.with(c, m)).collect::<Vec<_>>())
    }
    /// The method for any classes in the place of the ones it has as arguments.
    pub fn shape(self) -> Meth {
        // What arrays have as lists is code for `object` in .NET, for all classes, and not code that asks for the class: see `runs_interface`.
        if self.0.owner.is_def("System", "SZArrayHelper") && self.0.def.name != "GetEnumerator" {
            return self;
        }
        let o = match self.0.owner.0.k {
            Kind::Def(..) => self.0.owner.shape(),
            _ => self.0.owner,
        };
        Meth::new(self.0.def, o, &shapes(self.0.args, &[1]))
    }
    pub fn fill(self, c: &[Ty], m: &[Ty]) -> Meth {
        if !self.any() {
            return self;
        }
        Meth::new(self.0.def, self.0.owner.fill(c, m), &self.0.args.iter().map(|t| t.fill(c, m)).collect::<Vec<_>>())
    }
    /// Whether it stands for several, see `Ty::any`.
    /// The method as a text that no other one has.
    pub fn exact(self) -> String {
        let mut s = format!("{self} {}:{} {}", self.0.def.module.m.name, self.0.def.row, self.0.owner.exact());
        self.0.args.iter().for_each(|t| s.push_str(&t.exact()));
        s
    }
    pub fn any(self) -> bool {
        self.0.owner.0.any || self.0.args.iter().any(|t| t.0.any)
    }
    /// Its parameters and result.
    pub fn sig(self) -> &'static Sig {
        self.0.sig.get_or_init(|| {
            let s = self.0.def.sig();
            let (c, m) = (self.0.owner.args(), self.0.args);
            Sig { this: s.this, generic: s.generic, params: s.params.iter().map(|t| t.with(c, m)).collect(), ret: s.ret.with(c, m) }
        })
    }
    /// Which virtual method of its class it is.
    pub fn slot(self) -> usize {
        *self.0.slot.get_or_init(|| {
            Ty::slot_in(self.0.owner.slots(), self).unwrap_or_else(|| panic!("{self} is not virtual"))
        })
    }
    pub fn name(self) -> &'static str {
        self.0.def.name
    }
    /// Whether it is this one of .NET's own.
    pub fn is(self, ns: &str, class: &str, name: &str) -> bool {
        self.0.def.name == name && self.0.owner.is_def(ns, class)
    }
    /// All arguments, that of `this` too.
    pub fn takes(self) -> Vec<Ty> {
        let s = self.sig();
        let this = s.this.then(|| if self.0.owner.is_value() { Ty::byref(self.0.owner) } else { self.0.owner });
        this.into_iter().chain(s.params.iter().copied()).collect()
    }
}
impl fmt::Display for Meth {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}", self.0.owner, self.0.def.name)?;
        if !self.0.args.is_empty() {
            write!(f, "<")?;
            for (i, t) in self.0.args.iter().enumerate() {
                write!(f, "{}{t}", if i > 0 { "," } else { "" })?;
            }
            write!(f, ">")?;
        }
        write!(f, "{}", self.sig())
    }
}
impl fmt::Debug for Meth {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self}")
    }
}
