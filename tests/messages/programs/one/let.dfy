datatype D = A | B(x: int, y: int)
function F(d: D): int { var x, y := 1; var B(a) := d; var B(a, b) := d; var A := d; var Z(q) := d; var (p, q) := d; var B(k, l) := 3; var z :| z > 0, z > 1; var u, v :| u > v; 1 }
method M(d: D) { var B(a) := d; var A := d; var Z(q) := d; var (p, q) := d; var B(k, l) := 3; ghost var (g, h) := (1, 2); var (m, n) := (1, 2); }
function F2(): int { var x, y := 1; 2 }
function F3(): int { var x, y := 1, 2, 3; 2 }
function F4(): int { var x :| x > 0, x > 1; 2 }
