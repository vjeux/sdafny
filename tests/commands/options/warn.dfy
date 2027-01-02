datatype D = One | Two(x: int)
method Shadow(x: int) returns (y: int) ensures y > 0 { var x := 3; if x == 3 { var x := 4; y := x; } else { y := 1; } }
method Case(d: D) returns (r: int) { match d { case One => r := 1; case Two(_) => r := 2; } match d { case Three => r := 1; } }
method {:verify false} NoVerify() ensures false { }
function Ext(x: int): int requires x > 0 ensures Ext(x) > 0
method {:extern} Out(x: int) returns (y: int) requires x > 0 ensures y > 0
lemma {:axiom} Ax() ensures 1 == 2
method Assume() { assume false; assert 1 == 2; }
method Any() returns (x: int) { x := *; if * { x := 1; } var y :| y > 3; print y; }
method {:print} Loud() { print "x"; }
method Quiet() { Loud(); print "y"; }
method Red(x: nat) requires x >= 0 requires x > 5 ensures x > 3 { assert x > 4; assert forall i: nat :: i >= 0; }
predicate Q(i: int)
lemma T() ensures forall i :: Q(i) ==> Q(i) { if x: int :| Q(x) { } }
