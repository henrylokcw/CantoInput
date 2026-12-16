use crate::config::CantoConfig;
use crate::dict::CantoDict;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,
    pub jyutping: String,
    pub consumed_len: usize,
    pub score: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Cantonese,
    English,
}

pub struct CantoEngine {
    dict: CantoDict,
    config: CantoConfig,
    config_path: PathBuf,
    config_mtime: Option<SystemTime>,
    user_freq_path: PathBuf,
    user_freq: HashMap<String, u32>,
    mode: InputMode,
    input: String,
    candidates: Vec<Candidate>,
    page: usize,
    selected: usize,
}

impl CantoEngine {
    pub fn new(dict: CantoDict) -> Self {
        let config_path = CantoConfig::default_path();
        let config = CantoConfig::load_from(&config_path);
        let config_mtime = CantoConfig::file_mtime(&config_path);
        let user_freq_path = CantoConfig::default_dir().join("user_freq.tsv");
        let user_freq = load_user_freq(&user_freq_path);

        Self {
            dict,
            config,
            config_path,
            config_mtime,
            user_freq_path,
            user_freq,
            mode: InputMode::Cantonese,
            input: String::new(),
            candidates: Vec::new(),
            page: 0,
            selected: 0,
        }
    }

    pub fn with_config(dict: CantoDict, config: CantoConfig) -> Self {
        Self {
            dict,
            config,
            config_path: PathBuf::new(),
            config_mtime: None,
            user_freq_path: PathBuf::new(),
            user_freq: HashMap::new(),
            mode: InputMode::Cantonese,
            input: String::new(),
            candidates: Vec::new(),
            page: 0,
            selected: 0,
        }
    }

    /// Hot-reload `config.json` if modified by the WinUI 3 Settings app.
    pub fn reload_config_if_changed(&mut self) {
        if self.config_path.as_os_str().is_empty() {
            return;
        }
        let mtime = CantoConfig::file_mtime(&self.config_path);
        if mtime != self.config_mtime {
            self.config = CantoConfig::load_from(&self.config_path);
            self.config_mtime = mtime;
            if !self.input.is_empty() {
                self.recompute_candidates();
            }
        }
    }

    pub fn config(&self) -> &CantoConfig {
        &self.config
    }

    pub fn mode(&self) -> InputMode {
        self.mode
    }

    pub fn toggle_mode(&mut self) -> InputMode {
        self.mode = match self.mode {
            InputMode::Cantonese => InputMode::English,
            InputMode::English => InputMode::Cantonese,
        };
        if self.mode == InputMode::English {
            self.clear();
        }
        self.mode
    }

    pub fn set_mode(&mut self, mode: InputMode) {
        self.mode = mode;
        if mode == InputMode::English {
            self.clear();
        }
    }

    pub fn is_composing(&self) -> bool {
        !self.input.is_empty()
    }

    pub fn raw_input(&self) -> &str {
        &self.input
    }

    pub fn clear(&mut self) {
        self.input.clear();
        self.candidates.clear();
        self.page = 0;
        self.selected = 0;
    }

    pub fn push_char(&mut self, ch: char) -> bool {
        if ch.is_ascii_alphabetic()
            || (matches!(ch, '1'..='6') && !self.input.is_empty())
            || (matches!(ch, '\'' | '-' | '_') && !self.input.is_empty())
        {
            if self.input.len() < 48 {
                self.input.push(ch);
                self.page = 0;
                self.selected = 0;
                self.recompute_candidates();
            }
            true
        } else {
            false
        }
    }

    pub fn backspace(&mut self) -> bool {
        if self.input.pop().is_some() {
            self.page = 0;
            self.selected = 0;
            if self.input.is_empty() {
                self.candidates.clear();
            } else {
                self.recompute_candidates();
            }
            true
        } else {
            false
        }
    }

    pub fn page_size(&self) -> usize {
        self.config.page_size.clamp(5, 9)
    }

    pub fn page(&self) -> usize {
        self.page
    }

    pub fn page_count(&self) -> usize {
        let ps = self.page_size();
        (self.candidates.len() + ps - 1) / ps
    }

    pub fn selected_in_page(&self) -> usize {
        self.selected
    }

    pub fn current_page_candidates(&self) -> &[Candidate] {
        let ps = self.page_size();
        let start = self.page * ps;
        if start >= self.candidates.len() {
            return &[];
        }
        let end = (start + ps).min(self.candidates.len());
        &self.candidates[start..end]
    }

    pub fn all_candidates(&self) -> &[Candidate] {
        &self.candidates
    }

    pub fn move_selection(&mut self, delta: isize) {
        let page_len = self.current_page_candidates().len();
        if page_len == 0 {
            return;
        }
        let ps = self.page_size();
        let global = (self.page * ps + self.selected) as isize + delta;
        let max_idx = (self.candidates.len() - 1) as isize;
        let clamped = global.clamp(0, max_idx) as usize;
        self.page = clamped / ps;
        self.selected = clamped % ps;
    }

    pub fn next_page(&mut self) -> bool {
        if self.page + 1 < self.page_count() {
            self.page += 1;
            self.selected = 0;
            true
        } else {
            false
        }
    }

    pub fn prev_page(&mut self) -> bool {
        if self.page > 0 {
            self.page -= 1;
            self.selected = 0;
            true
        } else {
            false
        }
    }

    /// Select candidate at 0-based index within the current page.
    /// Returns committed text if a valid candidate was chosen.
    pub fn select_in_page(&mut self, index_in_page: usize) -> Option<String> {
        let ps = self.page_size();
        let idx = self.page * ps + index_in_page;
        let cand = self.candidates.get(idx)?.clone();

        if self.config.enable_user_learning && !cand.text.is_empty() {
            *self.user_freq.entry(cand.text.clone()).or_insert(0) += 1;
            if !self.user_freq_path.as_os_str().is_empty() {
                let _ = save_user_freq(&self.user_freq_path, &self.user_freq);
            }
        }

        if cand.consumed_len >= self.input.len() {
            self.clear();
        } else {
            self.input = self.input[cand.consumed_len..].to_string();
            self.page = 0;
            self.selected = 0;
            self.recompute_candidates();
        }

        Some(cand.text)
    }

    pub fn commit_selected(&mut self) -> Option<String> {
        self.select_in_page(self.selected)
    }

    pub fn commit_raw(&mut self) -> String {
        let raw = self.input.clone();
        self.clear();
        raw
    }

    /// Map ASCII punctuation to Cantonese/Chinese full-width punctuation when enabled.
    pub fn map_punctuation(&self, ch: char) -> Option<&'static str> {
        if !self.config.full_width_punctuation || self.mode != InputMode::Cantonese {
            return None;
        }
        match ch {
            ',' => Some("，"),
            '.' => Some("。"),
            '?' => Some("？"),
            '!' => Some("！"),
            ';' => Some("；"),
            ':' => Some("："),
            '(' => Some("（"),
            ')' => Some("）"),
            '[' => Some("「"),
            ']' => Some("」"),
            '{' => Some("『"),
            '}' => Some("』"),
            '\\' => Some("、"),
            '<' => Some("《"),
            '>' => Some("》"),
            '^' => Some("……"),
            '~' => Some("～"),
            _ => None,
        }
    }

    fn recompute_candidates(&mut self) {
        self.candidates.clear();
        if self.input.is_empty() {
            return;
        }

        let clean_input: String = self
            .input
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if clean_input.is_empty() {
            return;
        }

        let has_uppercase = self.input.chars().any(|c| c.is_ascii_uppercase());
        let non_jyutping_eng = is_non_jyutping_english(&clean_input);
        let tone_filter = extract_tone_constraints(&self.input);
        let variants = self.expand_fuzzy_keys(&clean_input);

        let mut seen: HashSet<String> = HashSet::new();
        let mut results: Vec<Candidate> = Vec::new();
        let mut has_exact_canto = false;
        let mut has_full_seg_canto = false;

        // 1. Exact matches (including fuzzy variants)
        if !non_jyutping_eng {
            for (var_idx, key) in variants.iter().enumerate() {
                let fuzzy_penalty: i64 = if var_idx == 0 { 0 } else { -35_000 };
                for entry in self.dict.lookup_exact(key, 64) {
                    if !tone_matches(entry.jyutping, &tone_filter) {
                        continue;
                    }
                    if var_idx == 0 {
                        has_exact_canto = true;
                    }
                    if seen.insert(entry.text.to_string()) {
                        let boost = self.user_boost(entry.text);
                        results.push(Candidate {
                            text: entry.text.to_string(),
                            jyutping: entry.jyutping.to_string(),
                            consumed_len: self.input.len(),
                            score: 200_000 + entry.weight as i64 + boost + fuzzy_penalty,
                        });
                    }
                }
            }
        }

        // 2. DP sentence segmentation for multi-syllable input (including fuzzy variants)
        if !non_jyutping_eng && clean_input.len() >= 4 {
            for (var_idx, key) in variants.iter().enumerate() {
                let fuzzy_penalty: i64 = if var_idx == 0 { 0 } else { -35_000 };
                if let Some((seg_text, seg_jyut, seg_score)) = self.segment_sentence(key) {
                    if var_idx == 0 {
                        has_full_seg_canto = true;
                    }
                    if seen.insert(seg_text.clone()) {
                        results.push(Candidate {
                            text: seg_text,
                            jyutping: seg_jyut,
                            consumed_len: self.input.len(),
                            score: 185_000 + seg_score + fuzzy_penalty,
                        });
                    }
                }
            }
        }

        // 3. Prefix matches (predictive completion, e.g., "gwongd" -> "廣東", "廣東話")
        if !non_jyutping_eng && clean_input.len() >= 2 && tone_filter.is_empty() {
            for entry in self.dict.lookup_prefix(&clean_input, 48) {
                if entry.key == clean_input {
                    continue;
                }
                if seen.insert(entry.text.to_string()) {
                    let len_diff = (entry.key.len() - clean_input.len()) as i64;
                    let boost = self.user_boost(entry.text);
                    results.push(Candidate {
                        text: entry.text.to_string(),
                        jyutping: entry.jyutping.to_string(),
                        consumed_len: self.input.len(),
                        score: 110_000 + entry.weight as i64 + boost - len_diff * 1_500,
                    });
                }
            }
        }

        // 4. Smart English detection in Cantonese mode:
        //    - If input contains uppercase, non-Jyutping letters/clusters (q/r/v/x, double consonants, etc.),
        //      or has no exact/segmented Cantonese match and no strong Cantonese prefix, rank raw English #1
        //      so pressing Space types English naturally without toggling mode!
        //    - Otherwise still offer raw English as a convenient fallback candidate.
        if self.config.smart_english && clean_input.len() >= 2 {
            let has_strong_prefix = !non_jyutping_eng
                && self.dict.has_prefix(&clean_input)
                && results.iter().any(|c| c.score >= 130_000);
            let rank_first = has_uppercase
                || non_jyutping_eng
                || (!has_exact_canto && !has_full_seg_canto && !has_strong_prefix);

            let eng_score = if rank_first { 300_000 } else { 40_000 };
            if seen.insert(self.input.clone()) {
                results.push(Candidate {
                    text: self.input.clone(),
                    jyutping: "ENG".to_string(),
                    consumed_len: self.input.len(),
                    score: eng_score,
                });
            }
        }

        // 5. Longest-prefix partial matches (so user can select the first word of a longer buffer)
        if !non_jyutping_eng && results.len() < 15 && clean_input.len() >= 3 {
            let max_prefix = clean_input.len() - 1;
            for plen in (1..=max_prefix).rev() {
                let sub = &clean_input[..plen];
                let entries = self.dict.lookup_exact(sub, 12);
                if entries.is_empty() {
                    continue;
                }
                let consumed = map_clean_len_to_raw(&self.input, plen);
                for entry in entries {
                    if seen.insert(entry.text.to_string()) {
                        let boost = self.user_boost(entry.text);
                        results.push(Candidate {
                            text: entry.text.to_string(),
                            jyutping: entry.jyutping.to_string(),
                            consumed_len: consumed,
                            score: 50_000 + (plen as i64) * 3_000 + entry.weight as i64 + boost,
                        });
                    }
                }
                if results.len() >= 30 {
                    break;
                }
            }
        }

        results.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.text.cmp(&b.text)));
        results.truncate(60);
        self.candidates = results;
    }

    fn user_boost(&self, text: &str) -> i64 {
        if !self.config.enable_user_learning {
            return 0;
        }
        self.user_freq
            .get(text)
            .map(|&c| (c as i64).min(200) * 500)
            .unwrap_or(0)
    }

    fn expand_fuzzy_keys(&self, key: &str) -> Vec<String> {
        let mut out = vec![key.to_string()];

        if self.config.fuzzy_n_l {
            if let Some(rest) = key.strip_prefix('l') {
                out.push(format!("n{rest}"));
            } else if let Some(rest) = key.strip_prefix('n') {
                if !rest.starts_with('g') {
                    out.push(format!("l{rest}"));
                }
            }
        }

        if self.config.fuzzy_ng_zero {
            if let Some(rest) = key.strip_prefix("ng") {
                if !rest.is_empty() {
                    out.push(rest.to_string());
                }
            } else if matches!(key.as_bytes().first(), Some(b'a' | b'o' | b'e' | b'u')) {
                out.push(format!("ng{key}"));
            }
        }

        if self.config.fuzzy_gw_g {
            if let Some(rest) = key.strip_prefix("gw") {
                out.push(format!("g{rest}"));
            } else if let Some(rest) = key.strip_prefix("kw") {
                out.push(format!("k{rest}"));
            } else if let Some(rest) = key.strip_prefix('g') {
                if rest.starts_with('o') || rest.starts_with('a') {
                    out.push(format!("gw{rest}"));
                }
            } else if let Some(rest) = key.strip_prefix('k') {
                if rest.starts_with('o') || rest.starts_with('a') {
                    out.push(format!("kw{rest}"));
                }
            }
        }

        if self.config.fuzzy_final_n_ng {
            if let Some(stem) = key.strip_suffix("ng") {
                out.push(format!("{stem}n"));
            } else if let Some(stem) = key.strip_suffix('n') {
                out.push(format!("{stem}ng"));
            }
        }

        out
    }

    /// Simple DP sentence segmenter over exact dictionary words/syllables.
    fn segment_sentence(&self, key: &str) -> Option<(String, String, i64)> {
        let n = key.len();
        // dp[i] = best (score, prev_idx, text, jyutping)
        let mut dp: Vec<Option<(i64, usize, String, String)>> = vec![None; n + 1];
        dp[0] = Some((0, 0, String::new(), String::new()));

        for i in 0..n {
            let Some((cur_score, _, _, _)) = &dp[i] else {
                continue;
            };
            let cur_score = *cur_score;
            let max_end = (i + 18).min(n);
            for j in (i + 1)..=max_end {
                let slice = &key[i..j];
                if !self.dict.has_prefix(slice) {
                    break;
                }
                if let Some(entry) = self.dict.best_exact(slice) {
                    // Strongly prefer fewer segments (multi-char words & full syllables over splits)
                    let seg_len_bonus = ((j - i) as i64) * 3_500;
                    let cand_score = cur_score + (entry.weight as i64) + seg_len_bonus - 75_000;
                    let better = match &dp[j] {
                        None => true,
                        Some((best_s, _, _, _)) => cand_score > *best_s,
                    };
                    if better {
                        dp[j] = Some((
                            cand_score,
                            i,
                            entry.text.to_string(),
                            entry.jyutping.to_string(),
                        ));
                    }
                }
            }
        }

        let (total_score, _, _, _) = dp[n].as_ref()?;
        let mut parts_text = Vec::new();
        let mut parts_jyut = Vec::new();
        let mut cur = n;
        while cur > 0 {
            let (_, prev, text, jyut) = dp[cur].as_ref()?;
            parts_text.push(text.as_str());
            parts_jyut.push(jyut.as_str());
            cur = *prev;
        }
        if parts_text.len() < 2 {
            return None;
        }
        parts_text.reverse();
        parts_jyut.reverse();
        let seg_count = parts_text.len() as i64;
        // Remove internal DP segment penalty so exact segmentation ranks cleanly above fuzzy matches
        let normalized = (*total_score + seg_count * 75_000) / seg_count;
        Some((
            parts_text.concat(),
            parts_jyut.join(" "),
            normalized.clamp(0, 60_000),
        ))
    }
}

/// Returns `true` if `s` (lowercase ASCII) contains letters or consonant clusters
/// that are impossible in Cantonese Jyutping (even across syllable boundaries).
fn is_non_jyutping_english(s: &str) -> bool {
    let bytes = s.as_bytes();
    // Letters q, r, v, x never occur in Jyutping
    if bytes.iter().any(|&b| matches!(b, b'q' | b'r' | b'v' | b'x')) {
        return true;
    }
    // Letters b, c, d, f, l, s, w, z are never Jyutping codas, so doubling them is never valid Jyutping
    for w in bytes.windows(2) {
        if w[0] == w[1]
            && matches!(w[0], b'b' | b'c' | b'd' | b'f' | b'l' | b's' | b'w' | b'z')
        {
            return true;
        }
    }
    // Consonant clusters whose first letter is never a Jyutping coda (c, s, w, b, f)
    if s.contains("sh")
        || s.contains("ch")
        || s.contains("wh")
        || s.contains("ck")
        || s.contains("st")
        || s.contains("sp")
        || s.contains("bl")
        || s.contains("cl")
        || s.contains("fl")
    {
        return true;
    }
    false
}

/// Extract ordered tone digits ('1'..'6') from raw input like "nei5hou2".
fn extract_tone_constraints(raw: &str) -> Vec<char> {
    raw.chars().filter(|c| matches!(c, '1'..='6')).collect()
}

fn tone_matches(jyutping: &str, tones: &[char]) -> bool {
    if tones.is_empty() {
        return true;
    }
    let entry_tones: Vec<char> = jyutping
        .chars()
        .filter(|c| matches!(c, '1'..='6'))
        .collect();
    if tones.len() > entry_tones.len() {
        return false;
    }
    // Match tones in sequence
    let mut ei = 0;
    for &t in tones {
        let mut found = false;
        while ei < entry_tones.len() {
            if entry_tones[ei] == t {
                ei += 1;
                found = true;
                break;
            }
            ei += 1;
        }
        if !found {
            return false;
        }
    }
    true
}

fn map_clean_len_to_raw(raw: &str, clean_len: usize) -> usize {
    let mut seen = 0usize;
    for (idx, ch) in raw.char_indices() {
        if ch.is_ascii_lowercase() {
            seen += 1;
            let mut last_end = idx + ch.len_utf8();
            if seen == clean_len {
                // Also consume immediately trailing tone digit or apostrophe
                let rest = &raw[last_end..];
                if let Some(next_ch) = rest.chars().next() {
                    if matches!(next_ch, '1'..='6' | '\'') {
                        last_end += next_ch.len_utf8();
                    }
                }
                return last_end;
            }
        }
    }
    raw.len()
}

fn load_user_freq(path: &Path) -> HashMap<String, u32> {
    let mut map = HashMap::new();
    let Ok(content) = std::fs::read_to_string(path) else {
        return map;
    };
    for line in content.lines() {
        if let Some((word, cnt)) = line.split_once('\t') {
            if let Ok(n) = cnt.parse::<u32>() {
                map.insert(word.to_string(), n);
            }
        }
    }
    map
}

fn save_user_freq(path: &Path, map: &HashMap<String, u32>) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut buf = String::with_capacity(map.len() * 16);
    for (word, cnt) in map {
        buf.push_str(word);
        buf.push('\t');
        buf.push_str(&cnt.to_string());
        buf.push('\n');
    }
    std::fs::write(path, buf)
}
