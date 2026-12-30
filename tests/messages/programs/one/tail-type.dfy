datatype List<T> = Nil | Cons(head: T, tail: List<T>)
ghost function Elems<T>(l: List<T>): seq<T> { if l.Nil? then [] else [l.head] + Elems(List.tail) }
