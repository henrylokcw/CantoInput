use std::cmp::Ordering;

const MAGIC: &[u8; 4] = b"CNTO";
const HEADER_SIZE: usize = 24;
const ENTRY_SIZE: usize = 16;

#[derive(Debug, Clone, Copy)]
pub struct DictEntry<'a> {
    pub key: &'a str,
    pub text: &'a str,
    pub jyutping: &'a str,
    pub weight: u16,
}

/// Zero-copy reader over the compiled `canto.dict` binary buffer.
/// Backed by either a memory-mapped file or an owned `Vec<u8>`.
pub struct CantoDict {
    data: Vec<u8>,
    entry_count: usize,
    key_pool_offset: usize,
    text_pool_offset: usize,
    jyut_pool_offset: usize,
}

impl CantoDict {
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, &'static str> {
        if data.len() < HEADER_SIZE {
            return Err("dictionary too small");
        }
        if &data[0..4] != MAGIC {
            return Err("invalid dictionary magic");
        }
        let version = u32::from_le_bytes(data[4..8].try_into().unwrap());
        if version != 1 {
            return Err("unsupported dictionary version");
        }
        let entry_count = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
        let key_pool_offset = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
        let text_pool_offset = u32::from_le_bytes(data[16..20].try_into().unwrap()) as usize;
        let jyut_pool_offset = u32::from_le_bytes(data[20..24].try_into().unwrap()) as usize;

        let index_end = HEADER_SIZE + entry_count * ENTRY_SIZE;
        if key_pool_offset < index_end
            || text_pool_offset < key_pool_offset
            || jyut_pool_offset < text_pool_offset
            || jyut_pool_offset > data.len()
        {
            return Err("corrupted dictionary offsets");
        }

        Ok(Self {
            data,
            entry_count,
            key_pool_offset,
            text_pool_offset,
            jyut_pool_offset,
        })
    }

    pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("failed to read dict: {e}"))?;
        Self::from_bytes(bytes).map_err(|e| e.to_string())
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entry_count
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entry_count == 0
    }

    #[inline]
    fn key_bytes_at(&self, idx: usize) -> &[u8] {
        let off = HEADER_SIZE + idx * ENTRY_SIZE;
        let key_off = u32::from_le_bytes(self.data[off..off + 4].try_into().unwrap()) as usize;
        let key_len = self.data[off + 14] as usize;
        let start = self.key_pool_offset + key_off;
        &self.data[start..start + key_len]
    }

    #[inline]
    pub fn get(&self, idx: usize) -> DictEntry<'_> {
        let off = HEADER_SIZE + idx * ENTRY_SIZE;
        let key_off = u32::from_le_bytes(self.data[off..off + 4].try_into().unwrap()) as usize;
        let text_off = u32::from_le_bytes(self.data[off + 4..off + 8].try_into().unwrap()) as usize;
        let jyut_off = u32::from_le_bytes(self.data[off + 8..off + 12].try_into().unwrap()) as usize;
        let weight = u16::from_le_bytes(self.data[off + 12..off + 14].try_into().unwrap());
        let key_len = self.data[off + 14] as usize;
        let text_len = self.data[off + 15] as usize;

        let k_start = self.key_pool_offset + key_off;
        let t_start = self.text_pool_offset + text_off;
        let j_start = self.jyut_pool_offset + jyut_off;
        let j_len = self.data[j_start] as usize;

        let key = std::str::from_utf8(&self.data[k_start..k_start + key_len]).unwrap_or("");
        let text = std::str::from_utf8(&self.data[t_start..t_start + text_len]).unwrap_or("");
        let jyutping =
            std::str::from_utf8(&self.data[j_start + 1..j_start + 1 + j_len]).unwrap_or("");

        DictEntry {
            key,
            text,
            jyutping,
            weight,
        }
    }

    /// Find index of first entry with `key >= target`.
    fn lower_bound(&self, target: &[u8]) -> usize {
        let mut lo = 0usize;
        let mut hi = self.entry_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.key_bytes_at(mid) < target {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// Return all entries whose exact toneless key equals `key`, already sorted by weight DESC.
    pub fn lookup_exact(&self, key: &str, limit: usize) -> Vec<DictEntry<'_>> {
        let target = key.as_bytes();
        let mut idx = self.lower_bound(target);
        let mut out = Vec::new();
        while idx < self.entry_count && out.len() < limit {
            if self.key_bytes_at(idx) != target {
                break;
            }
            out.push(self.get(idx));
            idx += 1;
        }
        out
    }

    /// Return up to `scan_limit` entries whose key starts with `prefix` (excluding exact matches if desired).
    pub fn lookup_prefix(&self, prefix: &str, scan_limit: usize) -> Vec<DictEntry<'_>> {
        let target = prefix.as_bytes();
        let mut idx = self.lower_bound(target);
        let mut out = Vec::new();
        while idx < self.entry_count && out.len() < scan_limit {
            let kb = self.key_bytes_at(idx);
            if !kb.starts_with(target) {
                break;
            }
            out.push(self.get(idx));
            idx += 1;
        }
        out.sort_by(|a, b| {
            b.weight
                .cmp(&a.weight)
                .then_with(|| a.key.len().cmp(&b.key.len()))
                .then_with(|| a.text.cmp(b.text))
        });
        out
    }

    /// Best single entry for an exact toneless key (O(log N)).
    pub fn best_exact(&self, key: &str) -> Option<DictEntry<'_>> {
        let target = key.as_bytes();
        let idx = self.lower_bound(target);
        if idx < self.entry_count && self.key_bytes_at(idx) == target {
            Some(self.get(idx))
        } else {
            None
        }
    }

    /// Check if any entry starts with `prefix`.
    pub fn has_prefix(&self, prefix: &str) -> bool {
        let target = prefix.as_bytes();
        let idx = self.lower_bound(target);
        idx < self.entry_count && self.key_bytes_at(idx).starts_with(target)
    }

    #[allow(dead_code)]
    fn cmp_key(&self, idx: usize, target: &[u8]) -> Ordering {
        self.key_bytes_at(idx).cmp(target)
    }
}
