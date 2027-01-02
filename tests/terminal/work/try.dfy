method M(n: nat) returns (r: nat) ensures r == 2 * n { r := n + n; }
method Wrong(n: nat) returns (r: nat) ensures r > n { r := n; }
