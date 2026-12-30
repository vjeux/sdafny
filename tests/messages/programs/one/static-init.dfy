class C { constructor () { } static method S() { } method R() returns (x: int) { x := 1; } method I() { } }
class D { static method S() { } method R() returns (x: int) { x := 1; } method I() { } function F(): int { 1 } }
method M() { var c := new C.S(); var d := new D.S(); var e := new D.R(); var f := new D.I(); var g := new D.F(); var h := new D.Q(); var i := new C.I(); }
