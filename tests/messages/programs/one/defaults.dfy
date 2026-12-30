function F(x: int := true, y: bool := x, z: int := z): int { x }
method M(x: int := 1, y: int) { M(); M(1); M(1, 2, 3); M(y := 1); M(z := 1); M(y := true); }
datatype D = D(x: int := 'a', nameonly y: int)
method N() { var d := D(1, 2); var e := D(1, y := 2); var f := D(y := 1); }
class C { constructor (x: int := true) { } }
method O() { var c := new C(true); var d := new C(); var e := new C(1, 2); var f := new C(x := 1); }
