trait T { }
trait R extends object { }
datatype D extends T = D
method M(a: T, b: T, r: R, d: D) { var x := a == b; x := r == r; x := a == (d as T); var s: set<T>; var q := [a]; x := a in q; x := q <= q; x := q == q; }
