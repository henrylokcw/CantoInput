pub mod config;
pub mod dict;
pub mod engine;

pub use config::CantoConfig;
pub use dict::{CantoDict, DictEntry};
pub use engine::{Candidate, CantoEngine, InputMode};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn load_test_engine() -> CantoEngine {
        let dict_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("canto.dict");
        let dict = CantoDict::from_file(&dict_path).expect("assets/canto.dict should load");
        CantoEngine::with_config(dict, CantoConfig::default())
    }

    #[test]
    fn test_basic_cantonese_words() {
        let mut engine = load_test_engine();

        // 你好 (neihou)
        for ch in "neihou".chars() {
            engine.push_char(ch);
        }
        let cands = engine.current_page_candidates();
        assert!(!cands.is_empty());
        assert_eq!(cands[0].text, "你好");

        // 廣東話 (gwongdungwaa)
        engine.clear();
        for ch in "gwongdungwaa".chars() {
            engine.push_char(ch);
        }
        assert_eq!(engine.current_page_candidates()[0].text, "廣東話");

        // 香港 (hoenggong)
        engine.clear();
        for ch in "hoenggong".chars() {
            engine.push_char(ch);
        }
        assert_eq!(engine.current_page_candidates()[0].text, "香港");
    }

    #[test]
    fn test_sentence_segmentation() {
        let mut engine = load_test_engine();
        for ch in "ngosikfaan".chars() {
            engine.push_char(ch);
        }
        let texts: Vec<&str> = engine
            .all_candidates()
            .iter()
            .map(|c| c.text.as_str())
            .collect();
        assert!(
            texts.iter().any(|t| t.contains("我") && t.contains("食飯")),
            "expected segmented phrase in {texts:?}"
        );
    }

    #[test]
    fn test_tone_filter_and_fuzzy_nl() {
        let mut engine = load_test_engine();
        // Tone filtering: nei5 -> 你
        for ch in "nei5".chars() {
            engine.push_char(ch);
        }
        assert!(engine
            .current_page_candidates()
            .iter()
            .any(|c| c.text == "你"));

        // Fuzzy n/l: leihou -> 你好
        engine.clear();
        for ch in "leihou".chars() {
            engine.push_char(ch);
        }
        assert!(engine
            .all_candidates()
            .iter()
            .any(|c| c.text == "你好"));
    }

    #[test]
    fn test_punctuation() {
        let engine = load_test_engine();
        assert_eq!(engine.map_punctuation(','), Some("，"));
        assert_eq!(engine.map_punctuation('.'), Some("。"));
        assert_eq!(engine.map_punctuation('['), Some("「"));
    }

    #[test]
    fn test_smart_english_detection() {
        let mut engine = load_test_engine();
        for word in ["hello", "windows", "apple", "github", "email", "rust", "chrome"] {
            engine.clear();
            for ch in word.chars() {
                engine.push_char(ch);
            }
            let cands = engine.current_page_candidates();
            assert!(!cands.is_empty(), "expected candidates for {word}");
            assert_eq!(cands[0].text, word, "expected {word} to rank #1 as English");
            assert_eq!(cands[0].jyutping, "ENG");
        }
        // Ensure valid Cantonese words with cross-syllable clusters still rank Cantonese #1
        engine.clear();
        for ch in "sapluk".chars() {
            engine.push_char(ch);
        }
        assert_eq!(engine.current_page_candidates()[0].text, "十六");
    }
}
