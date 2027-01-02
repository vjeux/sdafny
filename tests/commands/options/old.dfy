function method Double(x: int): int { x * 2 }
predicate method Even(x: int) { x % 2 == 0 }
function Ghost(x: int): int { x }
method M() { var s := set x | 0 <= x < 5 :: x; var c := '\n'; assert forall i, j | 0 <= i < 5, 0 <= j :: i in s; print Double(3), "\u00e9"; }
