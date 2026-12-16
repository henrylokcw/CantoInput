using System.Text.Json;
using System.Text.Json.Serialization;

namespace CantoInput.Settings.Services;

public sealed class CantoConfig
{
    [JsonPropertyName("page_size")]
    public int PageSize { get; set; } = 5;

    [JsonPropertyName("show_jyutping_hint")]
    public bool ShowJyutpingHint { get; set; } = true;

    [JsonPropertyName("full_width_punctuation")]
    public bool FullWidthPunctuation { get; set; } = true;

    [JsonPropertyName("fuzzy_n_l")]
    public bool FuzzyNL { get; set; } = true;

    [JsonPropertyName("fuzzy_ng_zero")]
    public bool FuzzyNgZero { get; set; } = true;

    [JsonPropertyName("fuzzy_gw_g")]
    public bool FuzzyGwG { get; set; } = false;

    [JsonPropertyName("fuzzy_final_n_ng")]
    public bool FuzzyFinalNNg { get; set; } = false;

    [JsonPropertyName("shift_toggle_mode")]
    public bool ShiftToggleMode { get; set; } = true;

    [JsonPropertyName("smart_english")]
    public bool SmartEnglish { get; set; } = true;

    [JsonPropertyName("enable_user_learning")]
    public bool EnableUserLearning { get; set; } = true;

    [JsonPropertyName("candidate_orientation")]
    public string CandidateOrientation { get; set; } = "horizontal";

    [JsonPropertyName("theme")]
    public string Theme { get; set; } = "system";

    [JsonPropertyName("font_size")]
    public int FontSize { get; set; } = 15;

    [JsonPropertyName("auto_check_updates")]
    public bool AutoCheckUpdates { get; set; } = true;
}

public static class ConfigService
{
    private static readonly JsonSerializerOptions JsonOpts = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true
    };

    public static string ConfigDir =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "CantoInput");

    public static string ConfigPath => Path.Combine(ConfigDir, "config.json");
    public static string UserFreqPath => Path.Combine(ConfigDir, "user_freq.tsv");

    public static CantoConfig Load()
    {
        try
        {
            if (File.Exists(ConfigPath))
            {
                var json = File.ReadAllText(ConfigPath);
                return JsonSerializer.Deserialize<CantoConfig>(json, JsonOpts) ?? new CantoConfig();
            }
        }
        catch
        {
            // Fall back to defaults if file is corrupt
        }
        return new CantoConfig();
    }

    public static void Save(CantoConfig config)
    {
        Directory.CreateDirectory(ConfigDir);
        var json = JsonSerializer.Serialize(config, JsonOpts);
        File.WriteAllText(ConfigPath, json);
    }

    public static void ClearUserHistory()
    {
        if (File.Exists(UserFreqPath))
        {
            File.Delete(UserFreqPath);
        }
    }
}
