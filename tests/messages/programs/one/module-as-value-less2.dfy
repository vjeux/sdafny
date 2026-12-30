module A { const c := 1 }
import A
method M() { var x := A;
  var y := A(1);
  var z := M(1);
  var w := (int)(1);
  A.c := 3;
  }
class C { }
function F(): int { C(1) }
function G(): int { var x := C;
  1 }
function H(): int { M() }
function I(): int { A }
