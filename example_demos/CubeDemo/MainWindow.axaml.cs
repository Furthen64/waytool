using Avalonia.Controls;
using Avalonia.Interactivity;

namespace CubeDemo;

public partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();
        Viewport.Status = message => Renderer.Text = message;
        Viewport.FrameRendered = frame => FrameCounter.Text = $"Frame {frame}";
        SpeedSlider.ValueChanged += (_, e) =>
        {
            int percent = (int)e.NewValue;
            SpeedValue.Text = $"Speed: {percent}%";
            Viewport.Speed = percent / 100f;
        };
        RotationSlider.ValueChanged += (_, e) =>
        {
            int degrees = (int)e.NewValue;
            RotationValue.Text = $"Rotation: {degrees}°";
            Viewport.AxisTiltDegrees = degrees;
        };
    }

    private void ExitClick(object? sender, RoutedEventArgs e) => Close();

    // Theme buttons carry their index in Tag; the active one is reflected in
    // ThemeValue so a screenshot or accessibility readout shows the state.
    private void ThemeClick(object? sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: string tag } && int.TryParse(tag, out int index))
        {
            CubeView.CubeTheme theme = CubeView.Themes[index];
            Viewport.ActiveTheme = theme;
            ThemeValue.Text = $"Current theme: {theme.Name}";
        }
    }
}
