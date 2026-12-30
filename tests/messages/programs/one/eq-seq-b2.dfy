trait T { }
datatype D extends T = D
method M(p: seq<T>, q: seq<D>) { var x := q == p; x := p == q; x := q != p; }
