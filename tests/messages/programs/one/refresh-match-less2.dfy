datatype D = A | B(x: int) | C(d: D)
method M2() { var x;
}
method M3() { match (x => x) { case _ => } }
function F(): int { match [] case _ => 1 }
method M4() { var x := *;
  match x { case 1 => case _ => } }
method M5() { var x := {};
  match x { case A => case _ => } }
method M6() { var x := null;
  match x { case A => case _ => } }
