method M<A>() { var flip: (A, A) -> (A, A) := (x, y) => (y, x); assert flip((1, 2)) == (2, 1); }
method N<A>(f: (A, A) -> A, a: A) { var x := f(a); var y := f(a, a, a); }
