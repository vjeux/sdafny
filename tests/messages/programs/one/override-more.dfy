trait T { const c: int method M() function F(): int static method S() ghost method G() var v: int }
class A extends T { const c: bool function M(): int { 1 } method F() { } static method S() { } method G() { } var v: int }
class B extends T { ghost const c: int }
class D extends T { }
