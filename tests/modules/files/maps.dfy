module A {
  ghost function Keys(s: set<int>): map<int, int> { map x: int | x in s :: x + 1 := x }
  ghost function Same(m: map<int, int>): map<int, int> { map k | k in m :: k + 2 := m[k] }
  lemma Two(s: set<int>) requires 1 in s ensures 2 in Keys(s) { }
}
module B { import opened A
  lemma Use(s: set<int>) requires s == {1, 2} { var m := Keys(s); assert m[2] == 1; }
  method M() { var m := map a: int | 0 <= a < 3 :: a + 7 := a; assert m[8] == 1; }
}
module C { import opened A import opened B
  lemma Use2(s: set<int>) requires s == {1, 2} { var m := Same(Keys(s)); assert 4 in m; }
}
module D { import A
  lemma L(s: set<int>) ensures A.Keys(s) == A.Keys(s + {}) { assert s + {} == s; }
  lemma Wrong(s: set<int>) ensures 7 in A.Keys(s) { }
}
