using System.Windows;
using System.Windows.Media;

namespace MiraLibre;

public sealed class ReticleView : FrameworkElement
{
    private const double GRID_INTERVAL = 24;
    private const double PREVIEW_ZOOM = 5;
    private const double SAFE_PREVIEW_MARGIN = 0.44;
    private static readonly Pen GridPen = CreatePen(Color.FromRgb(37, 53, 70));
    private static readonly Pen AxisPen = CreatePen(Color.FromRgb(52, 74, 91));
    private static readonly Brush PreviewBackground = CreateBrush(Color.FromRgb(16, 26, 41), 1);
    private Crosshair shape = Crosshair.Compact;
    private double scale = 1;
    private double opacity = 1;
    private bool hasGrid;

    public void Apply(Crosshair nextShape, double nextScale, double nextOpacity, bool showGrid)
    {
        if (shape == nextShape && scale == nextScale && opacity == nextOpacity && hasGrid == showGrid)
            return;

        shape = nextShape;
        scale = nextScale;
        opacity = nextOpacity;
        hasGrid = showGrid;
        InvalidateVisual();
    }

    protected override void OnDpiChanged(DpiScale oldDpi, DpiScale newDpi)
    {
        base.OnDpiChanged(oldDpi, newDpi);
        InvalidateVisual();
    }

    protected override void OnRender(DrawingContext drawing)
    {
        base.OnRender(drawing);
        var center = new Point(RenderSize.Width / 2, RenderSize.Height / 2);
        if (hasGrid)
            DrawGrid(drawing, center);

        var dpi = VisualTreeHelper.GetDpi(this);
        double zoom = hasGrid ? GetPreviewZoom() : scale / dpi.DpiScaleX;
        double zoomY = hasGrid ? zoom : scale / dpi.DpiScaleY;
        drawing.PushTransform(new MatrixTransform(zoom, 0, 0, zoomY, center.X, center.Y));
        drawing.PushOpacity(opacity);
        DrawShape(drawing);
        drawing.Pop();
        drawing.Pop();
    }

    private double GetPreviewZoom()
    {
        int inner = Reach(shape.Inner);
        int outer = Reach(shape.Outer);
        double reach = Math.Max(Math.Max(inner, outer), shape.HasDot ? shape.DotThickness / 2.0 : 0);
        reach += shape.HasOutline ? shape.OutlineThickness : 0;
        double available = Math.Min(RenderSize.Width, RenderSize.Height) * SAFE_PREVIEW_MARGIN;
        return Math.Min(PREVIEW_ZOOM * scale, available / Math.Max(reach, 1));
    }

    private void DrawShape(DrawingContext drawing)
    {
        var marks = new List<(Rect Area, double Opacity)>();
        AddLines(marks, shape.Outer);
        AddLines(marks, shape.Inner);
        if (shape.HasDot && shape.DotThickness > 0 && shape.DotOpacity > 0)
        {
            double half = shape.DotThickness / 2.0;
            marks.Add((new Rect(-half, -half, shape.DotThickness, shape.DotThickness), shape.DotOpacity));
        }

        if (shape.HasOutline && shape.OutlineThickness > 0 && shape.OutlineOpacity > 0)
        {
            var outline = new GeometryGroup { FillRule = FillRule.Nonzero };
            foreach (var mark in marks)
                outline.Children.Add(new RectangleGeometry(mark.Area.Inflated(shape.OutlineThickness)));

            drawing.DrawGeometry(CreateBrush(Colors.Black, shape.OutlineOpacity), null, outline);
        }

        foreach (var mark in marks)
            drawing.DrawRectangle(CreateBrush(shape.Color, mark.Opacity), null, mark.Area);
    }

    private void DrawGrid(DrawingContext drawing, Point center)
    {
        drawing.DrawRectangle(PreviewBackground, null, new Rect(RenderSize));
        drawing.PushClip(new RectangleGeometry(new Rect(RenderSize)));
        for (double x = center.X % GRID_INTERVAL; x < RenderSize.Width; x += GRID_INTERVAL)
            drawing.DrawLine(GridPen, new Point(x, 0), new Point(x, RenderSize.Height));

        for (double y = center.Y % GRID_INTERVAL; y < RenderSize.Height; y += GRID_INTERVAL)
            drawing.DrawLine(GridPen, new Point(0, y), new Point(RenderSize.Width, y));

        drawing.DrawLine(AxisPen, new Point(center.X, 0), new Point(center.X, RenderSize.Height));
        drawing.DrawLine(AxisPen, new Point(0, center.Y), new Point(RenderSize.Width, center.Y));
        drawing.Pop();
    }

    private static int Reach(LineStyle lines) =>
        lines.IsVisible ? lines.Gap + Math.Max(lines.Length, lines.IsIndependent ? lines.VerticalLength : 0) : 0;

    private static void AddLines(List<(Rect, double)> marks, LineStyle lines)
    {
        if (!lines.IsVisible || lines.Thickness == 0 || lines.Opacity == 0)
            return;

        double half = lines.Thickness / 2.0;
        int length = lines.Length;
        int vertical = lines.IsIndependent ? lines.VerticalLength : length;
        if (length > 0)
        {
            marks.Add((new Rect(-lines.Gap - length, -half, length, lines.Thickness), lines.Opacity));
            marks.Add((new Rect(lines.Gap, -half, length, lines.Thickness), lines.Opacity));
        }

        if (vertical > 0)
        {
            marks.Add((new Rect(-half, -lines.Gap - vertical, lines.Thickness, vertical), lines.Opacity));
            marks.Add((new Rect(-half, lines.Gap, lines.Thickness, vertical), lines.Opacity));
        }
    }

    private static Pen CreatePen(Color color)
    {
        var pen = new Pen(CreateBrush(color, 1), 1);
        pen.Freeze();
        return pen;
    }

    private static Brush CreateBrush(Color color, double opacity)
    {
        var brush = new SolidColorBrush(color) { Opacity = opacity };
        brush.Freeze();
        return brush;
    }
}

internal static class RectExtensions
{
    public static Rect Inflated(this Rect area, double amount)
    {
        area.Inflate(amount, amount);
        return area;
    }
}
