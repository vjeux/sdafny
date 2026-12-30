class C { var f: int }
method M(c: C) { print unchanged(c), fresh(c); if unchanged(c) { } expect fresh(c); }
