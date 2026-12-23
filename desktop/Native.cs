using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Collections.Generic;
namespace AsterDockDesktop {
 public static class Native {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left,Top,Right,Bottom; }
  public delegate bool EnumProc(IntPtr h,IntPtr p);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f,IntPtr p);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h,StringBuilder b,int n);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int hh,uint flags);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h,int a,out int v,int size);
  [DllImport("user32.dll")] public static extern bool RegisterHotKey(IntPtr h,int id,uint mod,uint key);
  [DllImport("user32.dll")] public static extern bool UnregisterHotKey(IntPtr h,int id);
  public class WindowItem { public IntPtr Handle {get;set;} public string Title {get;set;} }
  public static WindowItem[] Windows(uint exclude) {
    var list=new List<WindowItem>();
    EnumWindows(delegate(IntPtr h,IntPtr p){
      uint pid;GetWindowThreadProcessId(h,out pid);if(pid==exclude||!IsWindowVisible(h))return true;
      int cloaked;try{if(DwmGetWindowAttribute(h,14,out cloaked,4)==0 && cloaked!=0)return true;}catch{}
      var b=new StringBuilder(512);if(GetWindowText(h,b,b.Capacity)>0)list.Add(new WindowItem{Handle=h,Title=b.ToString()});
      return list.Count<100;
    },IntPtr.Zero);return list.ToArray();
  }
  public static bool Move(IntPtr h,int x,int y,int w,int height){
    return IsWindow(h)&&w>=100&&height>=100&&SetWindowPos(h,IntPtr.Zero,x,y,w,height,0x0014);
  }
  public static bool Snap(IntPtr h,int x,int y,int w,int height){
    if(!IsWindow(h)||w<100||height<100)return false;
    ShowWindow(h,9);return Move(h,x,y,w,height);
  }
 }
}
