using System;
using System.Drawing;
using System.Threading;
using System.Windows;
using Forms = System.Windows.Forms;

namespace CopyGlow;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        using var reopen = new EventWaitHandle(false, EventResetMode.AutoReset,
            @"Local\com.eazedyu.copyglow.showSettings", out bool firstInstance);
        if (!firstInstance)
        {
            reopen.Set();
            return;
        }

        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
        var settings = new SettingsWindow();
        app.MainWindow = settings;
        var wait = ThreadPool.RegisterWaitForSingleObject(reopen,
            (_, _) => app.Dispatcher.InvokeAsync(settings.Present), null, Timeout.Infinite, false);

        using var menu = new Forms.ContextMenuStrip();
        menu.Items.Add("打开设置", null, (_, _) => settings.Present());
        menu.Items.Add(new Forms.ToolStripSeparator());
        menu.Items.Add("退出 CopyGlow", null, (_, _) => app.Shutdown());
        using var icon = Icon.ExtractAssociatedIcon(Environment.ProcessPath!);
        using var tray = new Forms.NotifyIcon
        {
            Icon = icon, Text = "CopyGlow", ContextMenuStrip = menu, Visible = true
        };
        tray.MouseClick += (_, args) =>
        {
            if (args.Button == Forms.MouseButtons.Left) settings.Present();
        };

        app.Run(settings);
        wait.Unregister(null);
    }
}
