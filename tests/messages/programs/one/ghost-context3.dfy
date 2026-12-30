datatype D = A | ghost B(int) | E(x: int)
method M(d: D) returns (r: int) { r := match d case A => 1 case B(x) => 2 case E(x) => 3; r := d.x; var b := d.B?; r := match d { case A => 1 case _ => 2 }; match d { case A => case B(_) => case E(_) => } }
function F(d: D): int { match d case A => 1 case B(x) => 2 case E(y) => 3 }
