class C { var x: int }
method M(c: C) modifies 3 { }
method M2(c: C) modifies {3} { }
method M3(c: C) modifies [c], {c}, multiset{c}, map[c := 1] { }
function F(c: C): int reads 3, true { 1 }
function F2(f: int -> int, g: int -> set<object>, h: int -> object): int reads f, g, h { 1 }
method M4(c: C) { assert unchanged(3); assert unchanged(c`x); assert unchanged({1}); modify 3; assert fresh(3); assert fresh({1}); assert allocated(3); }
