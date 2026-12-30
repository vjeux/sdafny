method M(x: int := 1, y: int) { M();
  M(y := 1);
  }
method N() { var d := D(1, 2);
  var e := D(1, y := 2);
  var f := D(y := 1);
  }
method O() { var c := new C(true);
  var d := new C();
  var f := new C(x := 1);
  }
