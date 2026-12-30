class C { var x: int const y: int constructor () { x := y;
  new;
  this.y := 3;
  } constructor A() { new;
  } constructor B() { var z := this;
  F();
  new;
  F();
  } constructor D(c: C) { c.x := 1;
  print this.x;
  if true { new;
  } } constructor E() { this();
  } }
class D { constructor () { } constructor () { } var x: int method M() { D();
  } }
method M() { var c := new C;
  var d := new C.Z();
  var e := new C.A(1);
  c.A();
  C();
  var f: C := new D();
  }
