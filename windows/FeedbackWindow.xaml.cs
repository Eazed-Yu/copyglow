using System;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media.Animation;
using System.Windows.Shapes;
using System.Windows.Threading;

namespace CopyGlow;

public partial class FeedbackWindow : Window
{
    private readonly nint hwnd;
    private readonly DispatcherTimer lifetime = new() { Interval = TimeSpan.FromMilliseconds(650) };

    public FeedbackWindow()
    {
        InitializeComponent();
        hwnd = new WindowInteropHelper(this).EnsureHandle();
        Native.MakeClickThrough(hwnd);
        lifetime.Tick += (_, _) => Dismiss();
    }

    internal void Dismiss()
    {
        lifetime.Stop();
        Hide();
    }

    internal void Play()
    {
        if (!Native.PositionUnderCursor(hwnd, Width)) return;

        lifetime.Stop();
        // Replace both clocks on every update, including when motion was just disabled.
        bool animate = SystemParameters.ClientAreaAnimation;
        Check.BeginAnimation(Shape.StrokeDashOffsetProperty, animate
            ? new DoubleAnimation(8, 0, TimeSpan.FromMilliseconds(175)) : null);
        Badge.BeginAnimation(OpacityProperty, animate
            ? new DoubleAnimation(1, 0, TimeSpan.FromMilliseconds(180))
                { BeginTime = TimeSpan.FromMilliseconds(470) } : null);
        if (!IsVisible) Show();
        lifetime.Start();
    }
}
