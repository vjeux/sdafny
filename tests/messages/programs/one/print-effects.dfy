method {:print} P() { print 1; }
method N() { print 2; }
method O() { P(); }
function F(): int { 1 } by method { P(); return 1; }
function G(): int { 1 } by method { print 1; return 1; }
class C { constructor () { print 1; } constructor X() { P(); } }
trait T { method M() }
class D extends T { constructor () { } method {:print} M() { print 1; } }
iterator I() yields (x: int) { print 1; }
