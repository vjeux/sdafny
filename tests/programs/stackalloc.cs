// `stackalloc` in a loop: all pieces stay until the method ends.
using System;
static class Program {
    static object keep;
    static unsafe int Run() {
        int** all = stackalloc int*[50];
        for (int i = 0; i < 50; i++) { int* p = stackalloc int[3]; p[0] = i; p[1] = 0; p[2] = i * 2; all[i] = p; for (int k = 0; k < 2000; k++) { var x = new int[200]; x[k % 200] = -1; keep = x; } }
        int s = 0;
        for (int i = 0; i < 50; i++) s = s * 31 + all[i][0] + all[i][1] + all[i][2];
        return s;
    }
    static void Main() { Console.WriteLine(Run()); Console.WriteLine(Run()); }
}
