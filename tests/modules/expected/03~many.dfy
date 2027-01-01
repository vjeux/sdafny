many.dfy(2,11): Info: auto-accumulator tail recursive
  |
2 |   function F(n: nat): nat { if n == 0 then 0 else F(n - 1) + 0 }
  |            ^

many.dfy(6,38): Info: Selected triggers: {f(x)}
  |
6 |   lemma Trig0(f: int -> int) requires forall x :: f(x) > x + 0 ensures f(3) > 3 + -1 { }
  |                                       ^^^^^^

many.dfy(2,11): Info: decreases n
  |
2 |   function F(n: nat): nat { if n == 0 then 0 else F(n - 1) + 0 }
  |            ^

many.dfy(5,77): Info: decreases a.Length - k
  |
5 |   method Loop0(a: array<int>) modifies a requires a.Length > 0 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 0; k := k + 1; } assert a[0] == 0; }
  |                                                                              ^^^^^

many.dfy(3,8): Info: {:induction n}
  |
3 |   lemma Hard0(n: nat) ensures F(n) == 0 * (n + 1) { }
  |         ^^^^^

many.dfy(3,8): Info: {:inductionTrigger F(n)}
  |
3 |   lemma Hard0(n: nat) ensures F(n) == 0 * (n + 1) { }
  |         ^^^^^

many.dfy(4,8): Info: {:induction n}
  |
4 |   lemma Bad0(n: nat) ensures F(n) == 0 * (n + 2) { }
  |         ^^^^

many.dfy(4,8): Info: {:inductionTrigger F(n)}
  |
4 |   lemma Bad0(n: nat) ensures F(n) == 0 * (n + 2) { }
  |         ^^^^

many.dfy(9,11): Info: auto-accumulator tail recursive
  |
9 |   function F(n: nat): nat { if n == 0 then 1 else F(n - 1) + 1 }
  |            ^

many.dfy(13,38): Info: Selected triggers: {f(x)}
   |
13 |   lemma Trig1(f: int -> int) requires forall x :: f(x) > x + 1 ensures f(3) > 3 + 0 { }
   |                                       ^^^^^^

many.dfy(9,11): Info: decreases n
  |
9 |   function F(n: nat): nat { if n == 0 then 1 else F(n - 1) + 1 }
  |            ^

many.dfy(12,77): Info: decreases a.Length - k
   |
12 |   method Loop1(a: array<int>) modifies a requires a.Length > 1 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 1; k := k + 1; } assert a[1] == 1; }
   |                                                                              ^^^^^

many.dfy(10,8): Info: {:induction n}
   |
10 |   lemma Hard1(n: nat) ensures F(n) == 1 * (n + 1) { }
   |         ^^^^^

many.dfy(10,8): Info: {:inductionTrigger F(n)}
   |
10 |   lemma Hard1(n: nat) ensures F(n) == 1 * (n + 1) { }
   |         ^^^^^

many.dfy(11,8): Info: {:induction n}
   |
11 |   lemma Bad1(n: nat) ensures F(n) == 1 * (n + 1) { }
   |         ^^^^

many.dfy(11,8): Info: {:inductionTrigger F(n)}
   |
11 |   lemma Bad1(n: nat) ensures F(n) == 1 * (n + 1) { }
   |         ^^^^

many.dfy(16,11): Info: auto-accumulator tail recursive
   |
16 |   function F(n: nat): nat { if n == 0 then 2 else F(n - 1) + 2 }
   |            ^

many.dfy(20,38): Info: Selected triggers: {f(x)}
   |
20 |   lemma Trig2(f: int -> int) requires forall x :: f(x) > x + 2 ensures f(3) > 3 + 1 { }
   |                                       ^^^^^^

many.dfy(16,11): Info: decreases n
   |
16 |   function F(n: nat): nat { if n == 0 then 2 else F(n - 1) + 2 }
   |            ^

many.dfy(19,77): Info: decreases a.Length - k
   |
19 |   method Loop2(a: array<int>) modifies a requires a.Length > 2 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 2; k := k + 1; } assert a[2] == 2; }
   |                                                                              ^^^^^

many.dfy(17,8): Info: {:induction n}
   |
17 |   lemma Hard2(n: nat) ensures F(n) == 2 * (n + 1) { }
   |         ^^^^^

many.dfy(17,8): Info: {:inductionTrigger F(n)}
   |
17 |   lemma Hard2(n: nat) ensures F(n) == 2 * (n + 1) { }
   |         ^^^^^

many.dfy(18,8): Info: {:induction n}
   |
18 |   lemma Bad2(n: nat) ensures F(n) == 2 * (n + 1) { }
   |         ^^^^

many.dfy(18,8): Info: {:inductionTrigger F(n)}
   |
18 |   lemma Bad2(n: nat) ensures F(n) == 2 * (n + 1) { }
   |         ^^^^

many.dfy(23,11): Info: auto-accumulator tail recursive
   |
23 |   function F(n: nat): nat { if n == 0 then 3 else F(n - 1) + 3 }
   |            ^

many.dfy(27,38): Info: Selected triggers: {f(x)}
   |
27 |   lemma Trig3(f: int -> int) requires forall x :: f(x) > x + 3 ensures f(3) > 3 + 2 { }
   |                                       ^^^^^^

many.dfy(23,11): Info: decreases n
   |
23 |   function F(n: nat): nat { if n == 0 then 3 else F(n - 1) + 3 }
   |            ^

many.dfy(26,77): Info: decreases a.Length - k
   |
26 |   method Loop3(a: array<int>) modifies a requires a.Length > 3 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 3; k := k + 1; } assert a[3] == 3; }
   |                                                                              ^^^^^

many.dfy(24,8): Info: {:induction n}
   |
24 |   lemma Hard3(n: nat) ensures F(n) == 3 * (n + 1) { }
   |         ^^^^^

many.dfy(24,8): Info: {:inductionTrigger F(n)}
   |
24 |   lemma Hard3(n: nat) ensures F(n) == 3 * (n + 1) { }
   |         ^^^^^

many.dfy(25,8): Info: {:induction n}
   |
25 |   lemma Bad3(n: nat) ensures F(n) == 3 * (n + 2) { }
   |         ^^^^

many.dfy(25,8): Info: {:inductionTrigger F(n)}
   |
25 |   lemma Bad3(n: nat) ensures F(n) == 3 * (n + 2) { }
   |         ^^^^

many.dfy(30,11): Info: auto-accumulator tail recursive
   |
30 |   function F(n: nat): nat { if n == 0 then 4 else F(n - 1) + 4 }
   |            ^

many.dfy(34,38): Info: Selected triggers: {f(x)}
   |
34 |   lemma Trig4(f: int -> int) requires forall x :: f(x) > x + 4 ensures f(3) > 3 + 3 { }
   |                                       ^^^^^^

many.dfy(30,11): Info: decreases n
   |
30 |   function F(n: nat): nat { if n == 0 then 4 else F(n - 1) + 4 }
   |            ^

many.dfy(33,77): Info: decreases a.Length - k
   |
33 |   method Loop4(a: array<int>) modifies a requires a.Length > 4 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 4; k := k + 1; } assert a[4] == 4; }
   |                                                                              ^^^^^

many.dfy(31,8): Info: {:induction n}
   |
31 |   lemma Hard4(n: nat) ensures F(n) == 4 * (n + 1) { }
   |         ^^^^^

many.dfy(31,8): Info: {:inductionTrigger F(n)}
   |
31 |   lemma Hard4(n: nat) ensures F(n) == 4 * (n + 1) { }
   |         ^^^^^

many.dfy(32,8): Info: {:induction n}
   |
32 |   lemma Bad4(n: nat) ensures F(n) == 4 * (n + 1) { }
   |         ^^^^

many.dfy(32,8): Info: {:inductionTrigger F(n)}
   |
32 |   lemma Bad4(n: nat) ensures F(n) == 4 * (n + 1) { }
   |         ^^^^

many.dfy(37,11): Info: auto-accumulator tail recursive
   |
37 |   function F(n: nat): nat { if n == 0 then 5 else F(n - 1) + 5 }
   |            ^

many.dfy(41,38): Info: Selected triggers: {f(x)}
   |
41 |   lemma Trig5(f: int -> int) requires forall x :: f(x) > x + 5 ensures f(3) > 3 + 4 { }
   |                                       ^^^^^^

many.dfy(37,11): Info: decreases n
   |
37 |   function F(n: nat): nat { if n == 0 then 5 else F(n - 1) + 5 }
   |            ^

many.dfy(40,77): Info: decreases a.Length - k
   |
40 |   method Loop5(a: array<int>) modifies a requires a.Length > 5 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 5; k := k + 1; } assert a[5] == 5; }
   |                                                                              ^^^^^

many.dfy(38,8): Info: {:induction n}
   |
38 |   lemma Hard5(n: nat) ensures F(n) == 5 * (n + 1) { }
   |         ^^^^^

many.dfy(38,8): Info: {:inductionTrigger F(n)}
   |
38 |   lemma Hard5(n: nat) ensures F(n) == 5 * (n + 1) { }
   |         ^^^^^

many.dfy(39,8): Info: {:induction n}
   |
39 |   lemma Bad5(n: nat) ensures F(n) == 5 * (n + 1) { }
   |         ^^^^

many.dfy(39,8): Info: {:inductionTrigger F(n)}
   |
39 |   lemma Bad5(n: nat) ensures F(n) == 5 * (n + 1) { }
   |         ^^^^

many.dfy(44,11): Info: auto-accumulator tail recursive
   |
44 |   function F(n: nat): nat { if n == 0 then 6 else F(n - 1) + 6 }
   |            ^

many.dfy(48,38): Info: Selected triggers: {f(x)}
   |
48 |   lemma Trig6(f: int -> int) requires forall x :: f(x) > x + 6 ensures f(3) > 3 + 5 { }
   |                                       ^^^^^^

many.dfy(44,11): Info: decreases n
   |
44 |   function F(n: nat): nat { if n == 0 then 6 else F(n - 1) + 6 }
   |            ^

many.dfy(47,77): Info: decreases a.Length - k
   |
47 |   method Loop6(a: array<int>) modifies a requires a.Length > 6 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 6; k := k + 1; } assert a[6] == 6; }
   |                                                                              ^^^^^

many.dfy(45,8): Info: {:induction n}
   |
45 |   lemma Hard6(n: nat) ensures F(n) == 6 * (n + 1) { }
   |         ^^^^^

many.dfy(45,8): Info: {:inductionTrigger F(n)}
   |
45 |   lemma Hard6(n: nat) ensures F(n) == 6 * (n + 1) { }
   |         ^^^^^

many.dfy(46,8): Info: {:induction n}
   |
46 |   lemma Bad6(n: nat) ensures F(n) == 6 * (n + 2) { }
   |         ^^^^

many.dfy(46,8): Info: {:inductionTrigger F(n)}
   |
46 |   lemma Bad6(n: nat) ensures F(n) == 6 * (n + 2) { }
   |         ^^^^

many.dfy(51,11): Info: auto-accumulator tail recursive
   |
51 |   function F(n: nat): nat { if n == 0 then 7 else F(n - 1) + 7 }
   |            ^

many.dfy(55,38): Info: Selected triggers: {f(x)}
   |
55 |   lemma Trig7(f: int -> int) requires forall x :: f(x) > x + 7 ensures f(3) > 3 + 6 { }
   |                                       ^^^^^^

many.dfy(51,11): Info: decreases n
   |
51 |   function F(n: nat): nat { if n == 0 then 7 else F(n - 1) + 7 }
   |            ^

many.dfy(54,77): Info: decreases a.Length - k
   |
54 |   method Loop7(a: array<int>) modifies a requires a.Length > 7 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 7; k := k + 1; } assert a[7] == 7; }
   |                                                                              ^^^^^

many.dfy(52,8): Info: {:induction n}
   |
52 |   lemma Hard7(n: nat) ensures F(n) == 7 * (n + 1) { }
   |         ^^^^^

many.dfy(52,8): Info: {:inductionTrigger F(n)}
   |
52 |   lemma Hard7(n: nat) ensures F(n) == 7 * (n + 1) { }
   |         ^^^^^

many.dfy(53,8): Info: {:induction n}
   |
53 |   lemma Bad7(n: nat) ensures F(n) == 7 * (n + 1) { }
   |         ^^^^

many.dfy(53,8): Info: {:inductionTrigger F(n)}
   |
53 |   lemma Bad7(n: nat) ensures F(n) == 7 * (n + 1) { }
   |         ^^^^

many.dfy(58,11): Info: auto-accumulator tail recursive
   |
58 |   function F(n: nat): nat { if n == 0 then 8 else F(n - 1) + 8 }
   |            ^

many.dfy(62,38): Info: Selected triggers: {f(x)}
   |
62 |   lemma Trig8(f: int -> int) requires forall x :: f(x) > x + 8 ensures f(3) > 3 + 7 { }
   |                                       ^^^^^^

many.dfy(58,11): Info: decreases n
   |
58 |   function F(n: nat): nat { if n == 0 then 8 else F(n - 1) + 8 }
   |            ^

many.dfy(61,77): Info: decreases a.Length - k
   |
61 |   method Loop8(a: array<int>) modifies a requires a.Length > 8 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 8; k := k + 1; } assert a[8] == 8; }
   |                                                                              ^^^^^

many.dfy(59,8): Info: {:induction n}
   |
59 |   lemma Hard8(n: nat) ensures F(n) == 8 * (n + 1) { }
   |         ^^^^^

many.dfy(59,8): Info: {:inductionTrigger F(n)}
   |
59 |   lemma Hard8(n: nat) ensures F(n) == 8 * (n + 1) { }
   |         ^^^^^

many.dfy(60,8): Info: {:induction n}
   |
60 |   lemma Bad8(n: nat) ensures F(n) == 8 * (n + 1) { }
   |         ^^^^

many.dfy(60,8): Info: {:inductionTrigger F(n)}
   |
60 |   lemma Bad8(n: nat) ensures F(n) == 8 * (n + 1) { }
   |         ^^^^

many.dfy(65,11): Info: auto-accumulator tail recursive
   |
65 |   function F(n: nat): nat { if n == 0 then 9 else F(n - 1) + 9 }
   |            ^

many.dfy(69,38): Info: Selected triggers: {f(x)}
   |
69 |   lemma Trig9(f: int -> int) requires forall x :: f(x) > x + 9 ensures f(3) > 3 + 8 { }
   |                                       ^^^^^^

many.dfy(65,11): Info: decreases n
   |
65 |   function F(n: nat): nat { if n == 0 then 9 else F(n - 1) + 9 }
   |            ^

many.dfy(68,77): Info: decreases a.Length - k
   |
68 |   method Loop9(a: array<int>) modifies a requires a.Length > 9 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 9; k := k + 1; } assert a[9] == 9; }
   |                                                                              ^^^^^

many.dfy(66,8): Info: {:induction n}
   |
66 |   lemma Hard9(n: nat) ensures F(n) == 9 * (n + 1) { }
   |         ^^^^^

many.dfy(66,8): Info: {:inductionTrigger F(n)}
   |
66 |   lemma Hard9(n: nat) ensures F(n) == 9 * (n + 1) { }
   |         ^^^^^

many.dfy(67,8): Info: {:induction n}
   |
67 |   lemma Bad9(n: nat) ensures F(n) == 9 * (n + 2) { }
   |         ^^^^

many.dfy(67,8): Info: {:inductionTrigger F(n)}
   |
67 |   lemma Bad9(n: nat) ensures F(n) == 9 * (n + 2) { }
   |         ^^^^

many.dfy(72,11): Info: auto-accumulator tail recursive
   |
72 |   function F(n: nat): nat { if n == 0 then 10 else F(n - 1) + 10 }
   |            ^

many.dfy(76,39): Info: Selected triggers: {f(x)}
   |
76 |   lemma Trig10(f: int -> int) requires forall x :: f(x) > x + 10 ensures f(3) > 3 + 9 { }
   |                                        ^^^^^^

many.dfy(72,11): Info: decreases n
   |
72 |   function F(n: nat): nat { if n == 0 then 10 else F(n - 1) + 10 }
   |            ^

many.dfy(75,79): Info: decreases a.Length - k
   |
75 |   method Loop10(a: array<int>) modifies a requires a.Length > 10 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 10; k := k + 1; } assert a[10] == 10; }
   |                                                                                ^^^^^

many.dfy(73,8): Info: {:induction n}
   |
73 |   lemma Hard10(n: nat) ensures F(n) == 10 * (n + 1) { }
   |         ^^^^^^

many.dfy(73,8): Info: {:inductionTrigger F(n)}
   |
73 |   lemma Hard10(n: nat) ensures F(n) == 10 * (n + 1) { }
   |         ^^^^^^

many.dfy(74,8): Info: {:induction n}
   |
74 |   lemma Bad10(n: nat) ensures F(n) == 10 * (n + 1) { }
   |         ^^^^^

many.dfy(74,8): Info: {:inductionTrigger F(n)}
   |
74 |   lemma Bad10(n: nat) ensures F(n) == 10 * (n + 1) { }
   |         ^^^^^

many.dfy(79,11): Info: auto-accumulator tail recursive
   |
79 |   function F(n: nat): nat { if n == 0 then 11 else F(n - 1) + 11 }
   |            ^

many.dfy(83,39): Info: Selected triggers: {f(x)}
   |
83 |   lemma Trig11(f: int -> int) requires forall x :: f(x) > x + 11 ensures f(3) > 3 + 10 { }
   |                                        ^^^^^^

many.dfy(79,11): Info: decreases n
   |
79 |   function F(n: nat): nat { if n == 0 then 11 else F(n - 1) + 11 }
   |            ^

many.dfy(82,79): Info: decreases a.Length - k
   |
82 |   method Loop11(a: array<int>) modifies a requires a.Length > 11 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 11; k := k + 1; } assert a[11] == 11; }
   |                                                                                ^^^^^

many.dfy(80,8): Info: {:induction n}
   |
80 |   lemma Hard11(n: nat) ensures F(n) == 11 * (n + 1) { }
   |         ^^^^^^

many.dfy(80,8): Info: {:inductionTrigger F(n)}
   |
80 |   lemma Hard11(n: nat) ensures F(n) == 11 * (n + 1) { }
   |         ^^^^^^

many.dfy(81,8): Info: {:induction n}
   |
81 |   lemma Bad11(n: nat) ensures F(n) == 11 * (n + 1) { }
   |         ^^^^^

many.dfy(81,8): Info: {:inductionTrigger F(n)}
   |
81 |   lemma Bad11(n: nat) ensures F(n) == 11 * (n + 1) { }
   |         ^^^^^

many.dfy(86,11): Info: auto-accumulator tail recursive
   |
86 |   function F(n: nat): nat { if n == 0 then 12 else F(n - 1) + 12 }
   |            ^

many.dfy(90,39): Info: Selected triggers: {f(x)}
   |
90 |   lemma Trig12(f: int -> int) requires forall x :: f(x) > x + 12 ensures f(3) > 3 + 11 { }
   |                                        ^^^^^^

many.dfy(86,11): Info: decreases n
   |
86 |   function F(n: nat): nat { if n == 0 then 12 else F(n - 1) + 12 }
   |            ^

many.dfy(89,79): Info: decreases a.Length - k
   |
89 |   method Loop12(a: array<int>) modifies a requires a.Length > 12 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 12; k := k + 1; } assert a[12] == 12; }
   |                                                                                ^^^^^

many.dfy(87,8): Info: {:induction n}
   |
87 |   lemma Hard12(n: nat) ensures F(n) == 12 * (n + 1) { }
   |         ^^^^^^

many.dfy(87,8): Info: {:inductionTrigger F(n)}
   |
87 |   lemma Hard12(n: nat) ensures F(n) == 12 * (n + 1) { }
   |         ^^^^^^

many.dfy(88,8): Info: {:induction n}
   |
88 |   lemma Bad12(n: nat) ensures F(n) == 12 * (n + 2) { }
   |         ^^^^^

many.dfy(88,8): Info: {:inductionTrigger F(n)}
   |
88 |   lemma Bad12(n: nat) ensures F(n) == 12 * (n + 2) { }
   |         ^^^^^

many.dfy(93,11): Info: auto-accumulator tail recursive
   |
93 |   function F(n: nat): nat { if n == 0 then 13 else F(n - 1) + 13 }
   |            ^

many.dfy(97,39): Info: Selected triggers: {f(x)}
   |
97 |   lemma Trig13(f: int -> int) requires forall x :: f(x) > x + 13 ensures f(3) > 3 + 12 { }
   |                                        ^^^^^^

many.dfy(93,11): Info: decreases n
   |
93 |   function F(n: nat): nat { if n == 0 then 13 else F(n - 1) + 13 }
   |            ^

many.dfy(96,79): Info: decreases a.Length - k
   |
96 |   method Loop13(a: array<int>) modifies a requires a.Length > 13 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 13; k := k + 1; } assert a[13] == 13; }
   |                                                                                ^^^^^

many.dfy(94,8): Info: {:induction n}
   |
94 |   lemma Hard13(n: nat) ensures F(n) == 13 * (n + 1) { }
   |         ^^^^^^

many.dfy(94,8): Info: {:inductionTrigger F(n)}
   |
94 |   lemma Hard13(n: nat) ensures F(n) == 13 * (n + 1) { }
   |         ^^^^^^

many.dfy(95,8): Info: {:induction n}
   |
95 |   lemma Bad13(n: nat) ensures F(n) == 13 * (n + 1) { }
   |         ^^^^^

many.dfy(95,8): Info: {:inductionTrigger F(n)}
   |
95 |   lemma Bad13(n: nat) ensures F(n) == 13 * (n + 1) { }
   |         ^^^^^

many.dfy(100,11): Info: auto-accumulator tail recursive
    |
100 |   function F(n: nat): nat { if n == 0 then 14 else F(n - 1) + 14 }
    |            ^

many.dfy(104,39): Info: Selected triggers: {f(x)}
    |
104 |   lemma Trig14(f: int -> int) requires forall x :: f(x) > x + 14 ensures f(3) > 3 + 13 { }
    |                                        ^^^^^^

many.dfy(100,11): Info: decreases n
    |
100 |   function F(n: nat): nat { if n == 0 then 14 else F(n - 1) + 14 }
    |            ^

many.dfy(103,79): Info: decreases a.Length - k
    |
103 |   method Loop14(a: array<int>) modifies a requires a.Length > 14 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 14; k := k + 1; } assert a[14] == 14; }
    |                                                                                ^^^^^

many.dfy(101,8): Info: {:induction n}
    |
101 |   lemma Hard14(n: nat) ensures F(n) == 14 * (n + 1) { }
    |         ^^^^^^

many.dfy(101,8): Info: {:inductionTrigger F(n)}
    |
101 |   lemma Hard14(n: nat) ensures F(n) == 14 * (n + 1) { }
    |         ^^^^^^

many.dfy(102,8): Info: {:induction n}
    |
102 |   lemma Bad14(n: nat) ensures F(n) == 14 * (n + 1) { }
    |         ^^^^^

many.dfy(102,8): Info: {:inductionTrigger F(n)}
    |
102 |   lemma Bad14(n: nat) ensures F(n) == 14 * (n + 1) { }
    |         ^^^^^

many.dfy(107,11): Info: auto-accumulator tail recursive
    |
107 |   function F(n: nat): nat { if n == 0 then 15 else F(n - 1) + 15 }
    |            ^

many.dfy(111,39): Info: Selected triggers: {f(x)}
    |
111 |   lemma Trig15(f: int -> int) requires forall x :: f(x) > x + 15 ensures f(3) > 3 + 14 { }
    |                                        ^^^^^^

many.dfy(107,11): Info: decreases n
    |
107 |   function F(n: nat): nat { if n == 0 then 15 else F(n - 1) + 15 }
    |            ^

many.dfy(110,79): Info: decreases a.Length - k
    |
110 |   method Loop15(a: array<int>) modifies a requires a.Length > 15 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 15; k := k + 1; } assert a[15] == 15; }
    |                                                                                ^^^^^

many.dfy(108,8): Info: {:induction n}
    |
108 |   lemma Hard15(n: nat) ensures F(n) == 15 * (n + 1) { }
    |         ^^^^^^

many.dfy(108,8): Info: {:inductionTrigger F(n)}
    |
108 |   lemma Hard15(n: nat) ensures F(n) == 15 * (n + 1) { }
    |         ^^^^^^

many.dfy(109,8): Info: {:induction n}
    |
109 |   lemma Bad15(n: nat) ensures F(n) == 15 * (n + 2) { }
    |         ^^^^^

many.dfy(109,8): Info: {:inductionTrigger F(n)}
    |
109 |   lemma Bad15(n: nat) ensures F(n) == 15 * (n + 2) { }
    |         ^^^^^

many.dfy(114,11): Info: auto-accumulator tail recursive
    |
114 |   function F(n: nat): nat { if n == 0 then 16 else F(n - 1) + 16 }
    |            ^

many.dfy(118,39): Info: Selected triggers: {f(x)}
    |
118 |   lemma Trig16(f: int -> int) requires forall x :: f(x) > x + 16 ensures f(3) > 3 + 15 { }
    |                                        ^^^^^^

many.dfy(114,11): Info: decreases n
    |
114 |   function F(n: nat): nat { if n == 0 then 16 else F(n - 1) + 16 }
    |            ^

many.dfy(117,79): Info: decreases a.Length - k
    |
117 |   method Loop16(a: array<int>) modifies a requires a.Length > 16 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 16; k := k + 1; } assert a[16] == 16; }
    |                                                                                ^^^^^

many.dfy(115,8): Info: {:induction n}
    |
115 |   lemma Hard16(n: nat) ensures F(n) == 16 * (n + 1) { }
    |         ^^^^^^

many.dfy(115,8): Info: {:inductionTrigger F(n)}
    |
115 |   lemma Hard16(n: nat) ensures F(n) == 16 * (n + 1) { }
    |         ^^^^^^

many.dfy(116,8): Info: {:induction n}
    |
116 |   lemma Bad16(n: nat) ensures F(n) == 16 * (n + 1) { }
    |         ^^^^^

many.dfy(116,8): Info: {:inductionTrigger F(n)}
    |
116 |   lemma Bad16(n: nat) ensures F(n) == 16 * (n + 1) { }
    |         ^^^^^

many.dfy(121,11): Info: auto-accumulator tail recursive
    |
121 |   function F(n: nat): nat { if n == 0 then 17 else F(n - 1) + 17 }
    |            ^

many.dfy(125,39): Info: Selected triggers: {f(x)}
    |
125 |   lemma Trig17(f: int -> int) requires forall x :: f(x) > x + 17 ensures f(3) > 3 + 16 { }
    |                                        ^^^^^^

many.dfy(121,11): Info: decreases n
    |
121 |   function F(n: nat): nat { if n == 0 then 17 else F(n - 1) + 17 }
    |            ^

many.dfy(124,79): Info: decreases a.Length - k
    |
124 |   method Loop17(a: array<int>) modifies a requires a.Length > 17 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 17; k := k + 1; } assert a[17] == 17; }
    |                                                                                ^^^^^

many.dfy(122,8): Info: {:induction n}
    |
122 |   lemma Hard17(n: nat) ensures F(n) == 17 * (n + 1) { }
    |         ^^^^^^

many.dfy(122,8): Info: {:inductionTrigger F(n)}
    |
122 |   lemma Hard17(n: nat) ensures F(n) == 17 * (n + 1) { }
    |         ^^^^^^

many.dfy(123,8): Info: {:induction n}
    |
123 |   lemma Bad17(n: nat) ensures F(n) == 17 * (n + 1) { }
    |         ^^^^^

many.dfy(123,8): Info: {:inductionTrigger F(n)}
    |
123 |   lemma Bad17(n: nat) ensures F(n) == 17 * (n + 1) { }
    |         ^^^^^

many.dfy(128,11): Info: auto-accumulator tail recursive
    |
128 |   function F(n: nat): nat { if n == 0 then 18 else F(n - 1) + 18 }
    |            ^

many.dfy(132,39): Info: Selected triggers: {f(x)}
    |
132 |   lemma Trig18(f: int -> int) requires forall x :: f(x) > x + 18 ensures f(3) > 3 + 17 { }
    |                                        ^^^^^^

many.dfy(128,11): Info: decreases n
    |
128 |   function F(n: nat): nat { if n == 0 then 18 else F(n - 1) + 18 }
    |            ^

many.dfy(131,79): Info: decreases a.Length - k
    |
131 |   method Loop18(a: array<int>) modifies a requires a.Length > 18 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 18; k := k + 1; } assert a[18] == 18; }
    |                                                                                ^^^^^

many.dfy(129,8): Info: {:induction n}
    |
129 |   lemma Hard18(n: nat) ensures F(n) == 18 * (n + 1) { }
    |         ^^^^^^

many.dfy(129,8): Info: {:inductionTrigger F(n)}
    |
129 |   lemma Hard18(n: nat) ensures F(n) == 18 * (n + 1) { }
    |         ^^^^^^

many.dfy(130,8): Info: {:induction n}
    |
130 |   lemma Bad18(n: nat) ensures F(n) == 18 * (n + 2) { }
    |         ^^^^^

many.dfy(130,8): Info: {:inductionTrigger F(n)}
    |
130 |   lemma Bad18(n: nat) ensures F(n) == 18 * (n + 2) { }
    |         ^^^^^

many.dfy(135,11): Info: auto-accumulator tail recursive
    |
135 |   function F(n: nat): nat { if n == 0 then 19 else F(n - 1) + 19 }
    |            ^

many.dfy(139,39): Info: Selected triggers: {f(x)}
    |
139 |   lemma Trig19(f: int -> int) requires forall x :: f(x) > x + 19 ensures f(3) > 3 + 18 { }
    |                                        ^^^^^^

many.dfy(135,11): Info: decreases n
    |
135 |   function F(n: nat): nat { if n == 0 then 19 else F(n - 1) + 19 }
    |            ^

many.dfy(138,79): Info: decreases a.Length - k
    |
138 |   method Loop19(a: array<int>) modifies a requires a.Length > 19 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 19; k := k + 1; } assert a[19] == 19; }
    |                                                                                ^^^^^

many.dfy(136,8): Info: {:induction n}
    |
136 |   lemma Hard19(n: nat) ensures F(n) == 19 * (n + 1) { }
    |         ^^^^^^

many.dfy(136,8): Info: {:inductionTrigger F(n)}
    |
136 |   lemma Hard19(n: nat) ensures F(n) == 19 * (n + 1) { }
    |         ^^^^^^

many.dfy(137,8): Info: {:induction n}
    |
137 |   lemma Bad19(n: nat) ensures F(n) == 19 * (n + 1) { }
    |         ^^^^^

many.dfy(137,8): Info: {:inductionTrigger F(n)}
    |
137 |   lemma Bad19(n: nat) ensures F(n) == 19 * (n + 1) { }
    |         ^^^^^

many.dfy(142,11): Info: auto-accumulator tail recursive
    |
142 |   function F(n: nat): nat { if n == 0 then 20 else F(n - 1) + 20 }
    |            ^

many.dfy(146,39): Info: Selected triggers: {f(x)}
    |
146 |   lemma Trig20(f: int -> int) requires forall x :: f(x) > x + 20 ensures f(3) > 3 + 19 { }
    |                                        ^^^^^^

many.dfy(142,11): Info: decreases n
    |
142 |   function F(n: nat): nat { if n == 0 then 20 else F(n - 1) + 20 }
    |            ^

many.dfy(145,79): Info: decreases a.Length - k
    |
145 |   method Loop20(a: array<int>) modifies a requires a.Length > 20 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 20; k := k + 1; } assert a[20] == 20; }
    |                                                                                ^^^^^

many.dfy(143,8): Info: {:induction n}
    |
143 |   lemma Hard20(n: nat) ensures F(n) == 20 * (n + 1) { }
    |         ^^^^^^

many.dfy(143,8): Info: {:inductionTrigger F(n)}
    |
143 |   lemma Hard20(n: nat) ensures F(n) == 20 * (n + 1) { }
    |         ^^^^^^

many.dfy(144,8): Info: {:induction n}
    |
144 |   lemma Bad20(n: nat) ensures F(n) == 20 * (n + 1) { }
    |         ^^^^^

many.dfy(144,8): Info: {:inductionTrigger F(n)}
    |
144 |   lemma Bad20(n: nat) ensures F(n) == 20 * (n + 1) { }
    |         ^^^^^

many.dfy(149,11): Info: auto-accumulator tail recursive
    |
149 |   function F(n: nat): nat { if n == 0 then 21 else F(n - 1) + 21 }
    |            ^

many.dfy(153,39): Info: Selected triggers: {f(x)}
    |
153 |   lemma Trig21(f: int -> int) requires forall x :: f(x) > x + 21 ensures f(3) > 3 + 20 { }
    |                                        ^^^^^^

many.dfy(149,11): Info: decreases n
    |
149 |   function F(n: nat): nat { if n == 0 then 21 else F(n - 1) + 21 }
    |            ^

many.dfy(152,79): Info: decreases a.Length - k
    |
152 |   method Loop21(a: array<int>) modifies a requires a.Length > 21 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 21; k := k + 1; } assert a[21] == 21; }
    |                                                                                ^^^^^

many.dfy(150,8): Info: {:induction n}
    |
150 |   lemma Hard21(n: nat) ensures F(n) == 21 * (n + 1) { }
    |         ^^^^^^

many.dfy(150,8): Info: {:inductionTrigger F(n)}
    |
150 |   lemma Hard21(n: nat) ensures F(n) == 21 * (n + 1) { }
    |         ^^^^^^

many.dfy(151,8): Info: {:induction n}
    |
151 |   lemma Bad21(n: nat) ensures F(n) == 21 * (n + 2) { }
    |         ^^^^^

many.dfy(151,8): Info: {:inductionTrigger F(n)}
    |
151 |   lemma Bad21(n: nat) ensures F(n) == 21 * (n + 2) { }
    |         ^^^^^

many.dfy(156,11): Info: auto-accumulator tail recursive
    |
156 |   function F(n: nat): nat { if n == 0 then 22 else F(n - 1) + 22 }
    |            ^

many.dfy(160,39): Info: Selected triggers: {f(x)}
    |
160 |   lemma Trig22(f: int -> int) requires forall x :: f(x) > x + 22 ensures f(3) > 3 + 21 { }
    |                                        ^^^^^^

many.dfy(156,11): Info: decreases n
    |
156 |   function F(n: nat): nat { if n == 0 then 22 else F(n - 1) + 22 }
    |            ^

many.dfy(159,79): Info: decreases a.Length - k
    |
159 |   method Loop22(a: array<int>) modifies a requires a.Length > 22 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 22; k := k + 1; } assert a[22] == 22; }
    |                                                                                ^^^^^

many.dfy(157,8): Info: {:induction n}
    |
157 |   lemma Hard22(n: nat) ensures F(n) == 22 * (n + 1) { }
    |         ^^^^^^

many.dfy(157,8): Info: {:inductionTrigger F(n)}
    |
157 |   lemma Hard22(n: nat) ensures F(n) == 22 * (n + 1) { }
    |         ^^^^^^

many.dfy(158,8): Info: {:induction n}
    |
158 |   lemma Bad22(n: nat) ensures F(n) == 22 * (n + 1) { }
    |         ^^^^^

many.dfy(158,8): Info: {:inductionTrigger F(n)}
    |
158 |   lemma Bad22(n: nat) ensures F(n) == 22 * (n + 1) { }
    |         ^^^^^

many.dfy(163,11): Info: auto-accumulator tail recursive
    |
163 |   function F(n: nat): nat { if n == 0 then 23 else F(n - 1) + 23 }
    |            ^

many.dfy(167,39): Info: Selected triggers: {f(x)}
    |
167 |   lemma Trig23(f: int -> int) requires forall x :: f(x) > x + 23 ensures f(3) > 3 + 22 { }
    |                                        ^^^^^^

many.dfy(163,11): Info: decreases n
    |
163 |   function F(n: nat): nat { if n == 0 then 23 else F(n - 1) + 23 }
    |            ^

many.dfy(166,79): Info: decreases a.Length - k
    |
166 |   method Loop23(a: array<int>) modifies a requires a.Length > 23 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 23; k := k + 1; } assert a[23] == 23; }
    |                                                                                ^^^^^

many.dfy(164,8): Info: {:induction n}
    |
164 |   lemma Hard23(n: nat) ensures F(n) == 23 * (n + 1) { }
    |         ^^^^^^

many.dfy(164,8): Info: {:inductionTrigger F(n)}
    |
164 |   lemma Hard23(n: nat) ensures F(n) == 23 * (n + 1) { }
    |         ^^^^^^

many.dfy(165,8): Info: {:induction n}
    |
165 |   lemma Bad23(n: nat) ensures F(n) == 23 * (n + 1) { }
    |         ^^^^^

many.dfy(165,8): Info: {:inductionTrigger F(n)}
    |
165 |   lemma Bad23(n: nat) ensures F(n) == 23 * (n + 1) { }
    |         ^^^^^

many.dfy(5,147): Error: assertion might not hold
  |
5 |   method Loop0(a: array<int>) modifies a requires a.Length > 0 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 0; k := k + 1; } assert a[0] == 0; }
  |                                                                                                                                                    ^^^^^^

many.dfy(12,147): Error: assertion might not hold
   |
12 |   method Loop1(a: array<int>) modifies a requires a.Length > 1 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 1; k := k + 1; } assert a[1] == 1; }
   |                                                                                                                                                    ^^^^^^

many.dfy(19,147): Error: assertion might not hold
   |
19 |   method Loop2(a: array<int>) modifies a requires a.Length > 2 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 2; k := k + 1; } assert a[2] == 2; }
   |                                                                                                                                                    ^^^^^^

many.dfy(25,49): Error: a postcondition could not be proved on this return path
   |
25 |   lemma Bad3(n: nat) ensures F(n) == 3 * (n + 2) { }
   |                                                  ^

many.dfy(25,34): Related location: this is the postcondition that could not be proved
   |
25 |   lemma Bad3(n: nat) ensures F(n) == 3 * (n + 2) { }
   |                                   ^^

many.dfy(26,147): Error: assertion might not hold
   |
26 |   method Loop3(a: array<int>) modifies a requires a.Length > 3 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 3; k := k + 1; } assert a[3] == 3; }
   |                                                                                                                                                    ^^^^^^

many.dfy(33,147): Error: assertion might not hold
   |
33 |   method Loop4(a: array<int>) modifies a requires a.Length > 4 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 4; k := k + 1; } assert a[4] == 4; }
   |                                                                                                                                                    ^^^^^^

many.dfy(40,147): Error: assertion might not hold
   |
40 |   method Loop5(a: array<int>) modifies a requires a.Length > 5 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 5; k := k + 1; } assert a[5] == 5; }
   |                                                                                                                                                    ^^^^^^

many.dfy(46,49): Error: a postcondition could not be proved on this return path
   |
46 |   lemma Bad6(n: nat) ensures F(n) == 6 * (n + 2) { }
   |                                                  ^

many.dfy(46,34): Related location: this is the postcondition that could not be proved
   |
46 |   lemma Bad6(n: nat) ensures F(n) == 6 * (n + 2) { }
   |                                   ^^

many.dfy(47,147): Error: assertion might not hold
   |
47 |   method Loop6(a: array<int>) modifies a requires a.Length > 6 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 6; k := k + 1; } assert a[6] == 6; }
   |                                                                                                                                                    ^^^^^^

many.dfy(54,147): Error: assertion might not hold
   |
54 |   method Loop7(a: array<int>) modifies a requires a.Length > 7 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 7; k := k + 1; } assert a[7] == 7; }
   |                                                                                                                                                    ^^^^^^

many.dfy(61,147): Error: assertion might not hold
   |
61 |   method Loop8(a: array<int>) modifies a requires a.Length > 8 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 8; k := k + 1; } assert a[8] == 8; }
   |                                                                                                                                                    ^^^^^^

many.dfy(67,49): Error: a postcondition could not be proved on this return path
   |
67 |   lemma Bad9(n: nat) ensures F(n) == 9 * (n + 2) { }
   |                                                  ^

many.dfy(67,34): Related location: this is the postcondition that could not be proved
   |
67 |   lemma Bad9(n: nat) ensures F(n) == 9 * (n + 2) { }
   |                                   ^^

many.dfy(68,147): Error: assertion might not hold
   |
68 |   method Loop9(a: array<int>) modifies a requires a.Length > 9 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 9; k := k + 1; } assert a[9] == 9; }
   |                                                                                                                                                    ^^^^^^

many.dfy(75,150): Error: assertion might not hold
   |
75 |   method Loop10(a: array<int>) modifies a requires a.Length > 10 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 10; k := k + 1; } assert a[10] == 10; }
   |                                                                                                                                                       ^^^^^^

many.dfy(82,150): Error: assertion might not hold
   |
82 |   method Loop11(a: array<int>) modifies a requires a.Length > 11 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 11; k := k + 1; } assert a[11] == 11; }
   |                                                                                                                                                       ^^^^^^

many.dfy(88,51): Error: a postcondition could not be proved on this return path
   |
88 |   lemma Bad12(n: nat) ensures F(n) == 12 * (n + 2) { }
   |                                                    ^

many.dfy(88,35): Related location: this is the postcondition that could not be proved
   |
88 |   lemma Bad12(n: nat) ensures F(n) == 12 * (n + 2) { }
   |                                    ^^

many.dfy(89,150): Error: assertion might not hold
   |
89 |   method Loop12(a: array<int>) modifies a requires a.Length > 12 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 12; k := k + 1; } assert a[12] == 12; }
   |                                                                                                                                                       ^^^^^^

many.dfy(96,150): Error: assertion might not hold
   |
96 |   method Loop13(a: array<int>) modifies a requires a.Length > 13 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 13; k := k + 1; } assert a[13] == 13; }
   |                                                                                                                                                       ^^^^^^

many.dfy(103,150): Error: assertion might not hold
    |
103 |   method Loop14(a: array<int>) modifies a requires a.Length > 14 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 14; k := k + 1; } assert a[14] == 14; }
    |                                                                                                                                                       ^^^^^^

many.dfy(109,51): Error: a postcondition could not be proved on this return path
    |
109 |   lemma Bad15(n: nat) ensures F(n) == 15 * (n + 2) { }
    |                                                    ^

many.dfy(109,35): Related location: this is the postcondition that could not be proved
    |
109 |   lemma Bad15(n: nat) ensures F(n) == 15 * (n + 2) { }
    |                                    ^^

many.dfy(110,150): Error: assertion might not hold
    |
110 |   method Loop15(a: array<int>) modifies a requires a.Length > 15 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 15; k := k + 1; } assert a[15] == 15; }
    |                                                                                                                                                       ^^^^^^

many.dfy(117,150): Error: assertion might not hold
    |
117 |   method Loop16(a: array<int>) modifies a requires a.Length > 16 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 16; k := k + 1; } assert a[16] == 16; }
    |                                                                                                                                                       ^^^^^^

many.dfy(124,150): Error: assertion might not hold
    |
124 |   method Loop17(a: array<int>) modifies a requires a.Length > 17 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 17; k := k + 1; } assert a[17] == 17; }
    |                                                                                                                                                       ^^^^^^

many.dfy(130,51): Error: a postcondition could not be proved on this return path
    |
130 |   lemma Bad18(n: nat) ensures F(n) == 18 * (n + 2) { }
    |                                                    ^

many.dfy(130,35): Related location: this is the postcondition that could not be proved
    |
130 |   lemma Bad18(n: nat) ensures F(n) == 18 * (n + 2) { }
    |                                    ^^

many.dfy(131,150): Error: assertion might not hold
    |
131 |   method Loop18(a: array<int>) modifies a requires a.Length > 18 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 18; k := k + 1; } assert a[18] == 18; }
    |                                                                                                                                                       ^^^^^^

many.dfy(138,150): Error: assertion might not hold
    |
138 |   method Loop19(a: array<int>) modifies a requires a.Length > 19 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 19; k := k + 1; } assert a[19] == 19; }
    |                                                                                                                                                       ^^^^^^

many.dfy(145,150): Error: assertion might not hold
    |
145 |   method Loop20(a: array<int>) modifies a requires a.Length > 20 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 20; k := k + 1; } assert a[20] == 20; }
    |                                                                                                                                                       ^^^^^^

many.dfy(151,51): Error: a postcondition could not be proved on this return path
    |
151 |   lemma Bad21(n: nat) ensures F(n) == 21 * (n + 2) { }
    |                                                    ^

many.dfy(151,35): Related location: this is the postcondition that could not be proved
    |
151 |   lemma Bad21(n: nat) ensures F(n) == 21 * (n + 2) { }
    |                                    ^^

many.dfy(152,150): Error: assertion might not hold
    |
152 |   method Loop21(a: array<int>) modifies a requires a.Length > 21 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 21; k := k + 1; } assert a[21] == 21; }
    |                                                                                                                                                       ^^^^^^

many.dfy(159,150): Error: assertion might not hold
    |
159 |   method Loop22(a: array<int>) modifies a requires a.Length > 22 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 22; k := k + 1; } assert a[22] == 22; }
    |                                                                                                                                                       ^^^^^^

many.dfy(166,150): Error: assertion might not hold
    |
166 |   method Loop23(a: array<int>) modifies a requires a.Length > 23 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 23; k := k + 1; } assert a[23] == 23; }
    |                                                                                                                                                       ^^^^^^


Dafny program verifier finished with 113 verified, 31 errors
