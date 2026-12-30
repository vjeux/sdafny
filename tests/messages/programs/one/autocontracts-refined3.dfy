module N0 { class {:autocontracts} C { constructor Z() { } ghost predicate Valid() { true } } }
module N1 refines N0 { class C ... { constructor Z... { } constructor Z... { } } }
