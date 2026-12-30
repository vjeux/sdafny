datatype L = Nil | Cons(L)
method M(l: L) { var d := l < l; print d; print l > l; }
