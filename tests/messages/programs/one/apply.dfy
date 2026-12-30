method M(f: int -> int, i: int) { var a := f(1)(2); var b := i(1); var c := f(1, 2); var d := (if true then f else f)(1, 2); var e := (i + 1)(2); var g := [f][0](1, 2); var h := seq(3, f)(1); }
function R(f: (int, int) -> int, i: int): seq<int> { seq(3, f) }
function S(i: int): seq<int> { seq(3, i) }
function U(): set<int> { set x: int | x == 1 :: x(2) }
