module N0 { class {:autocontracts} C { constructor Z() { } ghost predicate Valid() } }
module N1 refines N0 { class C ... { constructor Z... constructor Z... { } } }
module N2 refines N1 { class C ... { constructor Z... } }
