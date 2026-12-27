using Microsoft.Win32;
using System;
using System.ComponentModel;
using System.IO;
using System.Security;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;

namespace CopyGlow;

public partial class SettingsWindow : Window
{
    private const string Preferences = @"HKEY_CURRENT_USER\Software\CopyGlow";
    private const string Personalize = @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    private readonly FeedbackWindow feedback;
    private nint hwnd;
    private bool listening;

    public SettingsWindow()
    {
        InitializeComponent();
        EnabledSwitch.IsChecked = ReadSetting(Preferences, "Enabled") is not 0;
        var choice = ReadSetting(Preferences, "Theme") switch
        {
            1 => LightTheme,
            2 => DarkTheme,
            _ => SystemTheme
        };
        choice.IsChecked = true;
        feedback = new FeedbackWindow();
    }

    private static object? ReadSetting(string path, string key)
    {
        try { return Registry.GetValue(path, key, null); }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or SecurityException)
        {
            return null;
        }
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        hwnd = new WindowInteropHelper(this).Handle;
        HwndSource.FromHwnd(hwnd).AddHook(WindowMessage);
        ApplyTheme();
        UpdateListener();
    }

    private nint WindowMessage(nint handle, int message, nint wParam, nint lParam, ref bool handled)
    {
        if (message == Native.WM_CLIPBOARDUPDATE && listening)
            feedback.Play();
        else if (message == Native.WM_DESTROY && listening)
            Native.RemoveClipboardFormatListener(handle);
        else if (message is Native.WM_SETTINGCHANGE or Native.WM_DWMCOLORIZATIONCOLORCHANGED)
            Dispatcher.InvokeAsync(ApplyTheme);
        return 0;
    }

    private void UpdateListener()
    {
        if (EnabledSwitch.IsChecked == true)
        {
            if (!listening) listening = Native.AddClipboardFormatListener(hwnd);
            Status.Text = listening ? "仅监听变化，不读取剪贴板内容" : "无法监听剪贴板变化，请重新开启提示";
        }
        else
        {
            if (listening) Native.RemoveClipboardFormatListener(hwnd);
            listening = false;
            feedback.Dismiss();
            Status.Text = "复制提示已暂停";
        }
    }

    private void PreferenceChanged(object sender, RoutedEventArgs e)
    {
        UpdateListener();
        ApplyTheme();
        try
        {
            Registry.SetValue(Preferences, "Enabled", EnabledSwitch.IsChecked == true ? 1 : 0);
            Registry.SetValue(Preferences, "Theme", LightTheme.IsChecked == true ? 1 : DarkTheme.IsChecked == true ? 2 : 0);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or SecurityException)
        {
            Status.Text = "无法保存设置";
        }
    }

    private void ApplyTheme()
    {
        bool dark = DarkTheme.IsChecked == true ||
            (SystemTheme.IsChecked == true && ReadSetting(Personalize, "AppsUseLightTheme") is 0);
        Native.SetTitleBarTheme(hwnd, dark);
        Color accent = SystemColors.AccentColor;
        Color surface = dark ? Color.FromRgb(25, 25, 28) : Colors.White;
        Color text = dark ? Color.FromRgb(244, 244, 246) : Color.FromRgb(27, 27, 31);
        void Brush(string key, Color color) => Application.Current.Resources[key] = new SolidColorBrush(color);
        Brush("Surface", Mix(surface, accent, .035));
        Brush("Text", text);
        Brush("Muted", Mix(text, surface, .35));
        Brush("Line", Mix(surface, text, .14));
        Brush("Track", Mix(surface, text, .07));
        Brush("Inactive", Mix(surface, text, .35));
        Brush("Accent", Mix(text, accent, .48));
        Brush("OnAccent", surface);
        Brush("Tint", Mix(surface, accent, .16));
        Brush("Hover", Mix(surface, accent, .26));
    }

    private static Color Mix(Color from, Color to, double fraction) => Color.FromRgb(
        (byte)(from.R + (to.R - from.R) * fraction),
        (byte)(from.G + (to.G - from.G) * fraction),
        (byte)(from.B + (to.B - from.B) * fraction));

    internal void Present()
    {
        Show();
        if (WindowState == WindowState.Minimized) WindowState = WindowState.Normal;
        Activate();
    }

    protected override void OnClosing(CancelEventArgs e)
    {
        e.Cancel = true;
        Hide();
        base.OnClosing(e);
    }

    private void Preview(object sender, RoutedEventArgs e) => feedback.Play();

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.Key == Key.Enter && Keyboard.Modifiers == ModifierKeys.Control)
        {
            feedback.Play();
            e.Handled = true;
        }
        base.OnKeyDown(e);
    }
}
