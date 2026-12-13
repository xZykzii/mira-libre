using System.Collections.ObjectModel;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Microsoft.Win32;
using Forms = System.Windows.Forms;

namespace MiraLibre;

public partial class MainWindow : Window
{
    private const int SAVE_DELAY_MS = 300;
    private readonly ProfileStore store = ProfileStore.Local();
    private readonly ProfileSettings settings;
    private readonly ObservableCollection<GameProfile> games;
    private readonly DispatcherTimer saveTimer = new() { Interval = TimeSpan.FromMilliseconds(SAVE_DELAY_MS) };
    private readonly OverlayController overlay;
    private GameProfile? current;
    private bool isRefreshing;
    private bool isReadingStartup;
    private bool isDirty;
    private bool hasHotkey;
    private bool isExitRequested;
    private HwndSource? source;
    private Forms.NotifyIcon? trayIcon;
    private System.Drawing.Icon? trayImage;

    public MainWindow()
    {
        InitializeComponent();
        settings = store.Load(out string message);
        games = new ObservableCollection<GameProfile>(settings.Games);
        overlay = new OverlayController(() => games, ShowOverlayStatus);
        saveTimer.Tick += (_, _) => SaveProfiles();
        BuildEditor();
        ProfileList.ItemsSource = games;
        ProfileList.SelectedItem = games.FirstOrDefault(profile => profile.Id == settings.SelectedId)
            ?? games.FirstOrDefault();
        ReadProfile();
        RefreshStartupOption();
        if (message.Length > 0)
            SetFeedback(message, true);
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        source = HwndSource.FromHwnd(new WindowInteropHelper(this).Handle);
        source.AddHook(HandleMessage);
        NativeOverlay.UseDarkTitleBar(source.Handle);
        hasHotkey = NativeOverlay.RegisterToggle(source.Handle);
        if (!hasHotkey)
            HotkeyLabel.Text = "Ctrl + Alt + F8 está ocupado. Usa el botón de pausa.";

        CreateTrayIcon();
    }

    protected override void OnActivated(EventArgs e)
    {
        base.OnActivated(e);
        RefreshStartupOption();
    }

    private void RefreshStartupOption()
    {
        isReadingStartup = true;
        try
        {
            StartupBox.IsEnabled = WindowsStartup.TryGetEnabled(out bool isEnabled);
            StartupBox.IsChecked = isEnabled;
        }
        finally
        {
            isReadingStartup = false;
        }
    }

    private void Startup_Changed(object sender, RoutedEventArgs e)
    {
        if (isReadingStartup)
            return;

        bool isEnabled = StartupBox.IsChecked == true;
        if (!WindowsStartup.TrySetEnabled(isEnabled, out string message))
        {
            RefreshStartupOption();
            SetFeedback(message, true);
            return;
        }

        SetFeedback(isEnabled ? "Mira Libre se iniciará en segundo plano con Windows."
            : "Inicio con Windows desactivado.");
    }

    private void CreateTrayIcon()
    {
        if (Environment.ProcessPath is string executable)
            trayImage = System.Drawing.Icon.ExtractAssociatedIcon(executable);

        var menu = new Forms.ContextMenuStrip();
        menu.Items.Add("Abrir Mira Libre", null, (_, _) => RestoreFromTray());
        menu.Items.Add("Salir", null, (_, _) =>
        {
            isExitRequested = true;
            Close();
        });

        trayIcon = new Forms.NotifyIcon
        {
            Icon = trayImage ?? System.Drawing.SystemIcons.Application,
            Text = "Mira Libre",
            ContextMenuStrip = menu,
            Visible = true
        };
        trayIcon.MouseClick += (_, e) =>
        {
            if (e.Button == Forms.MouseButtons.Left)
                RestoreFromTray();
        };
    }

    private void RestoreFromTray()
    {
        Show();
        if (WindowState == WindowState.Minimized)
            WindowState = WindowState.Normal;

        Activate();
    }

    protected override void OnClosing(CancelEventArgs e)
    {
        base.OnClosing(e);
        if (isExitRequested || trayIcon is null)
            return;

        e.Cancel = true;
        Dispatcher.BeginInvoke(() =>
        {
            Hide();
            SaveProfiles();
        });
    }

    protected override void OnClosed(EventArgs e)
    {
        SaveProfiles();
        if (source is not null)
        {
            if (hasHotkey)
                NativeOverlay.UnregisterToggle(source.Handle);

            source.RemoveHook(HandleMessage);
        }

        overlay.Dispose();
        var menu = trayIcon?.ContextMenuStrip;
        trayIcon?.Dispose();
        menu?.Dispose();
        trayImage?.Dispose();
        base.OnClosed(e);
    }

    private nint HandleMessage(nint handle, int message, nint wParam, nint lParam, ref bool handled)
    {
        if (message == NativeOverlay.WM_HOTKEY && wParam == NativeOverlay.TOGGLE_HOTKEY_ID)
        {
            overlay.TogglePause();
            handled = true;
        }

        return 0;
    }

    private void ProfileList_SelectionChanged(object sender, System.Windows.Controls.SelectionChangedEventArgs e)
    {
        current = ProfileList.SelectedItem as GameProfile;
        ReadProfile();
        if (settings.SelectedId != (current?.Id ?? Guid.Empty))
        {
            settings.SelectedId = current?.Id ?? Guid.Empty;
            QueueSave();
        }
    }

    private void ReadProfile()
    {
        isRefreshing = true;
        try
        {
            PreviewPanel.IsEnabled = current is not null;
            SettingsPanel.IsEnabled = current is not null;
            TestButton.IsEnabled = current is not null;
            CodeBox.Clear();
            if (current is null)
            {
                ProfileHeading.Text = "Agrega un juego";
                Preview.Apply(Crosshair.Compact, 1, 0.35, true);
                return;
            }

            UpdateProfileLabels();
            NameBox.Text = current.Name;
            ExeBox.Text = current.Executable;
            EnabledBox.IsChecked = current.IsEnabled;
            ReadEditor();
        }
        finally
        {
            isRefreshing = false;
        }
    }

    private void UpdateProfileLabels()
    {
        if (current is null)
            return;

        ProfileHeading.Text = current.Name;
        EnabledBox.IsEnabled = current.Executable.Length > 0;
    }

    private void AddProfile_Click(object sender, RoutedEventArgs e)
    {
        if (games.Count >= ProfileStore.MAX_PROFILES)
        {
            SetFeedback($"Puedes guardar hasta {ProfileStore.MAX_PROFILES} perfiles.", true);
            return;
        }

        var profile = new GameProfile { Name = "Juego nuevo" };
        games.Add(profile);
        ProfileList.SelectedItem = profile;
        ProfileList.ScrollIntoView(profile);
        EditorTabs.SelectedIndex = GAME_TAB;
        NameBox.Focus();
        NameBox.SelectAll();
    }

    private void DeleteProfile_Click(object sender, RoutedEventArgs e)
    {
        if (current is null || MessageBox.Show(this, $"¿Eliminar el perfil «{current.Name}»?",
            "Eliminar perfil", MessageBoxButton.YesNo, MessageBoxImage.Question, MessageBoxResult.No)
            != MessageBoxResult.Yes)
            return;

        int index = games.IndexOf(current);
        games.RemoveAt(index);
        if (games.Count > 0)
            ProfileList.SelectedIndex = Math.Min(index, games.Count - 1);

        QueueSave();
        SetFeedback("Perfil eliminado.");
    }

    private void Enabled_Changed(object sender, RoutedEventArgs e)
    {
        if (isRefreshing || current is null)
            return;

        bool isEnabled = EnabledBox.IsChecked == true;
        if (isEnabled && (current.Executable.Length == 0 ||
            games.Any(profile => profile != current && profile.Matches(current.Executable))))
        {
            EnabledBox.IsChecked = false;
            SetFeedback("Este ejecutable ya está habilitado en otro perfil o falta configurarlo.", true);
            return;
        }

        current.IsEnabled = isEnabled;
        QueueSave();
    }

    private void Name_LostFocus(object sender, KeyboardFocusChangedEventArgs e)
    {
        if (isRefreshing || current is null)
            return;

        string name = NameBox.Text.Trim();
        if (name.Length == 0)
            SetFeedback("Escribe un nombre para guardar el perfil.", true);
        else if (current.Name != name)
        {
            current.Name = name;
            QueueSave();
        }

        NameBox.Text = current.Name;
        UpdateProfileLabels();
    }

    private void Exe_LostFocus(object sender, KeyboardFocusChangedEventArgs e)
    {
        if (!isRefreshing && current is not null)
            SetExecutable(ExeBox.Text);
    }

    private void Browse_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new OpenFileDialog
        {
            Title = "Elegir ejecutable del juego",
            Filter = "Aplicaciones de Windows (*.exe)|*.exe",
            CheckFileExists = true
        };
        if (dialog.ShowDialog(this) == true)
            SetExecutable(Path.GetFileName(dialog.FileName));
    }

    private void SetExecutable(string value)
    {
        if (current is null)
            return;

        if (!GameProfile.TryExecutable(value, out string executable))
            SetFeedback("Escribe solo el nombre del ejecutable con extensión .exe.", true);
        else if (current.IsEnabled && games.Any(profile => profile != current && profile.Matches(executable)))
            SetFeedback("Ese ejecutable ya está habilitado en otro perfil.", true);
        else if (current.Executable != executable)
        {
            current.Executable = executable;
            if (executable.Length == 0)
                EnabledBox.IsChecked = false;

            QueueSave();
        }

        ExeBox.Text = current.Executable;
        UpdateProfileLabels();
    }

    private void Field_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key != Key.Enter)
            return;

        ((UIElement)sender).MoveFocus(new TraversalRequest(FocusNavigationDirection.Next));
        e.Handled = true;
    }

    private void Import_Click(object sender, RoutedEventArgs e) => ImportCode();

    private void CodeBox_KeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key != Key.Enter)
            return;

        ImportCode();
        e.Handled = true;
    }

    private void ImportCode()
    {
        if (!ValorantCode.TryImport(CodeBox.Text, out Crosshair shape, out string message))
        {
            SetFeedback(message, true);
            return;
        }

        ApplyShape(shape, true);
        SetFeedback(message);
    }

    private void Copy_Click(object sender, RoutedEventArgs e)
    {
        if (current is null)
            return;

        try
        {
            Clipboard.SetText(ValorantCode.Export(current.Shape));
            SetFeedback("Código de la mira principal copiado.");
        }
        catch (ExternalException error)
        {
            Trace.TraceError(error.ToString());
            SetFeedback("El portapapeles está ocupado. Vuelve a intentar.", true);
        }
    }

    private void Pause_Click(object sender, RoutedEventArgs e) => overlay.TogglePause();

    private void Test_Click(object sender, RoutedEventArgs e)
    {
        if (current is not null && source is not null)
            overlay.ToggleTest(current, source.Handle);
    }

    private void ShowOverlayStatus(string label)
    {
        HeaderStatus.Text = label;
        PauseButton.Content = overlay.IsPaused ? "Reanudar overlay" : "Pausar overlay";
        TestButton.Content = overlay.IsTesting ? "Detener prueba" : "Probar en escritorio";
    }

    private void QueueSave()
    {
        isDirty = true;
        saveTimer.Stop();
        saveTimer.Start();
        overlay.Update();
    }

    private void SaveProfiles()
    {
        saveTimer.Stop();
        if (!isDirty)
            return;

        settings.Games = games.ToList();
        isDirty = !store.Save(settings);
        if (isDirty)
            SetFeedback("No se pudieron guardar los cambios del perfil.", true);
    }

    private void SetFeedback(string message, bool isError = false)
    {
        Feedback.Text = message;
        Feedback.ToolTip = message;
        Feedback.Foreground = isError ? Brushes.Orange : (Brush)FindResource("Muted");
    }
}
