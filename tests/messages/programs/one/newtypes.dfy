newtype N = int
newtype N2 = seq<int>
newtype N3 = x: bool | x
newtype N4 = x: N | x > 0 witness true
type S2 = x: int | 3
type S3 = x: int | x witness 'a'
newtype N9 = x: N9 | true
newtype M1 = object
