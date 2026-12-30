class C { var x: int static const c := 3 }
const k := 1
method M(c: C) { var a := c.x<int>; var b := C.c<int>; var d := k<int>; var e := a<int>; }
function F(c: C): int reads c { c.x<int> }
function G(c: C): int reads c { c.x<int>() }
