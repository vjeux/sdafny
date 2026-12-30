datatype D = A | B(x: int) | C(d: D)
method M() { match z { case _ => } match [] { case _ => } }
method M2() { var x; match x { case A => case B(_) => case _ => } }
method M3() { match (x => x) { case _ => } }
function F(): int { match [] case _ => 1 }
method M4() { var x := *; match x { case 1 => case _ => } }
method M5() { var x := {}; match x { case A => case _ => } }
method M6() { var x := null; match x { case A => case _ => } }
method M7(d: D) { match d { case C(A | B(_)) => case _ => } match d { case C(x | A) => case _ => } match d { case x | A => case A | x => case _ => } }
