using System.Threading;
using System.Windows;

namespace MiraLibre;

public partial class App : Application
{
    private Mutex? instance;

    protected override void OnStartup(StartupEventArgs e)
    {
        instance = new Mutex(true, @"Local\MiraLibre-Desktop", out bool isFirst);
        if (!isFirst)
        {
            MessageBox.Show("Mira Libre ya está abierta. Puedes abrirla desde el icono junto al reloj.", "Mira Libre");
            Shutdown();
            return;
        }

        base.OnStartup(e);
    }

    protected override void OnExit(ExitEventArgs e)
    {
        instance?.Dispose();
        base.OnExit(e);
    }
}
