datatype D = A | B
class C { constructor () modifies this { } method M() modifies this { } }
function F(d: D): int { match d case A => 1 case B => 2 }
method M<T, T>(x: int) { }
class G<T> { method N<T>() { } }
lemma {:induction y, x} L(x: nat, y: nat) ensures x + y >= 0 { }
lemma {:induction this} L2(x: nat) ensures x >= 0 { }
lemma {:induction 3} L3(x: nat) ensures x >= 0 { }
