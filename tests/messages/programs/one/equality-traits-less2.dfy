trait T { }
trait R extends object { }
datatype D extends T = D
method M(a: T, b: T, r: R, d: D) { var x := a == b;
  x := r == r;
  var q := [a];
  }
