//! The instructions of a method: ECMA-335, part III.

use crate::meta::Reader;
use crate::types::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    Shl,
    Shr,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}
impl Cmp {
    pub fn not(self) -> Cmp {
        match self {
            Cmp::Eq => Cmp::Ne,
            Cmp::Ne => Cmp::Eq,
            Cmp::Lt => Cmp::Ge,
            Cmp::Ge => Cmp::Lt,
            Cmp::Gt => Cmp::Le,
            Cmp::Le => Cmp::Gt,
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Cmp::Eq => "==",
            Cmp::Ne => "!=",
            Cmp::Lt => "<",
            Cmp::Le => "<=",
            Cmp::Gt => ">",
            Cmp::Ge => ">=",
        }
    }
}

/// An instruction. Short and long forms are the same here; places in the code are numbers of bytes.
#[derive(Clone, PartialEq, Debug)]
pub enum Il {
    Nop,
    Arg(u32),
    ArgAddr(u32),
    SetArg(u32),
    Loc(u32),
    LocAddr(u32),
    SetLoc(u32),
    Null,
    I4(i32),
    I8(i64),
    R4(u32),
    R8(u64),
    Dup,
    Pop,
    Call(u32),
    CallVirt(u32),
    CallPtr(u32),
    New(u32),
    Ret,
    Jump(u32),
    /// Jumps if the value is, or is not, zero or null.
    JumpIf(bool, u32),
    JumpCmp(Cmp, bool, u32),
    Switch(Vec<u32>),
    /// Through an address: the type that is there, or none for a reference.
    Load(Option<Prim>),
    Store(Option<Prim>),
    LoadObj(u32),
    StoreObj(u32),
    CopyObj(u32),
    InitObj(u32),
    /// An operation, without sign, and with a look whether the result fits.
    Bin(Bin, bool, bool),
    Neg,
    Not,
    Cmp(Cmp, bool),
    /// To which type; whether it has to fit; whether what is there has no sign.
    Conv(Prim, bool, bool),
    /// To a number with a point, from one without a sign.
    ConvReal,
    Str(u32),
    Cast(u32),
    IsInst(u32),
    Box(u32),
    Unbox(u32),
    UnboxAny(u32),
    Throw,
    Rethrow,
    Field(u32),
    FieldAddr(u32),
    SetField(u32),
    Static(u32),
    StaticAddr(u32),
    SetStatic(u32),
    NewArr(u32),
    Len,
    ElemAddr(u32),
    Elem(Option<Prim>),
    SetElem(Option<Prim>),
    ElemOf(u32),
    SetElemOf(u32),
    Token(u32),
    Func(u32),
    VirtFunc(u32),
    SizeOf(u32),
    LocAlloc,
    CopyBlock,
    InitBlock,
    Finite,
    EndFinally,
    EndFilter,
    Leave(u32),
    // Words before an instruction.
    Volatile,
    Constrained(u32),
    Prefix,
    /// The next instruction takes the address of an element only to read it, so the array need not have been made for exactly that class.
    ReadOnly,
    /// One that no program here should have.
    Other(&'static str),
}

pub struct Ins {
    pub at: u32,
    pub op: Il,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clause {
    Catch(u32),
    Filter(u32),
    Finally,
    Fault,
}
/// A `try` and what handles it. Ranges are from and to.
#[derive(Clone, Copy, Debug)]
pub struct Handler {
    pub what: Clause,
    pub body: (u32, u32),
    pub code: (u32, u32),
}

pub struct Body {
    pub code: Vec<Ins>,
    pub size: u32,
    pub locals: Vec<(Ty, bool)>,
    pub handlers: Vec<Handler>,
}

pub fn body(m: &MDef) -> Option<Body> {
    if m.rva == 0 {
        return None;
    }
    let mut r = Reader::new(m.module.m.rva(m.rva));
    let first = r.peek();
    let (size, locals, more) = if first & 3 == 2 {
        r.u8();
        (first as u32 >> 2, 0, false)
    } else {
        let flags = r.u16();
        r.u16();
        let size = r.u32();
        (size, r.u32(), flags & 8 != 0)
    };
    // Some of .NET's own tests have methods of several megabytes. Nobody writes such a one, and compilers need hours for it.
    const LONG: u32 = 150_000;
    if size > LONG {
        crate::natives::note_missing(&format!("a method with {size} bytes of code"));
        return None;
    }
    let start = r.at;
    let mut c = Reader::new(&r.d[start..start + size as usize]);
    let mut code = vec![];
    while !c.done() {
        let at = c.at as u32;
        code.push(Ins { at, op: read(&mut c) });
    }
    let mut handlers = vec![];
    let mut at = (start + size as usize + 3) & !3;
    let mut go_on = more;
    while go_on {
        let mut s = Reader { d: r.d, at };
        let kind = s.u8();
        go_on = kind & 0x80 != 0;
        let fat = kind & 0x40 != 0;
        let n = if fat { s.u8() as u32 | (s.u8() as u32) << 8 | (s.u8() as u32) << 16 } else { let n = s.u8() as u32; s.u16(); n };
        assert_eq!(kind & 0x3f, 1);
        for _ in 0..if fat { (n - 4) / 24 } else { (n - 4) / 12 } {
            let (flags, a, al, b, bl) = if fat { (s.u32(), s.u32(), s.u32(), s.u32(), s.u32()) } else { (s.u16(), s.u16(), s.u8() as u32, s.u16(), s.u8() as u32) };
            let x = s.u32();
            let what = match flags {
                0 => Clause::Catch(x),
                1 => Clause::Filter(x),
                2 => Clause::Finally,
                4 => Clause::Fault,
                _ => panic!("a handler of the kind {flags}"),
            };
            handlers.push(Handler { what, body: (a, a + al), code: (b, b + bl) });
        }
        at = (at + n as usize + 3) & !3;
    }
    Some(Body { code, size, locals: m.module.locals(locals), handlers })
}

fn read(r: &mut Reader) -> Il {
    use Il::*;
    use Prim as P;
    let short = |r: &mut Reader| {
        let d = r.u8() as i8 as i32;
        (r.at as i32 + d) as u32
    };
    let long = |r: &mut Reader| {
        let d = r.u32() as i32;
        (r.at as i32 + d) as u32
    };
    let jump = |r: &mut Reader, k: u8, s: bool| {
        let t = if s { short(r) } else { long(r) };
        match k {
            0 => Jump(t),
            1 => JumpIf(false, t),
            2 => JumpIf(true, t),
            3 => JumpCmp(self::Cmp::Eq, false, t),
            4 => JumpCmp(self::Cmp::Ge, false, t),
            5 => JumpCmp(self::Cmp::Gt, false, t),
            6 => JumpCmp(self::Cmp::Le, false, t),
            7 => JumpCmp(self::Cmp::Lt, false, t),
            8 => JumpCmp(self::Cmp::Ne, true, t),
            9 => JumpCmp(self::Cmp::Ge, true, t),
            10 => JumpCmp(self::Cmp::Gt, true, t),
            11 => JumpCmp(self::Cmp::Le, true, t),
            _ => JumpCmp(self::Cmp::Lt, true, t),
        }
    };
    match r.u8() {
        0 | 1 => Nop,
        k @ 2..=5 => Arg(k as u32 - 2),
        k @ 6..=9 => Loc(k as u32 - 6),
        k @ 0xa..=0xd => SetLoc(k as u32 - 0xa),
        0xe => Arg(r.u8() as u32),
        0xf => ArgAddr(r.u8() as u32),
        0x10 => SetArg(r.u8() as u32),
        0x11 => Loc(r.u8() as u32),
        0x12 => LocAddr(r.u8() as u32),
        0x13 => SetLoc(r.u8() as u32),
        0x14 => Null,
        k @ 0x15..=0x1e => I4(k as i32 - 0x16),
        0x1f => I4(r.u8() as i8 as i32),
        0x20 => I4(r.u32() as i32),
        0x21 => I8(r.u64() as i64),
        0x22 => R4(r.u32()),
        0x23 => R8(r.u64()),
        0x25 => Dup,
        0x26 => Pop,
        0x27 => Other("jmp"),
        0x28 => Call(r.u32()),
        0x29 => CallPtr(r.u32()),
        0x2a => Ret,
        k @ 0x2b..=0x37 => jump(r, k - 0x2b, true),
        k @ 0x38..=0x44 => jump(r, k - 0x38, false),
        0x45 => {
            let n = r.u32();
            let d: Vec<i32> = (0..n).map(|_| r.u32() as i32).collect();
            Switch(d.iter().map(|d| (r.at as i32 + d) as u32).collect())
        }
        k @ 0x46..=0x4f => Load(Some([P::I1, P::U1, P::I2, P::U2, P::I4, P::U4, P::I8, P::I, P::R4, P::R8][k as usize - 0x46])),
        0x50 => Load(None),
        0x51 => Store(None),
        k @ 0x52..=0x57 => Store(Some([P::I1, P::I2, P::I4, P::I8, P::R4, P::R8][k as usize - 0x52])),
        k @ 0x58..=0x64 => {
            let (b, un) = [
                (self::Bin::Add, false),
                (self::Bin::Sub, false),
                (self::Bin::Mul, false),
                (self::Bin::Div, false),
                (self::Bin::Div, true),
                (self::Bin::Rem, false),
                (self::Bin::Rem, true),
                (self::Bin::And, false),
                (self::Bin::Or, false),
                (self::Bin::Xor, false),
                (self::Bin::Shl, false),
                (self::Bin::Shr, false),
                (self::Bin::Shr, true),
            ][k as usize - 0x58];
            Bin(b, un, false)
        }
        0x65 => Neg,
        0x66 => Not,
        k @ 0x67..=0x6e => Conv([P::I1, P::I2, P::I4, P::I8, P::R4, P::R8, P::U4, P::U8][k as usize - 0x67], false, false),
        0x6f => CallVirt(r.u32()),
        0x70 => CopyObj(r.u32()),
        0x71 => LoadObj(r.u32()),
        0x72 => Str(r.u32()),
        0x73 => New(r.u32()),
        0x74 => Cast(r.u32()),
        0x75 => IsInst(r.u32()),
        0x76 => ConvReal,
        0x79 => Unbox(r.u32()),
        0x7a => Throw,
        0x7b => Field(r.u32()),
        0x7c => FieldAddr(r.u32()),
        0x7d => SetField(r.u32()),
        0x7e => Static(r.u32()),
        0x7f => StaticAddr(r.u32()),
        0x80 => SetStatic(r.u32()),
        0x81 => StoreObj(r.u32()),
        k @ 0x82..=0x8b => Conv([P::I1, P::I2, P::I4, P::I8, P::U1, P::U2, P::U4, P::U8, P::I, P::U][k as usize - 0x82], true, true),
        0x8c => Box(r.u32()),
        0x8d => NewArr(r.u32()),
        0x8e => Len,
        0x8f => ElemAddr(r.u32()),
        k @ 0x90..=0x99 => Elem(Some([P::I1, P::U1, P::I2, P::U2, P::I4, P::U4, P::I8, P::I, P::R4, P::R8][k as usize - 0x90])),
        0x9a => Elem(None),
        k @ 0x9b..=0xa1 => SetElem(Some([P::I, P::I1, P::I2, P::I4, P::I8, P::R4, P::R8][k as usize - 0x9b])),
        0xa2 => SetElem(None),
        0xa3 => ElemOf(r.u32()),
        0xa4 => SetElemOf(r.u32()),
        0xa5 => UnboxAny(r.u32()),
        k @ 0xb3..=0xba => Conv([P::I1, P::U1, P::I2, P::U2, P::I4, P::U4, P::I8, P::U8][k as usize - 0xb3], true, false),
        0xc2 => { r.u32(); Other("refanyval") }
        0xc3 => Finite,
        0xc6 => { r.u32(); Other("mkrefany") }
        0xd0 => Token(r.u32()),
        0xd1 => Conv(P::U2, false, false),
        0xd2 => Conv(P::U1, false, false),
        0xd3 => Conv(P::I, false, false),
        0xd4 => Conv(P::I, true, false),
        0xd5 => Conv(P::U, true, false),
        k @ 0xd6..=0xdb => Bin([self::Bin::Add, self::Bin::Mul, self::Bin::Sub][(k as usize - 0xd6) / 2], k & 1 == 1, true),
        0xdc => EndFinally,
        0xdd => Leave(long(r)),
        0xde => Leave(short(r)),
        0xdf => Store(Some(P::I)),
        0xe0 => Conv(P::U, false, false),
        0xfe => match r.u8() {
            0 => Other("arglist"),
            1 => Cmp(self::Cmp::Eq, false),
            2 => Cmp(self::Cmp::Gt, false),
            3 => Cmp(self::Cmp::Gt, true),
            4 => Cmp(self::Cmp::Lt, false),
            5 => Cmp(self::Cmp::Lt, true),
            6 => Func(r.u32()),
            7 => VirtFunc(r.u32()),
            9 => Arg(r.u16()),
            0xa => ArgAddr(r.u16()),
            0xb => SetArg(r.u16()),
            0xc => Loc(r.u16()),
            0xd => LocAddr(r.u16()),
            0xe => SetLoc(r.u16()),
            0xf => LocAlloc,
            0x11 => EndFilter,
            0x12 | 0x19 => { r.u8(); Prefix }
            0x13 => Volatile,
            0x14 => Prefix,
            0x1e => ReadOnly,
            0x15 => InitObj(r.u32()),
            0x16 => Constrained(r.u32()),
            0x17 => CopyBlock,
            0x18 => InitBlock,
            0x1a => Rethrow,
            0x1c => SizeOf(r.u32()),
            0x1d => Other("refanytype"),
            k => panic!("the instruction fe {k:x}"),
        },
        k => panic!("the instruction {k:x}"),
    }
}
