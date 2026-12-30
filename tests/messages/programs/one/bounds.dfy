type T(!new)
class C { }
method M() { var x := forall c: C :: c == c; var y := set c: C | true; var z := iset n: int | true; var w := set n: int | true; var v := map n: int | true :: n; var u := set f: int -> int | true; if forall n: int :: n == n { } if exists n: real | n > 0.0 :: true { } var t := set b: bool | b; var s := forall t: T :: t == t; }
function F(): bool { forall c: C :: allocated(c) }
