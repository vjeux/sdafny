trait T { }
datatype D extends T = D
class K extends T { }
trait R extends object, T { }
method M(a: T, d: D, k: K, r: R) { var x := d == a; x := k == a; x := r == a; x := a == d; }
