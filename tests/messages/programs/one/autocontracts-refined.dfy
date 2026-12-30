module N0 { class {:autocontracts} C { constructor Z() { } method A() { } predicate Valid() { true } } }
module N1 refines N0 { class C ... { constructor Z... { } method A... { } } }
module N2 refines N1 { class C ... { constructor Z... { } method A... { } } }
