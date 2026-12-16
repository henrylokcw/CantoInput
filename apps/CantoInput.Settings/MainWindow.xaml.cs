using CantoInput.Settings.Services;
using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using WinRT.Interop;

namespace CantoInput.Settings;

public sealed partial class MainWindow : Window
{
    private readonly CantoConfig _config;
    private bool _loading = true;
    private UpdateInfo? _latestUpdate;

    public MainWindow()
    {
        InitializeComponent();

        // Apply authentic Windows 11 Mica backdrop & extended titlebar
        try
        {
            SystemBackdrop = new MicaBackdrop();
        }
        catch { }

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);

        ConfigureWindowSizeAndIcon();
        LoadBrandImages();

        _config = ConfigService.Load();
        PopulateControls();
        ApplyTheme(_config.Theme);

        if (NavView.MenuItems.Count > 0)
        {
            NavView.SelectedItem = NavView.MenuItems[0];
        }

        VersionText.Text = $"Version {UpdateService.GetCurrentVersionString()} • Rust TSF + WinUI 3";
        _loading = false;
    }

    private void LoadBrandImages()
    {
        try
        {
            var pngPath = Path.Combine(AppContext.BaseDirectory, "Assets", "CantoInput.png");
            if (File.Exists(pngPath))
            {
                var uri = new Uri(pngPath);
                TitleBarIcon.Source = new BitmapImage(uri);
                AboutLogoImage.Source = new BitmapImage(uri);
            }
        }
        catch { }
    }

    private void ConfigureWindowSizeAndIcon()
    {
        var hwnd = WindowNative.GetWindowHandle(this);
        var windowId = Win32Interop.GetWindowIdFromWindow(hwnd);
        var appWindow = AppWindow.GetFromWindowId(windowId);
        appWindow.Resize(new Windows.Graphics.SizeInt32(940, 640));

        var icoPath = Path.Combine(AppContext.BaseDirectory, "Assets", "CantoInput.ico");
        if (File.Exists(icoPath))
        {
            appWindow.SetIcon(icoPath);
        }
    }

    private void PopulateControls()
    {
        SelectComboByTag(PageSizeCombo, _config.PageSize.ToString());
        ShowJyutpingToggle.IsOn = _config.ShowJyutpingHint;
        FullWidthPunctToggle.IsOn = _config.FullWidthPunctuation;
        ShiftToggleSwitch.IsOn = _config.ShiftToggleMode;
        SmartEnglishToggle.IsOn = _config.SmartEnglish;
        UserLearningToggle.IsOn = _config.EnableUserLearning;

        FuzzyNLToggle.IsOn = _config.FuzzyNL;
        FuzzyNgZeroToggle.IsOn = _config.FuzzyNgZero;
        FuzzyGwGToggle.IsOn = _config.FuzzyGwG;
        FuzzyFinalNNgToggle.IsOn = _config.FuzzyFinalNNg;

        SelectComboByTag(OrientationCombo, _config.CandidateOrientation);
        SelectComboByTag(ThemeCombo, _config.Theme);
        FontSizeSlider.Value = Math.Clamp(_config.FontSize, 12, 24);
        FontSizeLabel.Text = $"{_config.FontSize} px";
    }

    private static void SelectComboByTag(ComboBox combo, string tag)
    {
        foreach (var item in combo.Items)
        {
            if (item is ComboBoxItem cbi && string.Equals(cbi.Tag?.ToString(), tag, StringComparison.OrdinalIgnoreCase))
            {
                combo.SelectedItem = cbi;
                return;
            }
        }
        if (combo.Items.Count > 0)
        {
            combo.SelectedIndex = 0;
        }
    }

    private void ApplyTheme(string theme)
    {
        RootGrid.RequestedTheme = theme switch
        {
            "dark" => ElementTheme.Dark,
            "light" => ElementTheme.Light,
            _ => ElementTheme.Default
        };
    }

    private void NavView_SelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (GeneralPage is null || FuzzyPage is null || AppearancePage is null || UpdatesPage is null)
            return;
        if (args.SelectedItemContainer?.Tag is not string tag)
            return;

        GeneralPage.Visibility = tag == "general" ? Visibility.Visible : Visibility.Collapsed;
        FuzzyPage.Visibility = tag == "fuzzy" ? Visibility.Visible : Visibility.Collapsed;
        AppearancePage.Visibility = tag == "appearance" ? Visibility.Visible : Visibility.Collapsed;
        UpdatesPage.Visibility = tag == "updates" ? Visibility.Visible : Visibility.Collapsed;
    }

    private void SettingChanged(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        SaveCurrentConfig();
    }

    private void FontSizeSlider_ValueChanged(object sender, RangeBaseValueChangedEventArgs e)
    {
        if (_loading) return;
        var val = (int)Math.Round(e.NewValue);
        FontSizeLabel.Text = $"{val} px";
        SaveCurrentConfig();
    }

    private void SaveCurrentConfig()
    {
        if (PageSizeCombo.SelectedItem is ComboBoxItem psi && int.TryParse(psi.Tag?.ToString(), out var ps))
            _config.PageSize = ps;

        _config.ShowJyutpingHint = ShowJyutpingToggle.IsOn;
        _config.FullWidthPunctuation = FullWidthPunctToggle.IsOn;
        _config.ShiftToggleMode = ShiftToggleSwitch.IsOn;
        _config.SmartEnglish = SmartEnglishToggle.IsOn;
        _config.EnableUserLearning = UserLearningToggle.IsOn;

        _config.FuzzyNL = FuzzyNLToggle.IsOn;
        _config.FuzzyNgZero = FuzzyNgZeroToggle.IsOn;
        _config.FuzzyGwG = FuzzyGwGToggle.IsOn;
        _config.FuzzyFinalNNg = FuzzyFinalNNgToggle.IsOn;

        if (OrientationCombo.SelectedItem is ComboBoxItem oi && oi.Tag is string orient)
            _config.CandidateOrientation = orient;

        if (ThemeCombo.SelectedItem is ComboBoxItem ti && ti.Tag is string theme)
        {
            _config.Theme = theme;
            ApplyTheme(theme);
        }

        _config.FontSize = (int)Math.Round(FontSizeSlider.Value);

        ConfigService.Save(_config);
    }

    private void ClearHistoryButton_Click(object sender, RoutedEventArgs e)
    {
        ConfigService.ClearUserHistory();
        if (sender is Button btn)
        {
            btn.Content = "Cleared";
        }
    }

    private async void CheckUpdatesBtn_Click(object sender, RoutedEventArgs e)
    {
        CheckUpdatesBtn.IsEnabled = false;
        CheckUpdatesBtn.Content = "Checking...";
        UpdateInfoBar.IsOpen = false;
        UpdateActionCard.Visibility = Visibility.Collapsed;

        try
        {
            _latestUpdate = await UpdateService.CheckForUpdatesAsync();
            if (_latestUpdate.UpdateAvailable)
            {
                UpdateInfoBar.Severity = InfoBarSeverity.Success;
                UpdateInfoBar.Title = $"CantoInput v{_latestUpdate.LatestVersion} is available!";
                UpdateInfoBar.Message = $"You are currently running v{_latestUpdate.CurrentVersion}.";
                UpdateInfoBar.IsOpen = true;

                UpdateHeadline.Text = $"What's new in v{_latestUpdate.LatestVersion}";
                ReleaseNotesText.Text = string.IsNullOrWhiteSpace(_latestUpdate.ReleaseNotes)
                    ? "Includes latest Cantonese engine, UI improvements, and bug fixes."
                    : _latestUpdate.ReleaseNotes;
                InstallUpdateBtn.IsEnabled = !string.IsNullOrEmpty(_latestUpdate.InstallerUrl);
                UpdateActionCard.Visibility = Visibility.Visible;
            }
            else
            {
                UpdateInfoBar.Severity = InfoBarSeverity.Informational;
                UpdateInfoBar.Title = "You're up to date";
                UpdateInfoBar.Message = $"CantoInput v{_latestUpdate.CurrentVersion} is the latest version.";
                UpdateInfoBar.IsOpen = true;
            }
        }
        catch (Exception ex)
        {
            UpdateInfoBar.Severity = InfoBarSeverity.Error;
            UpdateInfoBar.Title = "Could not check for updates";
            UpdateInfoBar.Message = ex.Message;
            UpdateInfoBar.IsOpen = true;
        }
        finally
        {
            CheckUpdatesBtn.IsEnabled = true;
            CheckUpdatesBtn.Content = "Check for updates";
        }
    }

    private async void InstallUpdateBtn_Click(object sender, RoutedEventArgs e)
    {
        if (_latestUpdate?.InstallerUrl is not string url)
            return;

        InstallUpdateBtn.IsEnabled = false;
        InstallUpdateBtn.Content = "Downloading update...";
        DownloadProgressBar.Visibility = Visibility.Visible;
        DownloadProgressBar.Value = 0;

        try
        {
            var progress = new Progress<double>(pct =>
            {
                DownloadProgressBar.Value = pct;
            });
            await UpdateService.DownloadAndInstallAsync(url, progress);

            UpdateInfoBar.Severity = InfoBarSeverity.Success;
            UpdateInfoBar.Title = "Updating CantoInput...";
            UpdateInfoBar.Message = "The installer is applying the update. CantoInput will restart automatically.";
            UpdateInfoBar.IsOpen = true;
            Application.Current.Exit();
        }
        catch (Exception ex)
        {
            UpdateInfoBar.Severity = InfoBarSeverity.Error;
            UpdateInfoBar.Title = "Update failed";
            UpdateInfoBar.Message = ex.Message;
            UpdateInfoBar.IsOpen = true;
            InstallUpdateBtn.IsEnabled = true;
            InstallUpdateBtn.Content = "Download & Update CantoInput";
            DownloadProgressBar.Visibility = Visibility.Collapsed;
        }
    }
}
