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
