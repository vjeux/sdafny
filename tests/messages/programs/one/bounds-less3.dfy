type T(!new)
class C { }
method M() { var x := forall c: C :: c == c;
  var y := set c: C | true;
  var z := iset n: int | true;
  if forall n: int :: n == n { } if exists n: real | n > 0.0 :: true { } var t := set b: bool | b;
  var s := forall t: T :: t == t;
  }
