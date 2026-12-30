trait T { }
datatype D extends T = D
method M(a: T, d: D) { var x := a in [d]; x := a !in [d]; x := [a] <= [d]; x := [d] <= [a]; x := [a] < [d]; }
