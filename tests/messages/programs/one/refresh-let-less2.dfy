datatype D = A | B(x: int, y: int)
const A2 := 1
function F(d: D): int { var A := A;
  1 }
function F1(d: D): int { var B(A, A) := d;
  1 }
method M(d: D) { var A := A;
  }
function F2(): int { var () := ();
  2 }
function F4(d: D): int { var Z(q) := d;
  2 }
