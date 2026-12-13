using System.Globalization;
using System.Text;
using System.Windows.Media;

namespace MiraLibre;

public sealed record LineStyle(bool IsVisible, int Length, int VerticalLength, bool IsIndependent,
    int Thickness, int Gap, double Opacity)
{
    public static readonly LineStyle InnerDefault = new(true, 6, 6, false, 2, 3, 0.8);
    public static readonly LineStyle OuterDefault = new(true, 2, 2, false, 2, 10, 0.35);

    public LineStyle Normalize(int maxLength, int maxGap) => this with
    {
        Length = Math.Clamp(Length, 0, maxLength),
        VerticalLength = Math.Clamp(VerticalLength, 0, maxLength),
        Thickness = Math.Clamp(Thickness, 0, Crosshair.MAX_LINE_THICKNESS),
        Gap = Math.Clamp(Gap, 0, maxGap),
        Opacity = Crosshair.NormalizeOpacity(Opacity)
    };
}

public sealed record Crosshair
{
    public const int MAX_INNER_LENGTH = 20;
    public const int MAX_INNER_GAP = 20;
    public const int MAX_OUTER_LENGTH = 10;
    public const int MAX_OUTER_GAP = 40;
    public const int MAX_LINE_THICKNESS = 10;
    public const int MAX_DOT_THICKNESS = 6;
    public const int MAX_OUTLINE_THICKNESS = 6;
    public const double MIN_SCALE = 0.5;
    public const double MAX_SCALE = 3;
    public const int MAX_OFFSET = 200;

    public string Hex { get; init; } = "FFFFFF";
    public bool HasOutline { get; init; } = true;
    public int OutlineThickness { get; init; } = 1;
    public double OutlineOpacity { get; init; } = 0.5;
    public bool HasDot { get; init; }
    public int DotThickness { get; init; } = 2;
    public double DotOpacity { get; init; } = 1;
    public LineStyle Inner { get; init; } = LineStyle.InnerDefault;
    public LineStyle Outer { get; init; } = LineStyle.OuterDefault;

    public static readonly Crosshair Compact = new()
    {
        Hex = "00F5D4",
        HasOutline = false,
        Inner = new(true, 4, 4, false, 2, 3, 1),
        Outer = LineStyle.OuterDefault with { IsVisible = false }
    };

    public static readonly Crosshair Dot = Compact with
    {
        Hex = "D5FF64",
        HasDot = true,
        HasOutline = true,
        DotThickness = 3,
        Inner = Compact.Inner with { IsVisible = false }
    };

    public static readonly Crosshair Wide = Compact with
    {
        Hex = "FFFFFF",
        HasOutline = true,
        Inner = new(true, 8, 8, false, 2, 5, 1)
    };

    public Crosshair Normalize() => this with
    {
        Hex = TryHex(Hex, out string color) ? color : "FFFFFF",
        OutlineThickness = Math.Clamp(OutlineThickness, 1, MAX_OUTLINE_THICKNESS),
        OutlineOpacity = NormalizeOpacity(OutlineOpacity),
        DotThickness = Math.Clamp(DotThickness, 1, MAX_DOT_THICKNESS),
        DotOpacity = NormalizeOpacity(DotOpacity),
        Inner = (Inner ?? LineStyle.InnerDefault).Normalize(MAX_INNER_LENGTH, MAX_INNER_GAP),
        Outer = (Outer ?? LineStyle.OuterDefault).Normalize(MAX_OUTER_LENGTH, MAX_OUTER_GAP)
    };

    public static double NormalizeOpacity(double value) =>
        double.IsFinite(value) ? Math.Clamp(value, 0, 1) : 1;

    public static bool TryHex(string? value, out string hex)
    {
        hex = (value ?? "").Trim().TrimStart('#').ToUpperInvariant();
        return hex.Length == 6 && hex.All(Uri.IsHexDigit);
    }

    public Color Color
    {
        get
        {
            int rgb = int.Parse(Hex, NumberStyles.HexNumber, CultureInfo.InvariantCulture);
            return Color.FromRgb((byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);
        }
    }
}

public static class ValorantCode
{
    public const int MAX_CODE_LENGTH = 4096;
    private const string PRIMARY = "P";
    private static readonly string[] Palette =
        ["FFFFFF", "00FF00", "7FFF00", "DFFF00", "FFFF00", "00FFFF", "FF00FF", "FF0000"];
    private static readonly string[] Sections = [PRIMARY, "A", "S"];

    public static bool TryImport(string? input, out Crosshair shape, out string message)
    {
        shape = new Crosshair();
        message = "Pega un código de Valorant que empiece con 0 y contenga la sección P.";
        if (string.IsNullOrWhiteSpace(input) || input.Length > MAX_CODE_LENGTH)
            return false;

        var parts = input.Trim().TrimEnd(';').Split(';', StringSplitOptions.TrimEntries);
        if (!TryReadPrimary(parts, out var fields))
            return false;

        try
        {
            shape = ReadShape(fields);
        }
        catch (FormatException error)
        {
            message = error.Message;
            return false;
        }

        message = "Mira principal importada.";
        return true;
    }

    private static bool TryReadPrimary(string[] parts, out Dictionary<string, string> fields)
    {
        fields = new(StringComparer.Ordinal);
        if (parts.Length < 2 || parts[0] != "0")
            return false;

        string section = "";
        var seen = new HashSet<string>(StringComparer.Ordinal);
        for (int index = 1; index < parts.Length;)
        {
            string key = parts[index++];
            if (Sections.Contains(key))
            {
                if (!seen.Add(key))
                    return false;

                section = key;
                continue;
            }

            if (index == parts.Length || key.Length == 0 || parts[index].Length == 0 ||
                Sections.Contains(parts[index]))
                return false;

            string value = parts[index++];
            if (section == PRIMARY && !fields.TryAdd(key, value))
                return false;
        }

        return seen.Contains(PRIMARY);
    }

    private static Crosshair ReadShape(Dictionary<string, string> fields)
    {
        var defaults = new Crosshair();
        int index = ReadInt(fields, "c", 0, Palette.Length);
        string hex = index == Palette.Length ? ReadCustomHex(fields) : Palette[index];
        return (defaults with
        {
            Hex = hex,
            HasOutline = ReadFlag(fields, "h", defaults.HasOutline),
            OutlineThickness = ReadInt(fields, "t", defaults.OutlineThickness, Crosshair.MAX_OUTLINE_THICKNESS),
            OutlineOpacity = ReadOpacity(fields, "o", defaults.OutlineOpacity),
            HasDot = ReadFlag(fields, "d", defaults.HasDot),
            DotThickness = ReadInt(fields, "z", defaults.DotThickness, Crosshair.MAX_DOT_THICKNESS),
            DotOpacity = ReadOpacity(fields, "a", defaults.DotOpacity),
            Inner = ReadLines(fields, "0", defaults.Inner, Crosshair.MAX_INNER_LENGTH, Crosshair.MAX_INNER_GAP),
            Outer = ReadLines(fields, "1", defaults.Outer, Crosshair.MAX_OUTER_LENGTH, Crosshair.MAX_OUTER_GAP)
        }).Normalize();
    }

    private static string ReadCustomHex(Dictionary<string, string> fields)
    {
        string color = fields.GetValueOrDefault("u", "").TrimStart('#');
        if (color.Length == 8 && color.All(Uri.IsHexDigit))
            color = color[..6];

        if (!Crosshair.TryHex(color, out string hex))
            throw new FormatException("El código tiene un color personalizado inválido.");

        return hex;
    }

    private static LineStyle ReadLines(Dictionary<string, string> fields, string prefix, LineStyle defaults,
        int maxLength, int maxGap) =>
        new(ReadFlag(fields, prefix + "b", defaults.IsVisible),
            ReadInt(fields, prefix + "l", defaults.Length, maxLength),
            ReadInt(fields, prefix + "v", defaults.VerticalLength, maxLength),
            ReadFlag(fields, prefix + "g", defaults.IsIndependent),
            ReadInt(fields, prefix + "t", defaults.Thickness, Crosshair.MAX_LINE_THICKNESS),
            ReadInt(fields, prefix + "o", defaults.Gap, maxGap),
            ReadOpacity(fields, prefix + "a", defaults.Opacity));

    private static double ReadNumber(Dictionary<string, string> fields, string key, double fallback,
        double max, bool isInteger)
    {
        if (!fields.TryGetValue(key, out string? value))
            return fallback;

        if (!double.TryParse(value, NumberStyles.AllowDecimalPoint, CultureInfo.InvariantCulture, out double number) ||
            !double.IsFinite(number) || number < 0 || number > max ||
            (isInteger && Math.Truncate(number) != number))
            throw new FormatException($"El valor «{key}» del código está fuera de rango.");

        return number;
    }

    private static int ReadInt(Dictionary<string, string> fields, string key, int fallback, int max) =>
        (int)ReadNumber(fields, key, fallback, max, true);

    private static bool ReadFlag(Dictionary<string, string> fields, string key, bool fallback) =>
        ReadInt(fields, key, fallback ? 1 : 0, 1) == 1;

    private static double ReadOpacity(Dictionary<string, string> fields, string key, double fallback) =>
        ReadNumber(fields, key, fallback, 1, false);

    public static string Export(Crosshair shape)
    {
        int index = Array.IndexOf(Palette, shape.Hex);
        var code = new StringBuilder("0;P");
        Add(code, "c", index < 0 ? Palette.Length : index);
        if (index < 0)
            code.Append(";u;").Append(shape.Hex).Append("FF;b;1");

        Add(code, "h", Flag(shape.HasOutline));
        Add(code, "t", shape.OutlineThickness);
        Add(code, "o", shape.OutlineOpacity);
        Add(code, "d", Flag(shape.HasDot));
        Add(code, "z", shape.DotThickness);
        Add(code, "a", shape.DotOpacity);
        Add(code, "f", 0);
        WriteLines(code, "0", shape.Inner);
        WriteLines(code, "1", shape.Outer);
        return code.ToString();
    }

    private static void WriteLines(StringBuilder code, string prefix, LineStyle lines)
    {
        Add(code, prefix + "b", Flag(lines.IsVisible));
        Add(code, prefix + "l", lines.Length);
        Add(code, prefix + "v", lines.VerticalLength);
        Add(code, prefix + "g", Flag(lines.IsIndependent));
        Add(code, prefix + "t", lines.Thickness);
        Add(code, prefix + "o", lines.Gap);
        Add(code, prefix + "a", lines.Opacity);
        Add(code, prefix + "m", 0);
        Add(code, prefix + "f", 0);
    }

    private static int Flag(bool value) => value ? 1 : 0;

    private static void Add(StringBuilder code, string key, double value) =>
        code.Append(';').Append(key).Append(';').Append(value.ToString("0.###", CultureInfo.InvariantCulture));
}
