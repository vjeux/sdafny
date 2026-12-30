function {:tailrecursion} F(n: nat): nat { if n == 0 then 0 else if n == 3 then F(n - 1) + 1 else 1 + F(n - 1) }
function {:tailrecursion} G(n: nat): nat { if n == 0 then 0 else H(n - 1) }
function {:tailrecursion} H(n: nat): nat { if n == 0 then 0 else G(n - 1) }
function {:tailrecursion} K(n: nat): nat { match n case 0 => 0 case 1 => K(0) * 2 case _ => K(n - 1) + 2 }
function {:tailrecursion} K2(n: nat): seq<nat> { if n == 0 then [] else if n == 3 then K2(n - 1) + [1] else [1] + K2(n - 1) }
method {:tailrecursion} M(n: nat) { var i := 0; while i < 3 { if n > 0 { M(n - 1); } i := i + 1; } }
method {:tailrecursion} N(n: nat) { for i := 0 to 3 { if n > 0 { N(n - 1); } } }
method {:tailrecursion} O(n: nat) { var i := 0; while { case i < 3 => if n > 0 { O(n - 1); } i := i + 1; } }
method {:tailrecursion} P(a: array<int>, n: nat) modifies a { forall i | 0 <= i < a.Length { a[i] := 1; } }
ghost method {:tailrecursion} Q(n: nat) { forall x: nat | x < n { Q(x); } }
