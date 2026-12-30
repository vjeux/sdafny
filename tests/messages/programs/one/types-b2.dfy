class C<T> { }
datatype D<T> = D(t: T)
type S<T(==)> = seq<T>
type U(00)
method M(b: C<int, int>) { }
method M2(c: D<int>, d: Zed) { }
method M3(e: C<Zed>, g: set<int -> int>, h: S<int -> int>) { }
method M4(a: C, i: map<C<int>, D>, j: array<U>) { var x: C<int> := a; }
method M5() { var y := new C; var z := new C<int, int>; var w := new int; var v := new D<int>; }
method M6() { var u := new array<int>[3]; var t := new U[3]; var s: set<iset<int>>; }
