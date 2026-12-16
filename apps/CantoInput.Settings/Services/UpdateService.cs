using System.Diagnostics;
using System.Net.Http.Headers;
using System.Reflection;
using System.Text.Json;

namespace CantoInput.Settings.Services;

public sealed class UpdateInfo
{
    public bool UpdateAvailable { get; init; }
    public string CurrentVersion { get; init; } = "0.1.0";
    public string LatestVersion { get; init; } = "0.1.0";
    public string ReleaseNotes { get; init; } = "";
    public string? InstallerUrl { get; init; }
    public string? ReleasePageUrl { get; init; }
}

public static class UpdateService
{
    private const string RepoOwner = "henrylokcw";
    private const string RepoName = "CantoInput";
    private const string LatestReleaseApi = $"https://api.github.com/repos/{RepoOwner}/{RepoName}/releases/latest";

    private static readonly HttpClient Http = CreateClient();

    private static HttpClient CreateClient()
    {
        var client = new HttpClient();
        client.DefaultRequestHeaders.UserAgent.Add(new ProductInfoHeaderValue("CantoInput", GetCurrentVersionString()));
        client.DefaultRequestHeaders.Accept.Add(new MediaTypeWithQualityHeaderValue("application/vnd.github+json"));
        client.Timeout = TimeSpan.FromSeconds(30);
        return client;
    }

    public static string GetCurrentVersionString()
    {
        var v = Assembly.GetExecutingAssembly().GetName().Version;
        return v is null ? "0.1.0" : $"{v.Major}.{v.Minor}.{v.Build}";
    }

    public static async Task<UpdateInfo> CheckForUpdatesAsync(CancellationToken ct = default)
    {
        var currentStr = GetCurrentVersionString();
        using var resp = await Http.GetAsync(LatestReleaseApi, ct);
        resp.EnsureSuccessStatusCode();

        await using var stream = await resp.Content.ReadAsStreamAsync(ct);
        using var doc = await JsonDocument.ParseAsync(stream, cancellationToken: ct);
        var root = doc.RootElement;

        var tagName = root.GetProperty("tag_name").GetString() ?? currentStr;
        var latestStr = tagName.TrimStart('v', 'V');
        var body = root.TryGetProperty("body", out var bodyEl) ? (bodyEl.GetString() ?? "") : "";
        var htmlUrl = root.TryGetProperty("html_url", out var urlEl) ? urlEl.GetString() : null;

        string? installerUrl = null;
        if (root.TryGetProperty("assets", out var assets) && assets.ValueKind == JsonValueKind.Array)
        {
            foreach (var asset in assets.EnumerateArray())
            {
                var name = asset.GetProperty("name").GetString() ?? "";
                if (name.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) &&
                    name.Contains("Setup", StringComparison.OrdinalIgnoreCase))
                {
                    installerUrl = asset.GetProperty("browser_download_url").GetString();
                    break;
                }
            }
        }

        var isNewer = CompareVersions(latestStr, currentStr) > 0;
        return new UpdateInfo
        {
            UpdateAvailable = isNewer,
            CurrentVersion = currentStr,
            LatestVersion = latestStr,
            ReleaseNotes = body,
            InstallerUrl = installerUrl,
            ReleasePageUrl = htmlUrl
        };
    }

    public static async Task DownloadAndInstallAsync(
        string installerUrl,
        IProgress<double>? progress = null,
        CancellationToken ct = default)
    {
        var tempDir = Path.Combine(Path.GetTempPath(), "CantoInputUpdate");
        Directory.CreateDirectory(tempDir);
        var installerPath = Path.Combine(tempDir, "CantoInputSetup-x64.exe");

        using (var resp = await Http.GetAsync(installerUrl, HttpCompletionOption.ResponseHeadersRead, ct))
        {
            resp.EnsureSuccessStatusCode();
            var total = resp.Content.Headers.ContentLength ?? -1L;
            await using var src = await resp.Content.ReadAsStreamAsync(ct);
            await using var dst = File.Create(installerPath);

            var buffer = new byte[81920];
            long copied = 0;
            int read;
            while ((read = await src.ReadAsync(buffer, ct)) > 0)
            {
                await dst.WriteAsync(buffer.AsMemory(0, read), ct);
                copied += read;
                if (total > 0)
                {
                    progress?.Report((double)copied / total * 100.0);
                }
            }
        }

        var fi = new FileInfo(installerPath);
        if (!fi.Exists || fi.Length < 100_000)
        {
            throw new InvalidOperationException("Downloaded installer appears incomplete or corrupted.");
        }

        progress?.Report(100.0);

        // Launch Inno Setup with /SILENT so the user sees native update progress,
        // and /UPDATE=1 so the installer restarts explorer.exe and relaunches Settings after updating.
        var psi = new ProcessStartInfo
        {
            FileName = installerPath,
            Arguments = "/SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS /UPDATE=1",
            UseShellExecute = true,
            Verb = "runas"
        };
        var proc = Process.Start(psi)
            ?? throw new InvalidOperationException("Failed to start the CantoInput installer.");

        // Give Windows UAC / child process a moment to detach cleanly before closing Settings
        await Task.Delay(500, ct);
        _ = proc;
    }

    private static int CompareVersions(string a, string b)
    {
        var va = Version.TryParse(NormalizeVersion(a), out var pa) ? pa : new Version(0, 0, 0);
        var vb = Version.TryParse(NormalizeVersion(b), out var pb) ? pb : new Version(0, 0, 0);
        return va.CompareTo(vb);
    }

    private static string NormalizeVersion(string v)
    {
        var clean = v.Split('-')[0].Trim();
        var parts = clean.Split('.');
        return parts.Length switch
        {
            1 => $"{parts[0]}.0.0",
            2 => $"{parts[0]}.{parts[1]}.0",
            _ => string.Join('.', parts.Take(3))
        };
    }
}
