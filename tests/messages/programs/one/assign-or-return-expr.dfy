datatype R = Ok(v: int) | Bad { predicate IsFailure() { Bad? } function PropagateFailure(): R { this } function Extract(): int requires Ok? { v } }
datatype S = Ok2 | Bad2 { predicate IsFailure() { Bad2? } function PropagateFailure(): S { this } }
datatype G = OkG(v: int) | BadG { ghost predicate IsFailure() { BadG? } ghost function PropagateFailure(): G { this } ghost function Extract(): int requires OkG? { v } }
datatype W = OkW | BadW { predicate IsFailure() { BadW? } }
function F0(r: R): R { :- r; r }
function F1(r: R): R { var x :- r; Ok(x) }
function F2(r: S): S { var x :- r; r }
function F3(r: G): G { var x :- r; r }
function F4(r: W): W { :- r; r }
function F5(r: int): int { :- r; r }
function F6(r: G): G { :- r; r }
