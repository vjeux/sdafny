module N0 { class {:autocontracts} C { constructor Z() predicate Valid() { true } } }
module N1 refines N0 { class C ... { constructor Z... { } } }
