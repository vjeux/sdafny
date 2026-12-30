method M() ensures true reads * modifies * { }
method N() modifies * { }
function F(): int reads *, * { 1 }
method O(c: object) { modify *; assert unchanged(*); }
