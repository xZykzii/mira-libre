using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;

namespace MiraLibre;

public partial class MainWindow
{
    private const int GAME_TAB = 2;
    private const double OPACITY_STEP = 0.05;
    private const double SCALE_STEP = 0.05;
    private const int SWATCH_SIZE = 28;
    private static readonly (string Name, string Hex)[] Palette =
    [
        ("Blanco", "FFFFFF"), ("Verde", "00FF00"), ("Cian", "00FFFF"),
        ("Lima", "D5FF64"), ("Amarillo", "FFFF00"), ("Rosa", "FF6CAE"), ("Rojo", "FF5555")
    ];

    private readonly List<Action<GameProfile>> readControls = [];

    private void BuildEditor()
    {
        foreach (var (colorName, hex) in Palette)
            AddSwatch(colorName, hex);

        AddCheck(ShapeControls, "Contorno", profile => profile.Shape.HasOutline,
            value => ChangeShape(shape => shape with { HasOutline = value }));
        AddSlider(ShapeControls, "Grosor de contorno", 1, Crosshair.MAX_OUTLINE_THICKNESS, 1, Pixels,
            profile => profile.Shape.OutlineThickness,
            value => ChangeShape(shape => shape with { OutlineThickness = (int)value }));
        AddSlider(ShapeControls, "Opacidad del contorno", 0, 1, OPACITY_STEP, Percent,
            profile => profile.Shape.OutlineOpacity,
            value => ChangeShape(shape => shape with { OutlineOpacity = value }));

        AddCheck(ShapeControls, "Punto central", profile => profile.Shape.HasDot,
            value => ChangeShape(shape => shape with { HasDot = value }));
        AddSlider(ShapeControls, "Tamaño del punto", 1, Crosshair.MAX_DOT_THICKNESS, 1, Pixels,
            profile => profile.Shape.DotThickness,
            value => ChangeShape(shape => shape with { DotThickness = (int)value }));
        AddSlider(ShapeControls, "Opacidad del punto", 0, 1, OPACITY_STEP, Percent,
            profile => profile.Shape.DotOpacity, value => ChangeShape(shape => shape with { DotOpacity = value }));

        AddLineEditor("Líneas internas", Crosshair.MAX_INNER_LENGTH, Crosshair.MAX_INNER_GAP,
            shape => shape.Inner, (shape, lines) => shape with { Inner = lines });
        AddLineEditor("Líneas externas", Crosshair.MAX_OUTER_LENGTH, Crosshair.MAX_OUTER_GAP,
            shape => shape.Outer, (shape, lines) => shape with { Outer = lines });
        AddPositionEditor();
    }

    private void AddLineEditor(string title, int maxLength, int maxGap, Func<Crosshair, LineStyle> read,
        Func<Crosshair, LineStyle, Crosshair> write)
    {
        void Edit(Func<LineStyle, LineStyle> change) => ChangeShape(shape => write(shape, change(read(shape))));
        LineStyle Lines(GameProfile profile) => read(profile.Shape);

        var expander = new Expander
        {
            Header = title,
            Foreground = (Brush)FindResource("Bright"),
            FontWeight = FontWeights.SemiBold,
            Margin = new Thickness(0, 8, 0, 0),
            Content = new StackPanel { Margin = new Thickness(8, 4, 2, 0) }
        };
        ShapeControls.Children.Add(expander);
        var panel = (StackPanel)expander.Content;
        panel.SetValue(TextElement.FontWeightProperty, FontWeights.Normal);
        AddCheck(panel, "Mostrar " + title.ToLowerInvariant(), profile => Lines(profile).IsVisible,
            value => Edit(lines => lines with { IsVisible = value }));
        AddSlider(panel, "Largo horizontal", 0, maxLength, 1, Pixels,
            profile => Lines(profile).Length, value => Edit(lines => lines with { Length = (int)value }));
        AddCheck(panel, "Largo vertical independiente", profile => Lines(profile).IsIndependent,
            value => ApplyShape(write(current!.Shape, Lines(current) with { IsIndependent = value }), true));
        var vertical = AddSlider(panel, "Largo vertical", 0, maxLength, 1, Pixels,
            profile => Lines(profile).VerticalLength, value => Edit(lines => lines with { VerticalLength = (int)value }));
        readControls.Add(profile => vertical.IsEnabled = Lines(profile).IsIndependent);
        AddSlider(panel, "Grosor", 0, Crosshair.MAX_LINE_THICKNESS, 1, Pixels,
            profile => Lines(profile).Thickness, value => Edit(lines => lines with { Thickness = (int)value }));
        AddSlider(panel, "Separación", 0, maxGap, 1, Pixels,
            profile => Lines(profile).Gap, value => Edit(lines => lines with { Gap = (int)value }));
        AddSlider(panel, "Opacidad", 0, 1, OPACITY_STEP, Percent,
            profile => Lines(profile).Opacity, value => Edit(lines => lines with { Opacity = value }));
    }

    private void AddPositionEditor()
    {
        AddSlider(PositionControls, "Escala", Crosshair.MIN_SCALE, Crosshair.MAX_SCALE, SCALE_STEP, Percent,
            profile => profile.Scale, value => UpdatePosition(profile => profile.Scale = value));
        AddSlider(PositionControls, "Opacidad general", 0, 1, OPACITY_STEP, Percent,
            profile => profile.Opacity, value => UpdatePosition(profile => profile.Opacity = value));
        AddSlider(PositionControls, "Desplazamiento horizontal", -Crosshair.MAX_OFFSET, Crosshair.MAX_OFFSET,
            1, Pixels, profile => profile.OffsetX, value => UpdatePosition(profile => profile.OffsetX = (int)value));
        AddSlider(PositionControls, "Desplazamiento vertical", -Crosshair.MAX_OFFSET, Crosshair.MAX_OFFSET,
            1, Pixels, profile => profile.OffsetY, value => UpdatePosition(profile => profile.OffsetY = (int)value));
    }

    private void AddSwatch(string name, string hex)
    {
        var button = new Button
        {
            Width = SWATCH_SIZE,
            Height = SWATCH_SIZE,
            Padding = new Thickness(0),
            Margin = new Thickness(0, 0, 6, 2),
            ToolTip = name,
            Background = new SolidColorBrush((Crosshair.Compact with { Hex = hex }).Color)
        };
        AutomationProperties.SetName(button, name);
        button.Click += (_, _) => ApplyShape(current!.Shape with { Hex = hex }, true);
        ColorPalette.Children.Add(button);
    }

    private void AddCheck(Panel panel, string label, Func<GameProfile, bool> read, Action<bool> write)
    {
        var check = new CheckBox { Content = label };
        void Changed(object sender, RoutedEventArgs e)
        {
            if (!isRefreshing && current is not null)
                write(check.IsChecked == true);
        }

        check.Checked += Changed;
        check.Unchecked += Changed;
        readControls.Add(profile => check.IsChecked = read(profile));
        panel.Children.Add(check);
    }

    private Slider AddSlider(Panel panel, string label, double minimum, double maximum, double step,
        Func<double, string> format, Func<GameProfile, double> read, Action<double> write)
    {
        var row = new DockPanel { Margin = new Thickness(0, 6, 0, 0) };
        var display = new TextBlock { Style = (Style)FindResource("Caption"), Text = format(minimum) };
        DockPanel.SetDock(display, Dock.Right);
        row.Children.Add(display);
        row.Children.Add(new TextBlock { Text = label, Style = (Style)FindResource("Label") });
        panel.Children.Add(row);
        var slider = new Slider
        {
            Minimum = minimum, Maximum = maximum, TickFrequency = step,
            SmallChange = step, LargeChange = step, IsSnapToTickEnabled = true,
            Margin = new Thickness(0, 1, 0, 2), Focusable = true
        };
        AutomationProperties.SetName(slider, label);
        slider.ValueChanged += (_, e) =>
        {
            if (!isRefreshing && current is not null)
            {
                display.Text = format(e.NewValue);
                write(e.NewValue);
            }
        };
        readControls.Add(profile =>
        {
            double value = read(profile);
            slider.Value = value;
            display.Text = format(value);
        });
        panel.Children.Add(slider);
        return slider;
    }

    private static string Pixels(double value) => $"{value:0} px";
    private static string Percent(double value) => $"{value * 100:0}%";

    private void ReadEditor()
    {
        bool wasRefreshing = isRefreshing;
        isRefreshing = true;
        try
        {
            if (current is null)
                return;

            HexBox.Text = "#" + current.Shape.Hex;
            foreach (var read in readControls)
                read(current);

            UpdatePreview();
        }
        finally
        {
            isRefreshing = wasRefreshing;
        }
    }

    private void UpdatePreview()
    {
        if (current is null)
            return;

        ColorSample.Background = new SolidColorBrush(current.Shape.Color);
        Preview.Apply(current.Shape, current.Scale, current.Opacity, true);
    }

    private void ChangeShape(Func<Crosshair, Crosshair> edit)
    {
        if (current is not null)
            ApplyShape(edit(current.Shape), false);
    }

    private void ApplyShape(Crosshair shape, bool refreshControls)
    {
        if (current is null)
            return;

        current.Shape = shape;
        if (refreshControls)
            ReadEditor();
        else
            UpdatePreview();

        QueueSave();
    }

    private void Color_LostFocus(object sender, KeyboardFocusChangedEventArgs e)
    {
        if (current is null || isRefreshing)
            return;

        if (Crosshair.TryHex(HexBox.Text, out string hex))
        {
            if (hex != current.Shape.Hex)
                ApplyShape(current.Shape with { Hex = hex }, true);

            HexBox.Text = "#" + current.Shape.Hex;
            return;
        }

        SetFeedback("Usa un color hexadecimal de seis dígitos.", true);
        HexBox.Text = "#" + current.Shape.Hex;
    }

    private void Compact_Click(object sender, RoutedEventArgs e) => ApplyShape(Crosshair.Compact, true);
    private void Dot_Click(object sender, RoutedEventArgs e) => ApplyShape(Crosshair.Dot, true);
    private void Wide_Click(object sender, RoutedEventArgs e) => ApplyShape(Crosshair.Wide, true);

    private void UpdatePosition(Action<GameProfile> change)
    {
        if (current is null)
            return;

        change(current);
        UpdatePreview();
        QueueSave();
    }

    private void ResetPosition_Click(object sender, RoutedEventArgs e)
    {
        UpdatePosition(profile =>
        {
            profile.Scale = 1;
            profile.Opacity = 1;
            profile.OffsetX = 0;
            profile.OffsetY = 0;
        });
        ReadEditor();
    }
}
