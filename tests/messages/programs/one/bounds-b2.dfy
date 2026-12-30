type T(!new)
class C { }
method M() { var x := forall c: C :: c == c; }
method M1() { var y := set c: C | true; }
method M2() { var z := iset n: int | true; var w := set n: int | true; var v := map n: int | true :: n; }
method M3() { var u := set f: int -> int | true; if forall n: int :: n == n { } if exists n: real :: n > 0.0 { } }
method M4() { var t := set b: bool | b; var s := forall t: T :: t == t; }
function F(): bool { forall c: C :: allocated(c) }
function G(): set<C> { set c: C | true }
function H(): bool { forall c: C :: true }
