using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;

namespace MiraLibre;

internal sealed class OverlayController : IDisposable
{
    private const int INTERVAL_MS = 90;
    private const int TEST_SECONDS = 8;
    private readonly OverlayWindow window = new();
    private readonly DispatcherTimer timer = new() { Interval = TimeSpan.FromMilliseconds(INTERVAL_MS) };
    private readonly Func<IReadOnlyList<GameProfile>> getProfiles;
    private readonly Action<string> showStatus;
    private GameProfile? testProfile;
    private DateTime testEnds;
    private ScreenPoint testCenter;
    private WindowOwner lastOwner;
    private string executable = "";
    private string lastStatus = "";

    public bool IsPaused { get; private set; }
    public bool IsTesting => testProfile is not null;

    public OverlayController(Func<IReadOnlyList<GameProfile>> getProfiles, Action<string> showStatus)
    {
        this.getProfiles = getProfiles;
        this.showStatus = showStatus;
        timer.Tick += (_, _) => Update();
        timer.Start();
    }

    public void TogglePause()
    {
        IsPaused = !IsPaused;
        testProfile = null;
        Update();
    }

    public void ToggleTest(GameProfile profile, nint panel)
    {
        if (testProfile is null)
        {
            testProfile = profile;
            testCenter = NativeOverlay.GetWorkAreaCenter(panel);
            testEnds = DateTime.UtcNow.AddSeconds(TEST_SECONDS);
        }
        else
        {
            testProfile = null;
        }

        Update();
    }

    public void Update()
    {
        if (testProfile is not null && DateTime.UtcNow < testEnds)
        {
            string remaining = Math.Ceiling((testEnds - DateTime.UtcNow).TotalSeconds).ToString("0");
            Render(testProfile, testCenter, $"Prueba en escritorio · {remaining} s");
            return;
        }

        testProfile = null;
        if (IsPaused)
        {
            Hide("En pausa");
            return;
        }

        var profiles = getProfiles();
        if (!profiles.Any(profile => profile.IsEnabled))
        {
            Hide("Ningún perfil habilitado");
            return;
        }

        WindowOwner owner = NativeOverlay.ForegroundOwner();
        if (owner != lastOwner)
        {
            lastOwner = owner;
            executable = NativeOverlay.ExecutableName(owner.ProcessId);
        }

        var match = profiles.FirstOrDefault(profile => profile.Matches(executable));
        if (match is null || !NativeOverlay.TryClientCenter(owner.Handle, out ScreenPoint center))
        {
            Hide("Esperando juego activo");
            return;
        }

        Render(match, center, $"En pantalla · {match.Name}");
    }

    private void Render(GameProfile profile, ScreenPoint center, string status)
    {
        window.Display(profile, new ScreenPoint(center.X + profile.OffsetX, center.Y + profile.OffsetY));
        SetStatus(status);
    }

    private void Hide(string status)
    {
        if (window.IsVisible)
            window.Hide();

        SetStatus(status);
    }

    private void SetStatus(string status)
    {
        if (lastStatus == status)
            return;

        lastStatus = status;
        showStatus(status);
    }

    public void Dispose()
    {
        timer.Stop();
        window.Close();
    }
}

internal sealed class OverlayWindow : Window
{
    private const int OVERLAY_PADDING = 8;
    private const int OVERLAY_SIZE = OVERLAY_PADDING + 2 * (int)Crosshair.MAX_SCALE *
        (Crosshair.MAX_OUTER_GAP + Crosshair.MAX_OUTER_LENGTH + Crosshair.MAX_OUTLINE_THICKNESS);
    private readonly ReticleView reticle = new() { IsHitTestVisible = false };
    private ScreenPoint? lastCenter;
    private nint handle;

    public OverlayWindow()
    {
        Title = "Mira Libre · Superposición";
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        AllowsTransparency = true;
        ShowActivated = false;
        ShowInTaskbar = false;
        Topmost = true;
        Background = Brushes.Transparent;
        Width = OVERLAY_SIZE;
        Height = OVERLAY_SIZE;
        Content = reticle;
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        handle = new WindowInteropHelper(this).Handle;
        NativeOverlay.AllowClickThrough(handle);
    }

    public void Display(GameProfile profile, ScreenPoint center)
    {
        reticle.Apply(profile.Shape, profile.Scale, profile.Opacity, false);
        if (!IsVisible)
        {
            new WindowInteropHelper(this).EnsureHandle();
            NativeOverlay.Place(handle, center, OVERLAY_SIZE);
            Show();
            lastCenter = null;
        }

        if (lastCenter == center)
            return;

        if (NativeOverlay.Place(handle, center, OVERLAY_SIZE))
            lastCenter = center;
    }
}

internal readonly record struct WindowOwner(nint Handle, uint ProcessId);
internal readonly record struct ScreenPoint(int X, int Y);

internal static partial class NativeOverlay
{
    public const int TOGGLE_HOTKEY_ID = 1;
    public const int WM_HOTKEY = 0x0312;

    private const int GWL_EXSTYLE = -20;
    private const int WS_EX_TRANSPARENT = 0x20;
    private const int WS_EX_TOOLWINDOW = 0x80;
    private const int WS_EX_NOACTIVATE = 0x08000000;
    private const uint SWP_NOACTIVATE = 0x10;
    private const uint SWP_NOOWNERZORDER = 0x200;
    private const uint PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
    private const uint MOD_ALT = 0x0001;
    private const uint MOD_CONTROL = 0x0002;
    private const uint MOD_NOREPEAT = 0x4000;
    private const uint VK_F8 = 0x77;
    private const uint MONITOR_DEFAULTTONEAREST = 2;
    private const int PATH_CAPACITY = 32768;
    private const int DWMWA_USE_IMMERSIVE_DARK_MODE = 20;
    private static readonly nint HWND_TOPMOST = new(-1);

    public static void AllowClickThrough(nint window)
    {
        nint style = GetWindowLongPtr(window, GWL_EXSTYLE);
        SetWindowLongPtr(window, GWL_EXSTYLE, style | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE);
    }

    public static bool Place(nint window, ScreenPoint center, int size) =>
        SetWindowPos(window, HWND_TOPMOST, center.X - size / 2, center.Y - size / 2, size, size,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER);

    public static WindowOwner ForegroundOwner()
    {
        nint window = GetForegroundWindow();
        GetWindowThreadProcessId(window, out uint pid);
        return new WindowOwner(window, pid);
    }

    public static string ExecutableName(uint pid)
    {
        if (pid == 0)
            return "";

        nint process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
        if (process == 0)
            return "";

        try
        {
            var path = new StringBuilder(PATH_CAPACITY);
            int size = path.Capacity;
            return QueryFullProcessImageName(process, 0, path, ref size)
                ? Path.GetFileName(path.ToString())
                : "";
        }
        finally
        {
            CloseHandle(process);
        }
    }

    public static bool TryClientCenter(nint window, out ScreenPoint center)
    {
        center = default;
        if (window == 0 || !GetClientRect(window, out NativeRect client) ||
            client.Right <= client.Left || client.Bottom <= client.Top)
            return false;

        var point = new NativePoint { X = (client.Left + client.Right) / 2, Y = (client.Top + client.Bottom) / 2 };
        if (!ClientToScreen(window, ref point))
            return false;

        center = new ScreenPoint(point.X, point.Y);
        return true;
    }

    public static ScreenPoint GetWorkAreaCenter(nint window)
    {
        nint monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        var info = new MonitorInfo { Size = Marshal.SizeOf<MonitorInfo>() };
        return GetMonitorInfo(monitor, ref info)
            ? new ScreenPoint((info.Work.Left + info.Work.Right) / 2, (info.Work.Top + info.Work.Bottom) / 2)
            : TryClientCenter(window, out ScreenPoint center) ? center : default;
    }

    public static bool RegisterToggle(nint window) =>
        RegisterHotKey(window, TOGGLE_HOTKEY_ID, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F8);

    public static void UnregisterToggle(nint window) => UnregisterHotKey(window, TOGGLE_HOTKEY_ID);

    public static void UseDarkTitleBar(nint window)
    {
        int enabled = 1;
        DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, ref enabled, sizeof(int));
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeRect { public int Left, Top, Right, Bottom; }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativePoint { public int X, Y; }

    [StructLayout(LayoutKind.Sequential)]
    private struct MonitorInfo { public int Size; public NativeRect Monitor, Work; public uint Flags; }

    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")]
    private static extern nint GetWindowLongPtr(nint window, int index);

    [DllImport("user32.dll", EntryPoint = "SetWindowLongPtrW")]
    private static extern nint SetWindowLongPtr(nint window, int index, nint value);

    [DllImport("user32.dll")]
    private static extern bool SetWindowPos(nint window, nint after, int x, int y, int width, int height, uint flags);

    [DllImport("user32.dll")]
    private static extern nint GetForegroundWindow();

    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(nint window, out uint pid);

    [DllImport("user32.dll")]
    private static extern bool GetClientRect(nint window, out NativeRect client);

    [DllImport("user32.dll")]
    private static extern bool ClientToScreen(nint window, ref NativePoint point);

    [DllImport("user32.dll")]
    private static extern nint MonitorFromWindow(nint window, uint flags);

    [DllImport("user32.dll", EntryPoint = "GetMonitorInfoW")]
    private static extern bool GetMonitorInfo(nint monitor, ref MonitorInfo info);

    [DllImport("user32.dll")]
    private static extern bool RegisterHotKey(nint window, int id, uint modifiers, uint key);

    [DllImport("user32.dll")]
    private static extern bool UnregisterHotKey(nint window, int id);

    [DllImport("kernel32.dll")]
    private static extern nint OpenProcess(uint desiredAccess, bool isInheritable, uint pid);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    private static extern bool QueryFullProcessImageName(nint process, int flags, StringBuilder path, ref int size);

    [DllImport("kernel32.dll")]
    private static extern bool CloseHandle(nint handle);

    [DllImport("dwmapi.dll")]
    private static extern int DwmSetWindowAttribute(nint window, int attribute, ref int value, int size);
}
