//! The form that the translator works on: a method as blocks of simple statements, with variables in the place of .NET's stack.

use crate::il::{Bin, Clause, Cmp};
use crate::types::*;
use std::fmt;

/// The number of a variable.
pub type V = u32;

#[derive(Clone, Debug, PartialEq)]
pub enum VKind {
    /// An argument: which one.
    Param(u32),
    /// An argument that the caller lends: what is written to it arrives there.
    Lent(u32),
    Local(u32),
    Temp,
}
#[derive(Clone, Debug)]
pub struct Var {
    pub ty: Ty,
    pub kind: VKind,
    pub name: String,
    /// It lies in the frame of the method, because somebody needs its address.
    pub framed: bool,
    pub pinned: bool,
}

/// Something that has a value already, so it does not matter when it is read.
#[derive(Clone, Debug, PartialEq)]
pub enum Opd {
    Var(V),
    /// A number, by its bits. Smaller ones than 64 bits are extended as their type says.
    Num(Prim, u64),
    Null,
    /// The number of a text.
    Text(u32),
    /// The value that has only zeros.
    Zero(Ty),
}

/// A field on the way to a place.
#[derive(Clone, Copy, PartialEq)]
pub struct Step(pub Ty, pub &'static FDef);
impl Step {
    pub fn ty(self) -> Ty {
        self.1.ty().with(self.0.args(), &[])
    }
}
impl fmt::Debug for Step {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, ".{}", self.1.name)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Base {
    /// A variable. The steps are fields of a struct.
    Var(V),
    /// An object, which is not null. The first step is a field of its class.
    Obj(Opd),
    /// The first step is a static field.
    Static,
    /// What an address leads to, and its type.
    Loc(Opd, Ty),
    /// The same for a plain pointer, and for one that need not be a multiple of the size.
    Ptr(Opd, Ty),
    Odd(Opd, Ty),
}
/// Somewhere that a value can be.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub base: Base,
    pub path: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Val(Opd),
    /// A variable or a part of it that the method may change.
    Lend(V, Vec<Step>),
}

/// A call: the method, which of its arguments are lent, and whether the class of the object says what runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub m: Meth,
    pub lent: u64,
    pub by_class: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Copy,
    Bin(Bin, Prim),
    /// The same, with an exception if the result does not fit.
    Exact(Bin, Prim),
    Neg(Prim),
    Not(Prim),
    /// The other truth value.
    Flip,
    Cmp(Cmp, Prim),
    /// Of numbers with a point: also true if one of them is no number.
    CmpOr(Cmp, Prim),
    /// Whether two references, or two addresses, are the same.
    Same(bool),
    SameLoc(bool),
    Conv(Prim, Prim),
    ConvExact(Prim, Prim),
    /// The same bits as another type.
    Bits(Prim, Prim),
    Finite,
    Load(Place, bool),
    Store(Place, bool),
    Addr(Place),
    /// A field that is a function of the runtime, for an address as a number.
    Peek(Step),
    /// The address as a number, and back.
    PtrOf,
    LocOf,
    /// Moves an address by a number of bytes.
    Shift,
    /// How many bytes lie between two addresses.
    Between,
    /// The object, or an exception if it is null.
    There,
    Len,
    Elem(Ty),
    SetElem(Ty),
    ElemAddr(Ty),
    /// Whether an array of references can hold an object, and whether it was made for exactly this class. Both are exceptions if not.
    Holds,
    Exactly(Ty),
    /// The address of the first element, without a look at how many there are.
    First(Ty),
    /// A new object without anything in it, and one whose constructor has run.
    Alloc(Ty),
    New(Meth),
    NewArr(Ty),
    /// An array with several dimensions, and its elements.
    NewMulti(Ty),
    MultiAddr(Ty),
    Box(Ty),
    /// The address of the value in a box, and the value itself.
    Unbox(Ty),
    Open(Ty),
    /// The object if it is of that type, and otherwise an exception, or null.
    Cast(Ty),
    Is(Ty),
    /// Whether it is, for the condition of a branch.
    IsA(Ty),
    /// The Type object of a type, and that of the class of an object.
    TypeOf(Ty),
    ClassOf,
    /// A delegate for a method: its type, the method, whether the object says which one runs.
    Delegate(Ty, Meth, bool),
    Call(Call),
    Invoke(Meth),
    /// A function of the runtime that stands for a call in this method alone, and what was called.
    Extra(&'static crate::natives::Native, Meth),
    /// The initializer of a class has to have run.
    Start(Ty),
    /// Copies data of the program into an array, or answers where they are.
    Fill(&'static FDef),
    Data(&'static FDef),
    /// The object for the assembly of a module, by its name.
    Assembly(&'static str),
    /// The number that the system gets for a method which it can call: see `runtime/net/callbacks.blood`.
    Callback(Meth),
    /// Memory that is there until the method ends.
    Room,
    CopyBytes,
    FillBytes,
    /// Keeps an object alive up to here.
    Keep,
    /// Looks whether the collector waits for this thread: see `polls.rs`.
    Poll,
}

#[derive(Clone, Debug)]
pub struct Stm {
    pub dst: Option<V>,
    pub op: Op,
    pub args: Vec<Arg>,
    /// The instruction that it comes from.
    pub at: u32,
}

#[derive(Clone, Debug)]
pub enum End {
    Goto(usize),
    /// A truth value, and where to go if it is true or false.
    If(Opd, usize, usize),
    Switch(Opd, Vec<usize>, usize),
    Ret(Option<Opd>),
    Throw(Opd),
    /// Throws again what the catch clause got.
    Again,
    /// Leaves a `try` or its handler.
    Leave(usize),
    /// The end of a `finally`.
    Done,
    /// The end of a filter, and whether its handler shall run.
    Filtered(Opd),
    /// An exception of the runtime.
    Fail(&'static str),
    None,
}

#[derive(Clone, Debug)]
pub struct Block {
    /// Where it begins in the original code.
    pub at: u32,
    pub stms: Vec<Stm>,
    pub end: End,
    /// The innermost `try` or handler that it is in.
    pub region: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// The method itself.
    Whole,
    /// The code that is watched, and the handlers in their order.
    Try(Vec<usize>),
    Catch(Ty, V),
    /// The filter, whose blocks are a region of their own, comes before the handler.
    Filter(V, usize),
    When,
    Finally,
    Fault,
}
#[derive(Clone, Debug)]
pub struct Region {
    pub part: Part,
    pub parent: usize,
    pub entry: usize,
}

/// A method in this form.
#[derive(Clone, Debug)]
pub struct Unit {
    pub m: Meth,
    pub lent: u64,
    pub vars: Vec<Var>,
    pub blocks: Vec<Block>,
    pub regions: Vec<Region>,
    pub params: Vec<V>,
}

impl End {
    pub fn next(&self) -> Vec<usize> {
        match self {
            End::Goto(b) | End::Leave(b) => vec![*b],
            End::If(_, a, b) => vec![*a, *b],
            End::Switch(_, v, d) => v.iter().copied().chain([*d]).collect(),
            _ => vec![],
        }
    }
    pub fn redirect(&mut self, f: &dyn Fn(usize) -> usize) {
        match self {
            End::Goto(b) | End::Leave(b) => *b = f(*b),
            End::If(_, a, b) => {
                *a = f(*a);
                *b = f(*b);
            }
            End::Switch(_, v, d) => {
                v.iter_mut().for_each(|b| *b = f(*b));
                *d = f(*d);
            }
            _ => {}
        }
    }
}

impl From<Clause> for Part {
    fn from(c: Clause) -> Part {
        match c {
            Clause::Finally => Part::Finally,
            Clause::Fault => Part::Fault,
            _ => unreachable!(),
        }
    }
}
