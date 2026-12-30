function F(n: nat): nat { if n == 0 then 0 else F(n - 1) }
method {:fuel F, 1, 3} M() { assert F(1) == 0; }
method N() { assert {:fuel F, 2, 5} F(1) == 0; }
