trait T { opaque function F(): int { 1 } opaque function G(): int }
class C extends T { opaque function G(): int { 1 } }
method M(c: C, t: T) { t.reveal_G(); c.reveal_G(); c.reveal_F(); reveal c.F(); reveal c.G(); reveal t.G(); }
