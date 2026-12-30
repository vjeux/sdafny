module A { class C { method M() decreases 3 { } static method N() { } ghost method O() { } method P() { } method Q(a: int, ghost b: int) { } method R(a: int) } }
module B refines A { class C ... { method M() decreases 2 method N() method O() ghost method P() method Q(ghost a: int, b: int) method R(a: int, b: int) } }
