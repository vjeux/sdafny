//! Reads .NET assemblies: the tables of ECMA-335, part II.22, and those of portable PDB files.

use std::fs;
use std::path::Path;

/// What a column of a table holds.
#[derive(Clone, Copy)]
enum Col {
    U1,
    U2,
    U4,
    Str,
    Guid,
    Blob,
    Idx(u8),
    Coded(Kinds),
}
use Col::*;

/// Kinds of references into one of several tables: how many bits say which, and the tables.
#[derive(Clone, Copy)]
pub enum Kinds {
    TypeDefOrRef,
    HasConstant,
    HasCustomAttribute,
    HasFieldMarshal,
    HasDeclSecurity,
    MemberRefParent,
    HasSemantics,
    MethodDefOrRef,
    MemberForwarded,
    Implementation,
    CustomAttributeType,
    ResolutionScope,
    TypeOrMethodDef,
    HasCustomDebugInformation,
}
impl Kinds {
    fn tables(self) -> (u32, &'static [u8]) {
        match self {
            Kinds::TypeDefOrRef => (2, &[2, 1, 0x1b]),
            Kinds::HasConstant => (2, &[4, 8, 0x17]),
            Kinds::HasCustomAttribute => (5, &[6, 4, 1, 2, 8, 9, 0xa, 0, 0xe, 0x17, 0x14, 0x11, 0x1a, 0x1b, 0x20, 0x23, 0x26, 0x27, 0x28, 0x2a, 0x2c, 0x2b]),
            Kinds::HasFieldMarshal => (1, &[4, 8]),
            Kinds::HasDeclSecurity => (2, &[2, 6, 0x20]),
            Kinds::MemberRefParent => (3, &[2, 1, 0x1a, 6, 0x1b]),
            Kinds::HasSemantics => (1, &[0x14, 0x17]),
            Kinds::MethodDefOrRef => (1, &[6, 0xa]),
            Kinds::MemberForwarded => (1, &[4, 6]),
            Kinds::Implementation => (2, &[0x26, 0x23, 0x27]),
            Kinds::CustomAttributeType => (3, &[0x3f, 0x3f, 6, 0xa, 0x3f]),
            Kinds::ResolutionScope => (2, &[0, 0x1a, 0x23, 1]),
            Kinds::TypeOrMethodDef => (1, &[2, 6]),
            Kinds::HasCustomDebugInformation => (5, &[6, 4, 1, 2, 8, 9, 0xa, 0, 0xe, 0x17, 0x14, 0x11, 0x1a, 0x1b, 0x20, 0x23, 0x26, 0x27, 0x28, 0x2a, 0x2c, 0x2b, 0x30, 0x32, 0x33, 0x34, 0x35]),
        }
    }
    /// The table and the row that a value stands for.
    pub fn read(self, v: u32) -> (u8, u32) {
        let (bits, tables) = self.tables();
        (tables[(v & ((1 << bits) - 1)) as usize], v >> bits)
    }
}

// Numbers of the tables that others use.
pub const TYPE_REF: u8 = 1;
pub const TYPE_DEF: u8 = 2;
pub const FIELD: u8 = 4;
pub const METHOD_DEF: u8 = 6;
pub const PARAM: u8 = 8;
pub const INTERFACE_IMPL: u8 = 9;
pub const MEMBER_REF: u8 = 0xa;
pub const CONSTANT: u8 = 0xb;
pub const CUSTOM_ATTRIBUTE: u8 = 0xc;
pub const CLASS_LAYOUT: u8 = 0xf;
pub const FIELD_LAYOUT: u8 = 0x10;
pub const STAND_ALONE_SIG: u8 = 0x11;
pub const PROPERTY_MAP: u8 = 0x15;
pub const PROPERTY: u8 = 0x17;
pub const METHOD_SEMANTICS: u8 = 0x18;
pub const METHOD_IMPL: u8 = 0x19;
pub const MODULE_REF: u8 = 0x1a;
pub const TYPE_SPEC: u8 = 0x1b;
pub const IMPL_MAP: u8 = 0x1c;
pub const FIELD_RVA: u8 = 0x1d;
pub const ASSEMBLY: u8 = 0x20;
pub const ASSEMBLY_REF: u8 = 0x23;
pub const EXPORTED_TYPE: u8 = 0x27;
pub const MANIFEST_RESOURCE: u8 = 0x28;
pub const NESTED_CLASS: u8 = 0x29;
pub const GENERIC_PARAM: u8 = 0x2a;
pub const METHOD_SPEC: u8 = 0x2b;
pub const GENERIC_CONSTRAINT: u8 = 0x2c;
pub const DOCUMENT: u8 = 0x30;
pub const METHOD_DEBUG: u8 = 0x31;
pub const LOCAL_SCOPE: u8 = 0x32;
pub const LOCAL_VARIABLE: u8 = 0x33;

fn columns(table: u8) -> &'static [Col] {
    use Kinds::*;
    match table {
        0x00 => &[U2, Str, Guid, Guid, Guid],
        0x01 => &[Coded(ResolutionScope), Str, Str],
        0x02 => &[U4, Str, Str, Coded(TypeDefOrRef), Idx(4), Idx(6)],
        0x03 => &[Idx(4)],
        0x04 => &[U2, Str, Blob],
        0x05 => &[Idx(6)],
        0x06 => &[U4, U2, U2, Str, Blob, Idx(8)],
        0x07 => &[Idx(8)],
        0x08 => &[U2, U2, Str],
        0x09 => &[Idx(2), Coded(TypeDefOrRef)],
        0x0a => &[Coded(MemberRefParent), Str, Blob],
        0x0b => &[U1, U1, Coded(HasConstant), Blob],
        0x0c => &[Coded(HasCustomAttribute), Coded(CustomAttributeType), Blob],
        0x0d => &[Coded(HasFieldMarshal), Blob],
        0x0e => &[U2, Coded(HasDeclSecurity), Blob],
        0x0f => &[U2, U4, Idx(2)],
        0x10 => &[U4, Idx(4)],
        0x11 => &[Blob],
        0x12 => &[Idx(2), Idx(0x14)],
        0x13 => &[Idx(0x14)],
        0x14 => &[U2, Str, Coded(TypeDefOrRef)],
        0x15 => &[Idx(2), Idx(0x17)],
        0x16 => &[Idx(0x17)],
        0x17 => &[U2, Str, Blob],
        0x18 => &[U2, Idx(6), Coded(HasSemantics)],
        0x19 => &[Idx(2), Coded(MethodDefOrRef), Coded(MethodDefOrRef)],
        0x1a => &[Str],
        0x1b => &[Blob],
        0x1c => &[U2, Coded(MemberForwarded), Str, Idx(0x1a)],
        0x1d => &[U4, Idx(4)],
        0x1e => &[U4, U4],
        0x1f => &[U4],
        0x20 => &[U4, U2, U2, U2, U2, U4, Blob, Str, Str],
        0x21 => &[U4],
        0x22 => &[U4, U4, U4],
        0x23 => &[U2, U2, U2, U2, U4, Blob, Str, Str, Blob],
        0x24 => &[U4, Idx(0x23)],
        0x25 => &[U4, U4, U4, Idx(0x23)],
        0x26 => &[U4, Str, Blob],
        0x27 => &[U4, U4, Str, Str, Coded(Implementation)],
        0x28 => &[U4, U4, Str, Coded(Implementation)],
        0x29 => &[Idx(2), Idx(2)],
        0x2a => &[U2, U2, Coded(TypeOrMethodDef), Str],
        0x2b => &[Coded(MethodDefOrRef), Blob],
        0x2c => &[Idx(0x2a), Coded(TypeDefOrRef)],
        0x30 => &[Blob, Guid, Blob, Guid],
        0x31 => &[Idx(0x30), Blob],
        0x32 => &[Idx(6), Idx(0x35), Idx(0x33), Idx(0x34), U4, U4],
        0x33 => &[U2, U2, Str],
        0x34 => &[Str, Blob],
        0x35 => &[Idx(0x35), Blob],
        0x36 => &[Idx(6), Idx(6)],
        0x37 => &[Coded(HasCustomDebugInformation), Guid, Blob],
        _ => panic!("a table with the number {table:#x}"),
    }
}

#[derive(Default)]
struct Table {
    rows: u32,
    size: u32,
    at: usize,
    /// Offset and width of each column.
    cols: Vec<(u32, u8)>,
}

/// The tables and heaps of an assembly or a PDB file.
pub struct Module {
    pub name: String,
    data: &'static [u8],
    /// Address, length, and place in the file.
    sections: Vec<(u32, u32, u32)>,
    strings: &'static [u8],
    us: &'static [u8],
    blobs: &'static [u8],
    tables: Vec<Table>,
    /// Where the embedded files begin.
    resources: u32,
    /// The token of the method that a program begins with, or 0.
    pub entry: u32,
}

fn u16_at(d: &[u8], at: usize) -> u32 {
    u16::from_le_bytes([d[at], d[at + 1]]) as u32
}
fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

impl Module {
    /// Whether it has code for processors by ARM. .NET's files for Linux and Macs say so in a way of their own, by another number for each system that is mixed into that of the processor.
    pub fn is_arm(&self) -> bool {
        let pe = u32_at(self.data, 0x3c) as usize;
        [0xaa64, 0xaa64 ^ 0x7b79, 0xaa64 ^ 0x4644].contains(&u16_at(self.data, pe + 4))
    }
    /// An assembly; none if the file is no .NET one.
    pub fn assembly(path: &Path) -> Option<Module> {
        let data: &'static [u8] = Box::leak(fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).into_boxed_slice());
        if data.len() < 0x40 || &data[0..2] != b"MZ" {
            return None;
        }
        let pe = u32_at(data, 0x3c) as usize;
        let sections_n = u16_at(data, pe + 6) as usize;
        let optional = u16_at(data, pe + 20) as usize;
        let opt = pe + 24;
        let dirs = opt + if u16_at(data, opt) == 0x10b { 96 } else { 112 };
        let sections = (0..sections_n)
            .map(|i| {
                let s = opt + optional + 40 * i;
                (u32_at(data, s + 12), u32_at(data, s + 8).max(u32_at(data, s + 16)), u32_at(data, s + 20))
            })
            .collect();
        let mut m = Module { name: path.file_stem().unwrap().to_string_lossy().into_owned(), data, sections, strings: &[], us: &[], blobs: &[], tables: vec![], resources: 0, entry: 0 };
        let cli = u32_at(data, dirs + 14 * 8);
        if cli == 0 {
            return None;
        }
        let cli = m.rva(cli);
        let root = m.rva(u32_at(cli, 8));
        m.resources = u32_at(cli, 24);
        m.entry = u32_at(cli, 20);
        m.metadata(root, None);
        Some(m)
    }

    /// A portable PDB file. Its tables name rows of the assembly's.
    pub fn pdb(path: &Path) -> Module {
        let data: &'static [u8] = Box::leak(fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).into_boxed_slice());
        let mut m = Module { name: path.file_stem().unwrap().to_string_lossy().into_owned(), data, sections: vec![], strings: &[], us: &[], blobs: &[], tables: vec![], resources: 0, entry: 0 };
        m.metadata(data, Some(()));
        m
    }

    /// What stands at an address, up to the end of its section.
    pub fn rva(&self, rva: u32) -> &'static [u8] {
        let (va, size, at) = *self.sections.iter().find(|s| s.0 <= rva && rva < s.0 + s.1).unwrap_or_else(|| panic!("{}: no section has {rva:#x}", self.name));
        &self.data[(at + rva - va) as usize..((at + size) as usize).min(self.data.len())]
    }

    fn metadata(&mut self, root: &'static [u8], pdb: Option<()>) {
        assert_eq!(u32_at(root, 0), 0x424a5342, "{}: no metadata", self.name);
        let version = u32_at(root, 12) as usize;
        let streams = u16_at(root, 18 + version) as usize;
        let mut at = 20 + version;
        let (mut tables, mut info): (&[u8], &[u8]) = (&[], &[]);
        for _ in 0..streams {
            let (off, size) = (u32_at(root, at) as usize, u32_at(root, at + 4) as usize);
            let end = at + 8 + root[at + 8..].iter().position(|&b| b == 0).unwrap();
            let s = &root[off..off + size];
            match &root[at + 8..end] {
                b"#Strings" => self.strings = s,
                b"#US" => self.us = s,
                b"#Blob" => self.blobs = s,
                b"#~" | b"#-" => tables = s,
                b"#Pdb" => info = s,
                _ => {}
            }
            at = (end + 4) & !3;
        }
        let heaps = tables[6];
        let valid = u64::from_le_bytes(tables[8..16].try_into().unwrap());
        let mut rows = [0u32; 64];
        let mut p = 24;
        for (t, r) in rows.iter_mut().enumerate() {
            if valid >> t & 1 != 0 {
                *r = u32_at(tables, p);
                p += 4;
            }
        }
        // A PDB file says how long the assembly's tables are, because its indices point there.
        let mut wide = rows;
        if pdb.is_some() {
            let refs = u64::from_le_bytes(info[24..32].try_into().unwrap());
            let mut q = 32;
            for (t, r) in wide.iter_mut().enumerate() {
                if refs >> t & 1 != 0 {
                    *r = u32_at(info, q);
                    q += 4;
                }
            }
        }
        let width = |c: Col| -> u8 {
            match c {
                U1 => 1,
                U2 => 2,
                U4 => 4,
                Str => if heaps & 1 != 0 { 4 } else { 2 },
                Guid => if heaps & 2 != 0 { 4 } else { 2 },
                Blob => if heaps & 4 != 0 { 4 } else { 2 },
                Idx(t) => if wide[t as usize] >= 0x10000 { 4 } else { 2 },
                Coded(k) => {
                    let (bits, ts) = k.tables();
                    if ts.iter().any(|&t| t < 0x3f && wide[t as usize] >= 1 << (16 - bits)) { 4 } else { 2 }
                }
            }
        };
        let base = tables.as_ptr() as usize - self.data.as_ptr() as usize;
        for t in 0..64u8 {
            let mut table = Table { rows: rows[t as usize], ..Table::default() };
            if table.rows > 0 {
                for &c in columns(t) {
                    let w = width(c);
                    table.cols.push((table.size, w));
                    table.size += w as u32;
                }
                table.at = base + p;
                p += (table.size * table.rows) as usize;
            }
            self.tables.push(table);
        }
    }
    /// The assembly's whole name, as in ``System.Private.CoreLib, Version=8.0.0.0, Culture=neutral, PublicKeyToken=7cec85d7bea7798e``.
    pub fn identity(&self) -> String {
        if self.rows(ASSEMBLY) == 0 {
            return self.name.clone();
        }
        let v: Vec<String> = (1..5).map(|c| self.get(ASSEMBLY, 1, c).to_string()).collect();
        let culture = self.str(ASSEMBLY, 1, 8);
        let key = self.blob(ASSEMBLY, 1, 6);
        let token = if key.is_empty() { "null".to_string() } else { sha1(key).iter().rev().take(8).map(|b| format!("{b:02x}")).collect() };
        format!("{}, Version={}, Culture={}, PublicKeyToken={token}", self.str(ASSEMBLY, 1, 7), v.join("."), if culture.is_empty() { "neutral" } else { culture })
    }

    /// What a program needs to read the tables itself: the bytes of all tables, of the names, and of the blobs, one behind the other, where the names and the blobs begin, and for each of the 64 tables its place, the number of its rows, their length, and place and length of each column.
    #[allow(clippy::type_complexity)]
    pub fn raw(&self) -> (Vec<u8>, u32, u32, Vec<(u32, u32, u32, Vec<(u32, u8)>)>) {
        let from = self.tables.iter().filter(|t| t.rows > 0).map(|t| t.at).min().unwrap_or(0);
        let to = self.tables.iter().filter(|t| t.rows > 0).map(|t| t.at + (t.size * t.rows) as usize).max().unwrap_or(0);
        let mut d = self.data[from..to].to_vec();
        let strings = d.len() as u32;
        d.extend(self.strings);
        let blobs = d.len() as u32;
        d.extend(self.blobs);
        (d, strings, blobs, self.tables.iter().map(|t| (if t.rows > 0 { (t.at - from) as u32 } else { 0 }, t.rows, t.size, t.cols.clone())).collect())
    }

    pub fn rows(&self, table: u8) -> u32 {
        self.tables[table as usize].rows
    }
    /// A column of a row. Rows and columns count from 1 and 0.
    pub fn get(&self, table: u8, row: u32, col: usize) -> u32 {
        let t = &self.tables[table as usize];
        assert!(row >= 1 && row <= t.rows, "{}: table {table:#x} has no row {row}", self.name);
        let (off, w) = t.cols[col];
        let at = t.at + ((row - 1) * t.size + off) as usize;
        match w {
            1 => self.data[at] as u32,
            2 => u16_at(self.data, at),
            _ => u32_at(self.data, at),
        }
    }
    pub fn str(&self, table: u8, row: u32, col: usize) -> &'static str {
        let s = &self.strings[self.get(table, row, col) as usize..];
        std::str::from_utf8(&s[..s.iter().position(|&b| b == 0).unwrap()]).unwrap()
    }
    pub fn blob(&self, table: u8, row: u32, col: usize) -> &'static [u8] {
        self.blob_at(self.get(table, row, col))
    }
    pub fn blob_at(&self, at: u32) -> &'static [u8] {
        // A file with no such data has not even the empty piece at its beginning.
        if at == 0 {
            return &[];
        }
        let mut r = Reader { d: &self.blobs[at as usize..], at: 0 };
        let n = r.compressed() as usize;
        &r.d[r.at..r.at + n]
    }
    /// A string of the program, as `ldstr` names it.
    pub fn text(&self, at: u32) -> Vec<u16> {
        let mut r = Reader { d: &self.us[at as usize..], at: 0 };
        let n = r.compressed() as usize;
        r.d[r.at..r.at + n / 2 * 2].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect()
    }
    /// The rows of `table` that belong to `row` of `owner`: the list goes up to where that of the next row begins.
    pub fn list(&self, owner: u8, row: u32, col: usize, table: u8) -> std::ops::Range<u32> {
        let from = self.get(owner, row, col);
        let to = if row < self.rows(owner) { self.get(owner, row + 1, col) } else { self.rows(table) + 1 };
        from..to.max(from)
    }
    /// The files that are embedded in the assembly.
    pub fn embedded(&self) -> Vec<(&'static str, &'static [u8])> {
        (1..=self.rows(MANIFEST_RESOURCE))
            .filter(|&r| self.get(MANIFEST_RESOURCE, r, 3) == 0)
            .map(|r| {
                let d = self.rva(self.resources + self.get(MANIFEST_RESOURCE, r, 0));
                (self.str(MANIFEST_RESOURCE, r, 2), &d[4..4 + u32_at(d, 0) as usize])
            })
            .collect()
    }
}

/// Reads a blob from front to back.
pub struct Reader<'a> {
    pub d: &'a [u8],
    pub at: usize,
}
impl<'a> Reader<'a> {
    pub fn new(d: &'a [u8]) -> Self {
        Reader { d, at: 0 }
    }
    pub fn done(&self) -> bool {
        self.at >= self.d.len()
    }
    pub fn left(&self) -> usize {
        self.d.len() - self.at
    }
    pub fn u8(&mut self) -> u8 {
        self.at += 1;
        self.d[self.at - 1]
    }
    pub fn peek(&self) -> u8 {
        self.d[self.at]
    }
    pub fn u16(&mut self) -> u32 {
        self.at += 2;
        u16_at(self.d, self.at - 2)
    }
    pub fn u32(&mut self) -> u32 {
        self.at += 4;
        u32_at(self.d, self.at - 4)
    }
    pub fn u64(&mut self) -> u64 {
        let a = self.u32() as u64;
        a | (self.u32() as u64) << 32
    }
    /// A number that takes one, two or four bytes.
    pub fn compressed(&mut self) -> u32 {
        let a = self.u8() as u32;
        if a & 0x80 == 0 {
            a
        } else if a & 0x40 == 0 {
            (a & 0x3f) << 8 | self.u8() as u32
        } else {
            (a & 0x1f) << 24 | (self.u8() as u32) << 16 | (self.u8() as u32) << 8 | self.u8() as u32
        }
    }
    /// The same for a number with a sign, which is in the lowest bit.
    pub fn signed(&mut self) -> i32 {
        let first = self.peek();
        let v = self.compressed();
        let bits = if first & 0x80 == 0 { 6 } else if first & 0x40 == 0 { 13 } else { 28 };
        if v & 1 == 0 { (v >> 1) as i32 } else { (v >> 1) as i32 - (1 << bits) }
    }
    /// A text as attributes have it: none for null.
    pub fn text(&mut self) -> Option<&'a str> {
        if self.peek() == 0xff {
            self.at += 1;
            return None;
        }
        let n = self.compressed() as usize;
        self.at += n;
        Some(std::str::from_utf8(&self.d[self.at - n..self.at]).unwrap())
    }
}

/// The hash that .NET makes the short form of an assembly's key with.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend((data.len() as u64 * 8).to_be_bytes());
    for c in m.chunks(64) {
        let mut w: Vec<u32> = c.chunks(4).map(|b| u32::from_be_bytes(b.try_into().unwrap())).collect();
        for i in 16..80 {
            w.push((w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1));
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, x) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => ((b & c) | (!b & d), 0x5a827999),
                1 => (b ^ c ^ d, 0x6ed9eba1),
                2 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdcu32),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*x);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut r = [0; 20];
    h.iter().enumerate().for_each(|(i, x)| r[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes()));
    r
}
