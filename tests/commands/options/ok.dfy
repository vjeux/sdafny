/// A queue of numbers.
module Queue {
  export reveals * 
  datatype Color = Red | Green(n: nat) | Blue(name: string, inner: Color)
  class Q {
    var items: seq<int>
    ghost predicate Valid() reads this { |items| <= 100 }
    constructor () ensures Valid() && items == [] { items := []; }
    method Add(x: int) requires Valid() && |items| < 100 modifies this ensures Valid() && items == old(items) + [x] { items := items + [x]; }
    function Sum(): int reads this { SumOf(items) }
  }
  function SumOf(s: seq<int>): int { if s == [] then 0 else s[0] + SumOf(s[1..]) }
  method Make() returns (q: Q) ensures fresh(q) && q.Valid() && q.items == [] { q := new Q(); }
}
module Main {
  import opened Queue
  newtype small = x: int | -128 <= x < 128
  trait Shape { function Area(): nat  method Show() { print "area ", Area(), "\n"; } }
  class Square extends Shape { const side: nat  constructor (n: nat) ensures side == n { side := n; } function Area(): nat { side * side } }
  function Fib(n: nat): nat decreases n { if n < 2 then n else Fib(n - 1) + Fib(n - 2) }
  lemma {:induction n} FibPos(n: nat) requires n > 0 ensures Fib(n) > 0 { }
  method Max(a: array<int>) returns (m: int) requires a.Length > 0 ensures forall i :: 0 <= i < a.Length ==> a[i] <= m ensures exists i :: 0 <= i < a.Length && a[i] == m {
    m := a[0]; var i := 1;
    while i < a.Length invariant 1 <= i <= a.Length invariant forall j :: 0 <= j < i ==> a[j] <= m invariant exists j :: 0 <= j < i && a[j] == m { if a[i] > m { m := a[i]; } i := i + 1; }
  }
  method {:test} TestMax() { var a := new int[][3, 9, 4]; var m := Max(a); expect m == 9, "the largest one"; }
  method {:test} TestFib() { expect Fib(10) == 55; }
  method Name(c: Color) returns (s: string) { match c { case Red => s := "red"; case Green(n) => s := "green"; case Blue(x, Red) => s := "blue" + x; case Blue(_, _) => s := "other"; } }
  method Main(args: seq<string>) {
    var q := Make(); q.Add(3); q.Add(4); print q.items, " ", q.Sum(), " ", |args|, "\n";
    var s: small := 100; print s, " ", 'x', " ", "text\U{1F600}"[4], " ", 1.5, " ", {1, 2} + {2}, " ", map[1 := "a"], "\n";
    var z: Shape := new Square(5); z.Show(); var n := Name(Blue("!", Red)); print n, "\n"; var a := new int[][1, 5, 2]; var m := Max(a); print m, " ", Fib(12), "\n"; if |args| > 1 { print args[1..], "\n"; }
  }
}
