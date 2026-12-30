class C<T> { }
datatype D<T> = D(t: T)
type S<T(==)> = seq<T>
type U(00)
method M(a: C, b: C<int, int>, c: D<int>, d: Zed, e: C<Zed>, f: int<int>, g: set<int -> int>, h: S<int -> int>, i: map<C<int>, D>, j: array<U>, k: object<int>) { var x: C<int> := a; var y := new C; var z := new C<int, int>; var w := new int; var v := new D<int>; var u := new array<int>[3]; var t := new U[3]; var s: set<iset<int>>; var r: C<int>?; }
newtype N = int
newtype N2 = seq<int>
newtype N3 = x: bool | x
newtype N4 = x: N | x > 0 witness true
type S2 = x: int | 3
type S3 = x: int | x witness 'a'
type S4 = S4
type S5 = S6 type S6 = seq<S5>
