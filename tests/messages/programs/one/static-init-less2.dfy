class C { constructor () { } static method S() { } method R() returns (x: int) { x := 1;
  } method I() { } }
class D { static method S() { } method R() returns (x: int) { x := 1;
  } method I() { } function F(): int { 1 } }
method M() { var c := new C.S();
  var f := new D.I();
  var i := new C.I();
  }
