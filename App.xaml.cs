using System.Diagnostics;
using System.IO;
using System.Security;
using System.Threading;
using System.Windows;
using System.Windows.Interop;
using Microsoft.Win32;

namespace MiraLibre;

public partial class App : Application
{
    private Mutex? instance;

    protected override void OnStartup(StartupEventArgs e)
    {
        bool isBackground = e.Args.Contains(WindowsStartup.BACKGROUND_ARGUMENT, StringComparer.OrdinalIgnoreCase);
        instance = new Mutex(true, @"Local\MiraLibre-Desktop", out bool isFirst);
        if (!isFirst)
        {
            if (!isBackground)
                MessageBox.Show("Mira Libre ya está abierta. Puedes abrirla desde el icono junto al reloj.", "Mira Libre");

            Shutdown();
            return;
        }

        base.OnStartup(e);
        var window = new MainWindow();
        MainWindow = window;
        if (isBackground)
            new WindowInteropHelper(window).EnsureHandle();
        else
            window.Show();
    }

    protected override void OnExit(ExitEventArgs e)
    {
        instance?.Dispose();
        base.OnExit(e);
    }
}

internal static class WindowsStartup
{
    public const string BACKGROUND_ARGUMENT = "--background";
    private const string RUN_KEY = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string VALUE_NAME = "MiraLibre";
    private const int MAX_RUN_COMMAND_LENGTH = 260;

    public static bool TryGetEnabled(out bool isEnabled)
    {
        isEnabled = false;
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(RUN_KEY);
            isEnabled = key?.GetValue(VALUE_NAME) is string { Length: > 0 };
            return true;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or SecurityException)
        {
            Trace.TraceError(error.ToString());
            return false;
        }
    }

    public static bool TrySetEnabled(bool isEnabled, out string message)
    {
        message = "";
        try
        {
            if (!isEnabled)
            {
                using var key = Registry.CurrentUser.OpenSubKey(RUN_KEY, writable: true);
                key?.DeleteValue(VALUE_NAME, throwOnMissingValue: false);
                return true;
            }

            string? executable = Environment.ProcessPath;
            if (executable is null || Path.GetFileName(executable).Equals("dotnet.exe", StringComparison.OrdinalIgnoreCase))
            {
                message = "Abre MiraLibre.exe para configurar el inicio con Windows.";
                return false;
            }

            string command = $"\"{executable}\" {BACKGROUND_ARGUMENT}";
            if (command.Length > MAX_RUN_COMMAND_LENGTH)
            {
                message = "Mueve MiraLibre.exe a una carpeta con una ruta más corta para activar el inicio.";
                return false;
            }

            using var run = Registry.CurrentUser.CreateSubKey(RUN_KEY);
            run.SetValue(VALUE_NAME, command, RegistryValueKind.String);
            return true;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or SecurityException)
        {
            Trace.TraceError(error.ToString());
            message = "No se pudo cambiar el inicio con Windows.";
            return false;
        }
    }
}
