using System;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media.Animation;
using System.Windows.Shapes;
using System.Windows.Threading;

namespace CopyGlow;

public partial class FeedbackWindow : Window
{
    private readonly double sizeDip;
    private readonly nint hwnd;
    private readonly DispatcherTimer lifetime = new() { Interval = TimeSpan.FromMilliseconds(650) };

    public FeedbackWindow()
    {
        InitializeComponent();
        sizeDip = Width;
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
        if (!Native.PositionUnderCursor(hwnd, sizeDip)) return;

        lifetime.Stop();
        // Clear the previous opacity before the new fade's delayed start.
        Badge.BeginAnimation(OpacityProperty, null);
        bool animate = SystemParameters.ClientAreaAnimation;
        Check.BeginAnimation(Shape.StrokeDashOffsetProperty, animate
            ? new DoubleAnimation(8, 0, TimeSpan.FromMilliseconds(175)) : null);
        if (animate)
        {
            Badge.BeginAnimation(OpacityProperty, new DoubleAnimation(1, 0, TimeSpan.FromMilliseconds(180))
            {
                BeginTime = lifetime.Interval - TimeSpan.FromMilliseconds(180)
            });
        }
        if (!IsVisible) Show();
        lifetime.Start();
    }
}
