datatype D = A | B(x: int, y: int) | C(d: D)
datatype E = Q(int)
method M(d: D, t: (int, int)) {
  match d { case B(x) => case A(z) => case B => case Zed(q) => case _ => }
  match d { case C(B(x)) => case C(Q(1)) => case Q(1) => case _ => }
  match t { case (a, b, c) => case (a) => case _ => }
  match d { case C(A | A) => case A | B(x, y) => case x | A => }
  match 3 { case A => case Q(x) => case (a, b) => case 'c' => case 2.0 => case true => case -1 => case "s" => case k => }
  match "abc" { case "abc" => case 'a' => }
  match d { }
  match M { case _ => }
}
const Lit := 5
const Not: int := Lit + 1
function F(x: int, d: D): int { match x case Lit => 1 case Not => 2 case _ => 3 }
function G(d: D): int { match d case B(x) => x case A(1) => 2 case C(A | B(_, _)) => 1 }
function H(d: D): int { match d case B(x, x) => x case C => 2 case Nope(1) => 1 case (1, 2) => 3 }
