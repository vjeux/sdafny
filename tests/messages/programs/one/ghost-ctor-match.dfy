datatype D = A | ghost B(int) | E(x: int)
method M(d: D) returns (r: int) { r := match d case A => 1 case B(x) => 2 case E(x) => 3; }
function F(d: D): int { match d case A => 1 case B(x) => 2 case E(y) => 3 }
method N(d: D) { match d { case A => print 1; case B(_) => print 2; case E(_) => } }
