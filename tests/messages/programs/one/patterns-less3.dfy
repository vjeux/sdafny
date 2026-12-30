datatype D<T> = A | B(T, int) | C(d: D<T>)
method M(d: D<int>, t: (int, bool)) { var B(x, y) := d;
}
