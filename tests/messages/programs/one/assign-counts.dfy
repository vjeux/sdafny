class C { constructor () { } method Init() { } }
method M() returns (r: int) { r := 1; }
method T() returns (a: int, b: int) { a, b := 1, 2; }
method N() {
  var a, b, c := 1, 2, 3;
  a, b := 1;
  a, b := M(), 3;
  a, b := 3, M();
  var d, e: C;
  d, e := new C();
  d, e := new C(), new C();
  a := 1, 2;
  a, b, c := T();
}
