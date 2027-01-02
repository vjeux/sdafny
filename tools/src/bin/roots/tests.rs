//! The mistakes that this has to find, each with the same code without the mistake. `// wrong` says in which lines something has to be found.

use super::check;
use std::collections::BTreeSet;

/// As much of the runtime as the examples need.
const RUNTIME: &str = r#"
namespace sdafny
pub struct Object { pub r: u32 }
pub struct Ex { pub v: u64 }
pub struct Th { pub sp: u32, pub count: u32 }
pub struct VM { pub mem: Words }
pub fn VM.ld(vm: VM, a: u32) -> u32 { let m: [std.sync.Atomic<u32>] = vm.mem.view_of(); m[a].load(std.sync.Ordering.Relaxed) }
pub fn VM.st(vm: VM, a: u32, v: u32) { let m: [std.sync.Atomic<u32>] = vm.mem.view_of(); m[a].store(v, std.sync.Ordering.Relaxed) }
pub fn VM.getL(vm: VM, o: u32, k: u32) -> u32 { let m: [std.sync.Atomic<u32>] = vm.mem.view_of(); m[o.to_u64() + (k >> 2).to_u64()].load(std.sync.Ordering.Relaxed) }
pub fn VM.getU(vm: VM, o: u32, k: u32) -> u32 { let m: [std.sync.Atomic<u32>] = vm.mem.view_of(); m[o.to_u64() + (k >> 2).to_u64()].load(std.sync.Ordering.Relaxed) }
pub fn VM.putU(vm: VM, o: u32, k: u32, v: u32) { let m: [std.sync.Atomic<u32>] = vm.mem.view_of(); m[o.to_u64() + (k >> 2).to_u64()].store(v, std.sync.Ordering.Relaxed) }
pub fn VM.root(vm: VM, a: u32, r: u32) { let m: [std.sync.Atomic<u32>] = vm.mem.view_of(); m[a].store(r, std.sync.Ordering.Relaxed) }
pub fn Th.collectFor(mut th: Th, n: u32, vm: VM) needs { Os } { th.count += 1 }
pub fn Th.poll(mut th: Th, vm: VM) needs { Os } { if vm.ld(4096) != 0 { th.collectFor(0, vm) } }
pub fn Th.enter(mut th: Th, n: u32, vm: VM) -> u32 needs { Os } { let f = th.sp; th.sp = f + n; f }
pub fn leave<T: std.Copy>(v: T, sf: u32, mut th: Th) -> T { th.sp = sf; v }
pub fn alloc(cls: u32, n: u32, vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } { if n > 100 { th.collectFor(n, vm) }; let p = th.count; p }
pub fn VM.hold(vm: VM, e: Ex, at: u32, mut th: Th) -> Ex needs { Os } { let r: u32 = e.v.to_u32(); if r < 9 { try { r = make(vm, mut th)?.r } catch { _ => { r = 0 } } }; vm.st(at, r); Ex { v: r.to_u64() } }
pub fn make(vm: VM, mut th: Th) -> Object needs { Os } fails { Ex } { Object { r: alloc(7, 4, vm, mut th)? } }
pub fn change(mut o: Object, vm: VM, mut th: Th) needs { Os } fails { Ex } { o = make(vm, mut th)? }
pub fn read(o: Object, vm: VM) -> u32 { vm.getL(o.r, 8) }
pub struct Loc { pub o: u32, pub k: i32 }
pub fn Loc.by(a: Loc, n: i32) -> Loc { Loc { o: a.o, k: a.k + n } }
pub fn Loc.ptr(a: Loc) -> u64 { (a.o.to_u64() << 2) + a.k.to_u64() }
pub fn locOf(p: u64) -> Loc { Loc { o: (p >> 2).to_u32(), k: 0 } }
pub fn word(a: Loc, vm: VM) -> u32 { vm.getL(a.o, 8) }
pub fn room(n: u64, at: u32, vm: VM, mut th: Th) -> u64 needs { Os } fails { Ex } { let r = alloc(7, 9, vm, mut th)?; vm.st(at, r); r.to_u64() << 2 }
"#;

fn is(code: &str) {
    let f = check(vec![("runtime.blood".into(), RUNTIME.into()), ("code.blood".into(), code.into())]);
    assert!(f.bad.is_empty(), "{:?}", f.bad);
    assert!(f.unknown().is_empty(), "{:?}", f.unknown());
    let wrong: BTreeSet<String> = code.lines().enumerate().filter(|l| l.1.contains("// wrong")).map(|l| format!("code.blood:{}", l.0 + 1)).collect();
    let found: BTreeSet<String> = f.places().iter().map(|p| p.split(": ").next().unwrap().to_string()).collect();
    assert_eq!(found, wrong, "{:#?}", f.places());
}

#[test]
fn a_new_object() {
    is("
fn kept(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let a = make(vm, mut th)?
    vm.root(sf, a.r)
    let b = make(vm, mut th)?
    leave(read(a, vm) + read(b, vm), sf, mut th)
}
fn forgotten(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let a = make(vm, mut th)?
    let b = make(vm, mut th)?
    read(a, vm) + read(b, vm) // wrong
}");
}
/// The first mistake that the translator had: two arguments with one place in the frame.
#[test]
fn a_place_for_two() {
    is("
fn both(a: Object, b: Object, vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    vm.root(sf, a.r)
    vm.root(sf, b.r)
    th.poll(vm)
    leave(read(a, vm) + read(b, vm), sf, mut th)
}
fn keeps(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let a = make(vm, mut th)?
    vm.root(sf, a.r)
    leave(both(a, Object { r: 0 }, vm, mut th)?, sf, mut th)
}
fn relies(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let a = make(vm, mut th)?
    both(a, Object { r: 0 }, vm, mut th)? // wrong
}");
}
/// The second: at the beginning of a loop, before the argument is in the frame.
#[test]
fn at_the_head_of_a_loop() {
    is("
fn all(a: Object, n: u32, vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let i: u32 = 0
    let sum: u32 = 0
    while i < n {
        th.poll(vm)
        vm.root(sf, a.r)
        sum += read(a, vm)
        i += 1
    }
    leave(sum, sf, mut th)
}
fn relies(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let a = make(vm, mut th)?
    all(a, 3, vm, mut th)? // wrong
}");
}
/// The third: a call gives a variable another object, and the frame still has the old one.
#[test]
fn changed_by_a_call() {
    is("
fn again(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let a = make(vm, mut th)?
    vm.root(sf, a.r)
    change(mut a, vm, mut th)?
    vm.root(sf, a.r)
    th.poll(vm)
    leave(read(a, vm), sf, mut th)
}
fn forgotten(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let a = make(vm, mut th)?
    vm.root(sf, a.r)
    change(mut a, vm, mut th)?
    th.poll(vm)
    leave(read(a, vm), sf, mut th) // wrong
}");
}
/// The fourth: the same, and then the call fails.
#[test]
fn changed_by_a_call_that_fails() {
    is("
fn again(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(4, vm)
    let a = make(vm, mut th)?
    vm.root(sf, a.r)
    try {
        change(mut a, vm, mut th)?
        vm.root(sf, a.r)
    } catch { e => {
        vm.root(sf, a.r)
        let x = vm.hold(e, sf + 1, mut th)
        return leave(read(a, vm), sf, mut th)
    } }
    leave(read(a, vm), sf, mut th)
}
fn forgotten(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(4, vm)
    let a = make(vm, mut th)?
    vm.root(sf, a.r)
    try {
        change(mut a, vm, mut th)?
        vm.root(sf, a.r)
    } catch { e => {
        let x = vm.hold(e, sf + 1, mut th)
        return leave(read(a, vm), sf, mut th) // wrong
    } }
    leave(read(a, vm), sf, mut th)
}");
}
/// The translator leaves loops with a number that says where to go on.
#[test]
fn ways_that_do_not_exist() {
    is("
fn asks(n: u32, vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let go: u32 = 0
    let a = make(vm, mut th)?
    vm.root(sf, a.r)
    while true {
        if n > 3 {
            vm.root(sf, 0)
            th.poll(vm)
            go = 7
            break
        }
        break
    }
    if go == 7 { return leave(0, sf, mut th) }
    leave(read(a, vm), sf, mut th)
}
fn does_not_ask(n: u32, vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let go: u32 = 0
    let a = make(vm, mut th)?
    vm.root(sf, a.r)
    while true {
        if n > 3 {
            vm.root(sf, 0)
            th.poll(vm)
            go = 7
            break
        }
        break
    }
    leave(read(a, vm), sf, mut th) // wrong
}");
}
#[test]
fn in_a_list() {
    is("
fn list(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let l: Vec<u32> = Vec.new()
    l.push(make(vm, mut th)?.r)
    l.push(make(vm, mut th)?.r)
    read(Object { r: l[0] }, vm) // wrong
}
fn numbers(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let l: Vec<u32> = Vec.new()
    l.push(make(vm, mut th)?.r)
    let m: Vec<u32> = Vec.new()
    m.push(7)
    th.poll(vm)
    m[0]
}");
}
/// A word that was read before a collection and goes into an object: it can be the place of another object.
#[test]
fn a_word_without_a_type() {
    is("
fn a_word(o: Object, vm: VM, mut th: Th) needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    vm.root(sf, o.r)
    let x = vm.ld(o.r + 2)
    th.poll(vm)
    vm.st(o.r + 3, x) // wrong
    leave((), sf, mut th)
}
fn a_number(o: Object, vm: VM, mut th: Th) needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    vm.root(sf, o.r)
    let x = vm.getU(o.r, 8)
    th.poll(vm)
    vm.putU(o.r, 12, x)
    leave((), sf, mut th)
}");
}
/// The distance between two pointers is still true after a collection. The pointers are not.
#[test]
fn a_distance() {
    is("
fn half(a: u64, b: u64) -> u64 { (b - a) / 2 }
fn far(o: Object, vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    vm.root(sf, o.r)
    let from = make(vm, mut th)?.r.to_u64()
    let to = from + 8
    let n = to - from
    let h = half(from, to)
    th.poll(vm)
    let x = vm.ld(o.r + n.to_u32() + h.to_u32())
    leave(x + vm.ld(to.to_u32()), sf, mut th) // wrong
}");
}
/// Where an object was, another one can be now.
#[test]
fn a_comparison() {
    is("
fn same(o: Object, vm: VM, mut th: Th) -> bool needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    vm.root(sf, o.r)
    let a = make(vm, mut th)?
    th.poll(vm)
    let is = a.r == o.r // wrong
    leave(is, sf, mut th)
}");
}
#[test]
fn what_comes_back() {
    is("
fn late(vm: VM, mut th: Th) -> Object needs { Os } fails { Ex } {
    let a = make(vm, mut th)?
    th.poll(vm)
    a // wrong
}
fn in_time(vm: VM, mut th: Th) -> Object needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let a = make(vm, mut th)?
    vm.root(sf, a.r)
    th.poll(vm)
    leave(a, sf, mut th)
}");
}
/// Bytes as a text, and one of two values: once, the program could not read a file with either.
#[test]
fn bytes_and_pairs() {
    is("
pub const WORDS: [u8; 4] = b\"a\\x22b\"
fn two(n: u32) -> (u32, u32) { (n, n + 1) }
fn forgotten(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let a = make(vm, mut th)?
    let n = if two(1).0 > 1 { two(1).1 } else { 0 }
    let b = make(vm, mut th)?
    read(a, vm) + read(b, vm) + n // wrong
}");
}
/// A struct with objects in it, from a method right into a box.
#[test]
fn a_struct_into_a_box() {
    is("
pub struct Pair { pub a: Object, pub n: u32 }
fn pair(vm: VM, mut th: Th) -> Pair needs { Os } fails { Ex } { Pair { a: make(vm, mut th)?, n: 1 } }
fn Pair.box(v: Pair, vm: VM, mut th: Th) -> Object needs { Os } fails { Ex } { let r = alloc(8, 4, vm, mut th)?; vm.st(r + 2, v.a.r); Object { r: r } }
fn Pair.keep_box(v: Pair, vm: VM, mut th: Th) -> Object needs { Os } fails { Ex } { let sf = th.enter(2, vm); vm.root(sf + 0, v.a.r); leave(Pair.box(v, vm, mut th)?, sf, mut th) }
fn kept(vm: VM, mut th: Th) -> Object needs { Os } fails { Ex } { Pair.keep_box(pair(vm, mut th)?, vm, mut th)? }
fn forgotten(vm: VM, mut th: Th) -> Object needs { Os } fails { Ex } { Pair.box(pair(vm, mut th)?, vm, mut th)? } // wrong
}".trim_end_matches('}'));
}
/// An address that somebody has worked out as a number leads to a place in an object, and nobody knows where that object begins. So the collector does not find it through such an address, also if it lies in a frame: a slice of a text lost its text that way.
#[test]
fn an_address_from_a_number() {
    is("
fn moved(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let a = Loc { o: make(vm, mut th)?.r, k: 0 }
    vm.root(sf, a.o)
    let b = a.by(8)
    vm.root(sf, b.o)
    th.poll(vm)
    leave(word(b, vm), sf, mut th)
}
fn calculated(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let a = Loc { o: make(vm, mut th)?.r, k: 0 }
    vm.root(sf, a.o)
    let b = locOf(a.ptr() + 8)
    vm.root(sf, b.o)
    th.poll(vm)
    leave(word(b, vm), sf, mut th) // wrong
}
fn with_its_object(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(4, vm)
    let a = Loc { o: make(vm, mut th)?.r, k: 0 }
    vm.root(sf, a.o)
    let b = locOf(a.ptr() + 8)
    vm.root(sf + 1, b.o)
    th.poll(vm)
    leave(word(b, vm) + word(a, vm), sf, mut th)
}");
}
/// What `stackalloc` gives stays in its own place of the frame until the function ends.
#[test]
fn memory_of_a_frame() {
    is("
fn twice(vm: VM, mut th: Th) -> u32 needs { Os } fails { Ex } {
    let sf = th.enter(2, vm)
    let p = room(64, sf + 1, vm, mut th)?
    let a = locOf(p + 8)
    vm.root(sf, a.o)
    th.poll(vm)
    leave(word(a, vm), sf, mut th)
}");
}
