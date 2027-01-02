function F(n: nat, k: nat): nat { if n == 0 then k * k else F(n - 1, k * k + n) % (k + 7) }
lemma Hard(a: nat, b: nat, c: nat) requires a > 2 && b > 2 && c > 2 ensures a * a * a + b * b * b != c * c * c { }
lemma Harder(a: nat, b: nat, c: nat, n: nat) requires n > 4 ensures F(n, a) * F(n, b) != F(n + 1, c) + 1 { }
