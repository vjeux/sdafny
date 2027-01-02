//! Where fields lie. An object begins with two words of 32 bits: its class, and one for its lock and its hash. Behind them come its fields, each at a
//! multiple of its size. A reference takes four bytes. A struct without references looks exactly as in .NET: some code there reads it through
//! addresses of another type, and the system's functions write into it.

use crate::types::*;

/// Bytes in front of the fields of an object.
pub const HEAD: u32 = 8;

#[derive(Debug)]
pub struct Layout {
    /// Bytes of a value, or of an object with its head.
    pub size: u32,
    /// What its address is a multiple of.
    pub align: u32,
    /// The fields that the type itself declares, and the byte that each one begins at.
    pub fields: Vec<(&'static FDef, Ty, u32)>,
    /// The words where references are, those of the parent too.
    pub refs: Vec<u32>,
    /// Bytes of a struct that no field has, but that a copy of it has to have, too: where they begin, and how many (8, 4, 2 or 1).
    pub gaps: Vec<(u32, u32)>,
    /// How many times the only field is there, one behind the other: `[InlineArray]`, and `fixed` buffers.
    pub times: u32,
    /// References that the runtime added, and their bytes.
    pub added: Vec<(String, u32)>,
}
impl std::fmt::Debug for FDef {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

/// Bytes that a value takes, and what its address is a multiple of.
pub fn size(t: Ty) -> (u32, u32) {
    match t.0.k {
        // The object, and how many bytes behind its beginning.
        Kind::ByRef(_) => (8, 4),
        _ => match t.number() {
            Some(p) => (p.size(), p.size().max(1)),
            None if t.is_ref() => (4, 4),
            None => {
                let l = layout(t);
                (l.size, l.align)
            }
        },
    }
}
/// Bytes that an element takes in an array.
pub fn element(t: Ty) -> u32 {
    size(t).0
}
/// Words that a value fills or touches.
pub fn words(t: Ty) -> u32 {
    size(t).0.div_ceil(4)
}
/// The words of a value that are references.
pub fn refs(t: Ty) -> Vec<u32> {
    match t.0.k {
        Kind::ByRef(_) => vec![0],
        _ if t.number().is_some() => vec![],
        _ if t.is_ref() => vec![0],
        _ => layout(t).refs.clone(),
    }
}
fn up(n: u32, to: u32) -> u32 {
    n.div_ceil(to) * to
}

/// Whether a value at this byte of an object or a struct is not at a multiple of its size. .NET allows that in structs that say where their fields are.
pub fn odd(t: Ty, at: u32) -> bool {
    !t.is_ref() && refs(t).is_empty() && at % size(t).1 != 0
}
/// Whether the bytes of a struct say everything about it, so that two are equal if these are. As `CanCompareBitsOrUseFastGetHashCode` in .NET.
pub fn plain(t: Ty) -> bool {
    if let Some(p) = t.number() {
        return !matches!(p, Prim::R4 | Prim::R8);
    }
    let l = layout(t);
    l.refs.is_empty() && !own_equality(t, true) && l.fields.iter().map(|f| size(f.1).0).sum::<u32>() == l.size && l.fields.iter().all(|f| f.1.number().is_some() && plain(f.1))
}
/// Whether a struct has an `Equals` or a `GetHashCode` of its own; both, if not `any`.
pub fn own_equality(t: Ty, any: bool) -> bool {
    let o = Ty::object();
    let own = |n: &str| t.runs(Meth::new(o.tdef().unwrap().methods.iter().find(|m| m.name == n && !m.is_static()).unwrap(), o, &[])).is_some_and(|m| !m.0.owner.is_def("System", "ValueType"));
    let (a, b) = (own("Equals"), own("GetHashCode"));
    if any { a || b } else { a && b }
}
/// The layout of a class or of a struct.
pub fn layout(t: Ty) -> &'static Layout {
    t.0.layout.get_or_init(|| {
        let Kind::Def(d, args) = t.0.k else { panic!("{t} has no fields") };
        let value = t.is_value();
        let mut l = match t.parent() {
            Some(p) if !value => {
                let p = layout(p);
                Layout { size: p.size, align: p.align, fields: vec![], refs: p.refs.clone(), gaps: vec![], times: 1, added: vec![] }
            }
            _ => Layout { size: if value { 0 } else { HEAD }, align: 1, fields: vec![], refs: vec![], gaps: vec![], times: 1, added: vec![] },
        };
        let from = l.size;
        let own: Vec<&'static FDef> = d.fields.iter().filter(|f| !f.is_static()).copied().collect();
        let explicit = d.explicit() && own.iter().all(|f| f.at.is_some());
        for f in own {
            let ft = f.ty().with(args, &[]);
            let (n, mut align) = size(ft);
            if d.pack != 0 && refs(ft).is_empty() {
                align = align.min(d.pack);
            }
            let at = if explicit { from + f.at.unwrap() } else { up(l.size, align) };
            let r = refs(ft);
            assert!(r.is_empty() || at % 4 == 0, "{t}.{} lies at byte {at}", f.name);
            l.align = l.align.max(align);
            l.size = l.size.max(at + n);
            l.refs.extend(r.iter().map(|r| at / 4 + r));
            l.fields.push((f, ft, at));
        }
        if !value {
            for n in crate::natives::added(t) {
                let at = up(l.size, 4);
                l.size = at + 4;
                l.refs.push(at / 4);
                l.added.push((n, at));
            }
        }
        let one = up(l.size.max(1), l.align);
        if let Some(a) = d.attributes("InlineArrayAttribute").first() {
            l.times = u32::from_le_bytes(a[2..6].try_into().unwrap());
        } else if value && l.fields.len() == 1 && d.size > one && d.name.ends_with("e__FixedBuffer") {
            l.times = d.size / one;
        }
        if l.times > 1 {
            let rs = l.refs.clone();
            l.size = one * l.times;
            l.refs = (0..l.times).flat_map(|i| rs.iter().map(move |r| i * one / 4 + r)).collect();
        }
        if value {
            l.size = up(l.size.max(d.size).max(1), l.align);
            // Only a struct that says how large it is, or where its fields are, can have bytes that somebody gets at without a field.
            if (d.size > 0 || explicit) && l.times == 1 && l.refs.is_empty() {
                let mut free: Vec<bool> = vec![true; l.size as usize];
                l.fields.iter().for_each(|(_, t, at)| free[*at as usize..(*at + size(*t).0) as usize].fill(false));
                let (mut at, end) = (0, l.size);
                while at < end {
                    let n = [8, 4, 2, 1].into_iter().find(|n| at % n == 0 && at + n <= end && free[at as usize..(at + n) as usize].iter().all(|f| *f)).unwrap_or(0);
                    if n > 0 {
                        l.gaps.push((at, n));
                    }
                    at += n.max(1);
                }
                // More than that is room between things that threads write, which nobody copies.
                if l.gaps.len() > 24 {
                    l.gaps.clear();
                }
            }
        }
        l.refs.sort();
        l.refs.dedup();
        l
    })
}
/// The byte of an object or a struct where a field begins.
pub fn offset(owner: Ty, f: &'static FDef) -> u32 {
    layout(owner).fields.iter().find(|x| x.0 == f).unwrap_or_else(|| panic!("{owner} has no field {}", f.name)).2
}
/// Words of an object, an even number.
pub fn object(t: Ty) -> u32 {
    let n = if t.is_value() { up(HEAD, size(t).1.min(8)) + size(t).0 } else { layout(t).size };
    n.div_ceil(8) * 2
}
/// Whether some fields of a struct share their place. Then a value has to lie in memory, so that who writes one of them changes the others.
pub fn overlaps(t: Ty) -> bool {
    if !t.is_struct() {
        return false;
    }
    let l = &layout(t).fields;
    l.iter().any(|x| overlaps(x.1)) || l.iter().enumerate().any(|(i, x)| l[..i].iter().any(|y| x.2 < y.2 + element(y.1) && y.2 < x.2 + element(x.1)))
}
