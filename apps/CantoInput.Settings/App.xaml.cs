using CantoInput.Settings.Services;
using Microsoft.UI.Xaml;

namespace CantoInput.Settings;

public partial class App : Application
{
    private Window? _window;

    public App()
    {
        InitializeComponent();
        UnhandledException += OnUnhandledException;
    }

    private void OnUnhandledException(object sender, Microsoft.UI.Xaml.UnhandledExceptionEventArgs e)
    {
        try
        {
            Directory.CreateDirectory(ConfigService.ConfigDir);
            File.AppendAllText(
                Path.Combine(ConfigService.ConfigDir, "settings-error.log"),
                $"[{DateTime.Now:O}] {e.Exception}\n\n");
        }
        catch { }
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        _window = new MainWindow();
        _window.Activate();
    }
}
