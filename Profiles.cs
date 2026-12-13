using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Text.Json;

namespace MiraLibre;

public sealed class GameProfile : INotifyPropertyChanged
{
    public const int MAX_NAME = 36;
    public const int MAX_EXE = 128;

    private string name = "";
    private bool isEnabled;

    public event PropertyChangedEventHandler? PropertyChanged;

    public Guid Id { get; set; } = Guid.NewGuid();
    public string Name
    {
        get => name;
        set
        {
            name = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(Name)));
        }
    }

    public string Executable { get; set; } = "";
    public bool IsEnabled
    {
        get => isEnabled;
        set
        {
            isEnabled = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(IsEnabled)));
        }
    }

    public Crosshair Shape { get; set; } = Crosshair.Compact;
    public double Scale { get; set; } = 1;
    public double Opacity { get; set; } = 1;
    public int OffsetX { get; set; }
    public int OffsetY { get; set; }

    public static List<GameProfile> Defaults() =>
    [
        new() { Name = "ROB RUN", Executable = "ROB RUN.exe" },
        new() { Name = "Rust", Executable = "RustClient.exe", Shape = Crosshair.Dot },
        new() { Name = "Fortnite", Executable = "FortniteClient-Win64-Shipping.exe", Shape = Crosshair.Wide }
    ];

    public static bool TryExecutable(string? input, out string executable)
    {
        executable = (input ?? "").Trim();
        if (executable.Length == 0)
            return true;

        if (executable.Length > MAX_EXE || executable.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0)
            return false;

        return executable.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) && executable.Length > ".exe".Length;
    }

    public bool Normalize()
    {
        if (string.IsNullOrWhiteSpace(Name))
            return false;

        Name = Name.Trim();
        if (Name.Length > MAX_NAME)
            Name = Name[..MAX_NAME];

        Shape = (Shape ?? Crosshair.Compact).Normalize();
        Scale = double.IsFinite(Scale) ? Math.Clamp(Scale, Crosshair.MIN_SCALE, Crosshair.MAX_SCALE) : 1;
        Opacity = Crosshair.NormalizeOpacity(Opacity);
        OffsetX = Math.Clamp(OffsetX, -Crosshair.MAX_OFFSET, Crosshair.MAX_OFFSET);
        OffsetY = Math.Clamp(OffsetY, -Crosshair.MAX_OFFSET, Crosshair.MAX_OFFSET);
        if (!TryExecutable(Executable, out string executable))
            executable = "";

        Executable = executable;
        IsEnabled = IsEnabled && Executable.Length > 0;
        return true;
    }

    public bool Matches(string name) =>
        IsEnabled && string.Equals(Executable, name, StringComparison.OrdinalIgnoreCase);
}

internal sealed class ProfileSettings
{
    public Guid SelectedId { get; set; }
    public List<GameProfile> Games { get; set; } = [];
}

internal sealed class ProfileStore(string file)
{
    public const int MAX_PROFILES = 64;
    private const long MAX_FILE_SIZE = 1024 * 1024;
    private static readonly JsonSerializerOptions JsonOptions = new() { WriteIndented = true };

    public static ProfileStore Local() => new(Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "MiraLibre", "perfiles.json"));

    public ProfileSettings Load(out string message)
    {
        message = "";
        if (!File.Exists(file))
            return Defaults();

        try
        {
            if (new FileInfo(file).Length > MAX_FILE_SIZE)
                throw new InvalidDataException("El archivo de perfiles excede el tamaño permitido.");

            using var stream = File.OpenRead(file);
            var settings = JsonSerializer.Deserialize<ProfileSettings>(stream)
                ?? throw new InvalidDataException("El archivo de perfiles está vacío.");
            Normalize(settings);
            return settings;
        }
        catch (Exception error) when (error is IOException or JsonException or UnauthorizedAccessException
            or InvalidDataException)
        {
            Trace.TraceError(error.ToString());
            message = PreserveDamagedFile()
                ? "Se restauraron los perfiles iniciales. Se conservó una copia del archivo anterior."
                : "Se restauraron los perfiles iniciales. No se pudo respaldar el archivo anterior.";
            return Defaults();
        }
    }

    private static void Normalize(ProfileSettings settings)
    {
        var profiles = new List<GameProfile>();
        var ids = new HashSet<Guid>();
        var executables = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var profile in (settings.Games ?? []).Take(MAX_PROFILES))
        {
            if (profile is null || !profile.Normalize())
                continue;

            if (profile.Id == Guid.Empty || !ids.Add(profile.Id))
            {
                profile.Id = Guid.NewGuid();
                ids.Add(profile.Id);
            }

            if (profile.IsEnabled && !executables.Add(profile.Executable))
                profile.IsEnabled = false;

            profiles.Add(profile);
        }

        settings.Games = profiles;
    }

    public bool Save(ProfileSettings settings)
    {
        string temporary = file + ".tmp";
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(file)!);
            File.WriteAllText(temporary, JsonSerializer.Serialize(settings, JsonOptions));
            File.Move(temporary, file, overwrite: true);
            return true;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Trace.TraceError(error.ToString());
            return false;
        }
    }

    private bool PreserveDamagedFile()
    {
        try
        {
            File.Copy(file, file + "." + Guid.NewGuid().ToString("N") + ".bak");
            return true;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Trace.TraceError(error.ToString());
            return false;
        }
    }

    private static ProfileSettings Defaults() => new() { Games = GameProfile.Defaults() };
}
