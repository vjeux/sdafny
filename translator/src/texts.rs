//! The texts of .NET's libraries: messages of exceptions and the like. An assembly has them in a file with a name for each, and a class `SR` that asks for them by name. The translator puts the text itself in the place of the question.

use crate::meta::*;
use crate::types::*;
use std::collections::HashMap;
use std::sync::Mutex;

static ALL: Mutex<Option<HashMap<String, &'static HashMap<String, String>>>> = Mutex::new(None);

/// The text with that name in an assembly's file for the class `SR`.
pub fn of(module: &'static Mod, name: &str) -> Option<&'static str> {
    let mut all = ALL.lock().unwrap();
    let t = *all.get_or_insert_default().entry(module.m.name.clone()).or_insert_with(|| Box::leak(Box::new(module.m.embedded().into_iter().filter(|(n, _)| n.starts_with("FxResources.") && n.ends_with(".SR.resources") || *n == "System.Private.CoreLib.Strings.resources").flat_map(|(_, d)| read(d)).collect())));
    t.get(name).map(|s| s.as_str())
}
/// Whether an assembly has a file with texts for a class, by its name.
pub fn named(d: &'static TDef) -> bool {
    d.outer.is_none() && d.methods.iter().any(|m| m.name == "get_ResourceManager") && d.module.m.embedded().iter().any(|(n, _)| n.strip_suffix(".resources") == Some(&d.full()))
}
/// The text with that name in the file of a class.
pub fn in_class(d: &'static TDef, name: &str) -> Option<String> {
    let (_, b) = d.module.m.embedded().into_iter().find(|(n, _)| n.strip_suffix(".resources") == Some(&d.full()))?;
    read(b).into_iter().find(|x| x.0 == name).map(|x| x.1)
}
/// Whether a class is such a one.
pub fn asks(d: &'static TDef) -> bool {
    d.name == "SR" && d.outer.is_none() && d.methods.iter().any(|m| m.name == "GetResourceString")
}

/// Reads a file of the kind `.resources`: names in the order of their hashes, and texts.
fn read(d: &[u8]) -> Vec<(String, String)> {
    let mut r = Reader::new(d);
    assert_eq!(r.u32(), 0xbeefcace);
    r.u32();
    let skip = r.u32() as usize;
    let mut at = 12 + skip;
    let u32_at = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap());
    assert_eq!(u32_at(at), 2);
    let (n, types) = (u32_at(at + 4) as usize, u32_at(at + 8) as usize);
    at += 12;
    // Lengths have seven bits in each byte.
    let length = |at: &mut usize| {
        let (mut v, mut s) = (0usize, 0);
        loop {
            let b = d[*at];
            *at += 1;
            v |= ((b & 127) as usize) << s;
            s += 7;
            if b < 128 {
                return v;
            }
        }
    };
    for _ in 0..types {
        at += length(&mut at);
    }
    at = at.div_ceil(8) * 8 + 4 * n;
    let places: Vec<usize> = (0..n).map(|i| u32_at(at + 4 * i) as usize).collect();
    at += 4 * n;
    let data = u32_at(at) as usize;
    let names = at + 4;
    places
        .into_iter()
        .filter_map(|p| {
            let mut at = names + p;
            let l = length(&mut at);
            let name: Vec<u16> = d[at..at + l].chunks(2).map(|c| c[0] as u16 | (c[1] as u16) << 8).collect();
            let mut v = data + u32_at(at + l) as usize;
            let kind = length(&mut v);
            let l = if kind == 1 { length(&mut v) } else { return None };
            Some((String::from_utf16(&name).unwrap(), String::from_utf8_lossy(&d[v..v + l]).into_owned()))
        })
        .collect()
}
