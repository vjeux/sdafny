module A { module B { const c := 1 } class K { } }
class C<T> { }
method M() { var x := A.B;
  var y := A.B(1);
  var z := A(1);
  var w := C(1);
  var v := A.K(1);
  var u := C<int, int>;
  var t := C<int>.zz;
  var s := A.K;
  }
function F(): int { M();
  1 }
function G(): int { M() }
function H(): int { var x := M();
  1 }
