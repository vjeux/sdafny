// What an exception knows once somebody has thrown it, and before that.
using System;
using System.Runtime.ExceptionServices;
static class Program {
    static void Say(string what, Exception e) => Console.WriteLine($"{what}: {(e.StackTrace == null ? "no call stack" : "a call stack")}, {(e.InnerException == null ? "alone" : "around " + e.InnerException.GetType().Name)}, {e.Message}");
    static int Zero() => 0;
    static void Main() {
        Say("new", new Exception("a"));
        try { throw new InvalidOperationException("b"); } catch (Exception e) { Say("thrown", e); }
        try { Console.WriteLine(1 / Zero()); } catch (Exception e) { Say("by the runtime", e); }
        try { string s = null; Console.WriteLine(s.Length); } catch (Exception e) { Say("null", e); }
        try { try { throw new Exception("c"); } finally { Console.WriteLine("on the way"); } } catch (Exception e) { Say("through a finally", e); }
        try { try { throw new Exception("d"); } catch (Exception e) { throw new ArgumentException("e", e); } } catch (Exception e) { Say("a second one", e); Say("the first one", e.InnerException); }
        var kept = new Exception("f");
        Say("not yet", kept);
        try { ExceptionDispatchInfo.Capture(kept).Throw(); } catch (Exception e) { Say("thrown again", e); Console.WriteLine(ReferenceEquals(e, kept)); }
        try { System.Threading.Tasks.Task.Run(() => { throw new Exception("g"); }).Wait(); } catch (AggregateException e) { Say("a task", e); Say("in the task", e.InnerException); }
    }
}
