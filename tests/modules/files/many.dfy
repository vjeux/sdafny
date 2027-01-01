module M00 {
  function F(n: nat): nat { if n == 0 then 0 else F(n - 1) + 0 }
  lemma Hard0(n: nat) ensures F(n) == 0 * (n + 1) { }
  lemma Bad0(n: nat) ensures F(n) == 0 * (n + 2) { }
  method Loop0(a: array<int>) modifies a requires a.Length > 0 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 0; k := k + 1; } assert a[0] == 0; }
  lemma Trig0(f: int -> int) requires forall x :: f(x) > x + 0 ensures f(3) > 3 + -1 { }
}
module M01 {
  function F(n: nat): nat { if n == 0 then 1 else F(n - 1) + 1 }
  lemma Hard1(n: nat) ensures F(n) == 1 * (n + 1) { }
  lemma Bad1(n: nat) ensures F(n) == 1 * (n + 1) { }
  method Loop1(a: array<int>) modifies a requires a.Length > 1 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 1; k := k + 1; } assert a[1] == 1; }
  lemma Trig1(f: int -> int) requires forall x :: f(x) > x + 1 ensures f(3) > 3 + 0 { }
}
module M02 {
  function F(n: nat): nat { if n == 0 then 2 else F(n - 1) + 2 }
  lemma Hard2(n: nat) ensures F(n) == 2 * (n + 1) { }
  lemma Bad2(n: nat) ensures F(n) == 2 * (n + 1) { }
  method Loop2(a: array<int>) modifies a requires a.Length > 2 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 2; k := k + 1; } assert a[2] == 2; }
  lemma Trig2(f: int -> int) requires forall x :: f(x) > x + 2 ensures f(3) > 3 + 1 { }
}
module M03 {
  function F(n: nat): nat { if n == 0 then 3 else F(n - 1) + 3 }
  lemma Hard3(n: nat) ensures F(n) == 3 * (n + 1) { }
  lemma Bad3(n: nat) ensures F(n) == 3 * (n + 2) { }
  method Loop3(a: array<int>) modifies a requires a.Length > 3 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 3; k := k + 1; } assert a[3] == 3; }
  lemma Trig3(f: int -> int) requires forall x :: f(x) > x + 3 ensures f(3) > 3 + 2 { }
}
module M04 {
  function F(n: nat): nat { if n == 0 then 4 else F(n - 1) + 4 }
  lemma Hard4(n: nat) ensures F(n) == 4 * (n + 1) { }
  lemma Bad4(n: nat) ensures F(n) == 4 * (n + 1) { }
  method Loop4(a: array<int>) modifies a requires a.Length > 4 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 4; k := k + 1; } assert a[4] == 4; }
  lemma Trig4(f: int -> int) requires forall x :: f(x) > x + 4 ensures f(3) > 3 + 3 { }
}
module M05 {
  function F(n: nat): nat { if n == 0 then 5 else F(n - 1) + 5 }
  lemma Hard5(n: nat) ensures F(n) == 5 * (n + 1) { }
  lemma Bad5(n: nat) ensures F(n) == 5 * (n + 1) { }
  method Loop5(a: array<int>) modifies a requires a.Length > 5 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 5; k := k + 1; } assert a[5] == 5; }
  lemma Trig5(f: int -> int) requires forall x :: f(x) > x + 5 ensures f(3) > 3 + 4 { }
}
module M06 {
  function F(n: nat): nat { if n == 0 then 6 else F(n - 1) + 6 }
  lemma Hard6(n: nat) ensures F(n) == 6 * (n + 1) { }
  lemma Bad6(n: nat) ensures F(n) == 6 * (n + 2) { }
  method Loop6(a: array<int>) modifies a requires a.Length > 6 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 6; k := k + 1; } assert a[6] == 6; }
  lemma Trig6(f: int -> int) requires forall x :: f(x) > x + 6 ensures f(3) > 3 + 5 { }
}
module M07 {
  function F(n: nat): nat { if n == 0 then 7 else F(n - 1) + 7 }
  lemma Hard7(n: nat) ensures F(n) == 7 * (n + 1) { }
  lemma Bad7(n: nat) ensures F(n) == 7 * (n + 1) { }
  method Loop7(a: array<int>) modifies a requires a.Length > 7 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 7; k := k + 1; } assert a[7] == 7; }
  lemma Trig7(f: int -> int) requires forall x :: f(x) > x + 7 ensures f(3) > 3 + 6 { }
}
module M08 {
  function F(n: nat): nat { if n == 0 then 8 else F(n - 1) + 8 }
  lemma Hard8(n: nat) ensures F(n) == 8 * (n + 1) { }
  lemma Bad8(n: nat) ensures F(n) == 8 * (n + 1) { }
  method Loop8(a: array<int>) modifies a requires a.Length > 8 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 8; k := k + 1; } assert a[8] == 8; }
  lemma Trig8(f: int -> int) requires forall x :: f(x) > x + 8 ensures f(3) > 3 + 7 { }
}
module M09 {
  function F(n: nat): nat { if n == 0 then 9 else F(n - 1) + 9 }
  lemma Hard9(n: nat) ensures F(n) == 9 * (n + 1) { }
  lemma Bad9(n: nat) ensures F(n) == 9 * (n + 2) { }
  method Loop9(a: array<int>) modifies a requires a.Length > 9 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 9; k := k + 1; } assert a[9] == 9; }
  lemma Trig9(f: int -> int) requires forall x :: f(x) > x + 9 ensures f(3) > 3 + 8 { }
}
module M10 {
  function F(n: nat): nat { if n == 0 then 10 else F(n - 1) + 10 }
  lemma Hard10(n: nat) ensures F(n) == 10 * (n + 1) { }
  lemma Bad10(n: nat) ensures F(n) == 10 * (n + 1) { }
  method Loop10(a: array<int>) modifies a requires a.Length > 10 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 10; k := k + 1; } assert a[10] == 10; }
  lemma Trig10(f: int -> int) requires forall x :: f(x) > x + 10 ensures f(3) > 3 + 9 { }
}
module M11 {
  function F(n: nat): nat { if n == 0 then 11 else F(n - 1) + 11 }
  lemma Hard11(n: nat) ensures F(n) == 11 * (n + 1) { }
  lemma Bad11(n: nat) ensures F(n) == 11 * (n + 1) { }
  method Loop11(a: array<int>) modifies a requires a.Length > 11 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 11; k := k + 1; } assert a[11] == 11; }
  lemma Trig11(f: int -> int) requires forall x :: f(x) > x + 11 ensures f(3) > 3 + 10 { }
}
module M12 {
  function F(n: nat): nat { if n == 0 then 12 else F(n - 1) + 12 }
  lemma Hard12(n: nat) ensures F(n) == 12 * (n + 1) { }
  lemma Bad12(n: nat) ensures F(n) == 12 * (n + 2) { }
  method Loop12(a: array<int>) modifies a requires a.Length > 12 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 12; k := k + 1; } assert a[12] == 12; }
  lemma Trig12(f: int -> int) requires forall x :: f(x) > x + 12 ensures f(3) > 3 + 11 { }
}
module M13 {
  function F(n: nat): nat { if n == 0 then 13 else F(n - 1) + 13 }
  lemma Hard13(n: nat) ensures F(n) == 13 * (n + 1) { }
  lemma Bad13(n: nat) ensures F(n) == 13 * (n + 1) { }
  method Loop13(a: array<int>) modifies a requires a.Length > 13 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 13; k := k + 1; } assert a[13] == 13; }
  lemma Trig13(f: int -> int) requires forall x :: f(x) > x + 13 ensures f(3) > 3 + 12 { }
}
module M14 {
  function F(n: nat): nat { if n == 0 then 14 else F(n - 1) + 14 }
  lemma Hard14(n: nat) ensures F(n) == 14 * (n + 1) { }
  lemma Bad14(n: nat) ensures F(n) == 14 * (n + 1) { }
  method Loop14(a: array<int>) modifies a requires a.Length > 14 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 14; k := k + 1; } assert a[14] == 14; }
  lemma Trig14(f: int -> int) requires forall x :: f(x) > x + 14 ensures f(3) > 3 + 13 { }
}
module M15 {
  function F(n: nat): nat { if n == 0 then 15 else F(n - 1) + 15 }
  lemma Hard15(n: nat) ensures F(n) == 15 * (n + 1) { }
  lemma Bad15(n: nat) ensures F(n) == 15 * (n + 2) { }
  method Loop15(a: array<int>) modifies a requires a.Length > 15 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 15; k := k + 1; } assert a[15] == 15; }
  lemma Trig15(f: int -> int) requires forall x :: f(x) > x + 15 ensures f(3) > 3 + 14 { }
}
module M16 {
  function F(n: nat): nat { if n == 0 then 16 else F(n - 1) + 16 }
  lemma Hard16(n: nat) ensures F(n) == 16 * (n + 1) { }
  lemma Bad16(n: nat) ensures F(n) == 16 * (n + 1) { }
  method Loop16(a: array<int>) modifies a requires a.Length > 16 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 16; k := k + 1; } assert a[16] == 16; }
  lemma Trig16(f: int -> int) requires forall x :: f(x) > x + 16 ensures f(3) > 3 + 15 { }
}
module M17 {
  function F(n: nat): nat { if n == 0 then 17 else F(n - 1) + 17 }
  lemma Hard17(n: nat) ensures F(n) == 17 * (n + 1) { }
  lemma Bad17(n: nat) ensures F(n) == 17 * (n + 1) { }
  method Loop17(a: array<int>) modifies a requires a.Length > 17 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 17; k := k + 1; } assert a[17] == 17; }
  lemma Trig17(f: int -> int) requires forall x :: f(x) > x + 17 ensures f(3) > 3 + 16 { }
}
module M18 {
  function F(n: nat): nat { if n == 0 then 18 else F(n - 1) + 18 }
  lemma Hard18(n: nat) ensures F(n) == 18 * (n + 1) { }
  lemma Bad18(n: nat) ensures F(n) == 18 * (n + 2) { }
  method Loop18(a: array<int>) modifies a requires a.Length > 18 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 18; k := k + 1; } assert a[18] == 18; }
  lemma Trig18(f: int -> int) requires forall x :: f(x) > x + 18 ensures f(3) > 3 + 17 { }
}
module M19 {
  function F(n: nat): nat { if n == 0 then 19 else F(n - 1) + 19 }
  lemma Hard19(n: nat) ensures F(n) == 19 * (n + 1) { }
  lemma Bad19(n: nat) ensures F(n) == 19 * (n + 1) { }
  method Loop19(a: array<int>) modifies a requires a.Length > 19 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 19; k := k + 1; } assert a[19] == 19; }
  lemma Trig19(f: int -> int) requires forall x :: f(x) > x + 19 ensures f(3) > 3 + 18 { }
}
module M20 {
  function F(n: nat): nat { if n == 0 then 20 else F(n - 1) + 20 }
  lemma Hard20(n: nat) ensures F(n) == 20 * (n + 1) { }
  lemma Bad20(n: nat) ensures F(n) == 20 * (n + 1) { }
  method Loop20(a: array<int>) modifies a requires a.Length > 20 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 20; k := k + 1; } assert a[20] == 20; }
  lemma Trig20(f: int -> int) requires forall x :: f(x) > x + 20 ensures f(3) > 3 + 19 { }
}
module M21 {
  function F(n: nat): nat { if n == 0 then 21 else F(n - 1) + 21 }
  lemma Hard21(n: nat) ensures F(n) == 21 * (n + 1) { }
  lemma Bad21(n: nat) ensures F(n) == 21 * (n + 2) { }
  method Loop21(a: array<int>) modifies a requires a.Length > 21 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 21; k := k + 1; } assert a[21] == 21; }
  lemma Trig21(f: int -> int) requires forall x :: f(x) > x + 21 ensures f(3) > 3 + 20 { }
}
module M22 {
  function F(n: nat): nat { if n == 0 then 22 else F(n - 1) + 22 }
  lemma Hard22(n: nat) ensures F(n) == 22 * (n + 1) { }
  lemma Bad22(n: nat) ensures F(n) == 22 * (n + 1) { }
  method Loop22(a: array<int>) modifies a requires a.Length > 22 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 22; k := k + 1; } assert a[22] == 22; }
  lemma Trig22(f: int -> int) requires forall x :: f(x) > x + 22 ensures f(3) > 3 + 21 { }
}
module M23 {
  function F(n: nat): nat { if n == 0 then 23 else F(n - 1) + 23 }
  lemma Hard23(n: nat) ensures F(n) == 23 * (n + 1) { }
  lemma Bad23(n: nat) ensures F(n) == 23 * (n + 1) { }
  method Loop23(a: array<int>) modifies a requires a.Length > 23 { var k := 0; while k < a.Length invariant k <= a.Length { a[k] := 23; k := k + 1; } assert a[23] == 23; }
  lemma Trig23(f: int -> int) requires forall x :: f(x) > x + 23 ensures f(3) > 3 + 22 { }
}
