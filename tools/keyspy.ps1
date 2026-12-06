$src = @"
using System; using System.Runtime.InteropServices; using System.Windows.Forms; using System.Diagnostics;
public class Spy : Form {
  delegate IntPtr HookProc(int n, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr SetWindowsHookEx(int id, HookProc p, IntPtr h, uint t);
  [DllImport("user32.dll")] static extern IntPtr CallNextHookEx(IntPtr h, int n, IntPtr w, IntPtr l);
  [DllImport("kernel32.dll")] static extern IntPtr GetModuleHandle(string n);
  [StructLayout(LayoutKind.Sequential)] struct RID { public ushort page, usage; public uint flags; public IntPtr hwnd; }
  [DllImport("user32.dll")] static extern bool RegisterRawInputDevices(RID[] d, uint n, uint sz);
  [DllImport("user32.dll")] static extern uint GetRawInputData(IntPtr h, uint cmd, byte[] data, ref uint sz, uint hsz);
  static HookProc keep; IntPtr hook;
  public Spy(){ ShowInTaskbar=false; WindowState=FormWindowState.Minimized; Opacity=0;
    keep = (n,w,l)=>{ if(n>=0){ int vk=Marshal.ReadInt32(l), sc=Marshal.ReadInt32(l,4), fl=Marshal.ReadInt32(l,8);
      Console.WriteLine(DateTime.Now.ToString("HH:mm:ss.fff")+" LLKB msg=0x"+w.ToString("X")+" vk=0x"+vk.ToString("X2")+" ("+((Keys)vk)+") sc=0x"+sc.ToString("X")+" flags=0x"+fl.ToString("X")); }
      return CallNextHookEx(hook,n,w,l); };
    hook = SetWindowsHookEx(13, keep, GetModuleHandle(null), 0);
  }
  protected override void OnHandleCreated(EventArgs e){ base.OnHandleCreated(e);
    var r = new RID[]{ new RID{page=0x0C,usage=0x01,flags=0x100,hwnd=Handle}, new RID{page=0x01,usage=0x80,flags=0x100,hwnd=Handle},
      new RID{page=0xFF00,usage=0,flags=0x120,hwnd=Handle}, new RID{page=0xFF31,usage=0,flags=0x120,hwnd=Handle}};
    foreach(var x in r){ bool ok=RegisterRawInputDevices(new RID[]{x},1,(uint)Marshal.SizeOf(typeof(RID))); Console.WriteLine("raw reg page=0x"+x.page.ToString("X")+" ok="+ok); }
  }
  protected override void WndProc(ref Message m){
    if(m.Msg==0xFF){ uint sz=0; uint hs=(uint)(8+2*IntPtr.Size); GetRawInputData(m.LParam,0x10000003,null,ref sz,hs);
      var b=new byte[sz]; GetRawInputData(m.LParam,0x10000003,b,ref sz,hs);
      int type=BitConverter.ToInt32(b,0); if(type==2) Console.WriteLine(DateTime.Now.ToString("HH:mm:ss.fff")+" RAWHID "+BitConverter.ToString(b,(int)hs));
    }
    base.WndProc(ref m);
  }
}
"@
Add-Type -TypeDefinition $src -ReferencedAssemblies System.Windows.Forms,System.Drawing
$f = New-Object Spy
$t = New-Object System.Windows.Forms.Timer; $t.Interval = [int]$args[0]*1000; $t.add_Tick({ $f.Close() }); $t.Start()
Write-Host "listening for $($args[0]) seconds... press the key you want to inspect"
[System.Windows.Forms.Application]::Run($f)
