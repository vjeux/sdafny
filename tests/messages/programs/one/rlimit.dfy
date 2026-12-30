method {:resource_limit "abc"} M() ensures 1 + 1 == 2 { assert {:resource_limit "x"} true; }
method {:rlimit "xyz"} N() ensures 1 + 1 == 2 { }
method {:resource_limit "1zz"} O() ensures 1 + 1 == 2 { }
