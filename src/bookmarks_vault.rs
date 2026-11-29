use eframe::egui::{self, Color32, RichText};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::process::Command;

// ============================================================================
// PURE-RUST JSON PARSER & ESCAPE HELPERS (100% OFFLINE, ZERO EXTERNAL CRATES)
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(Vec<(String, JsonVal)>),
}

impl JsonVal {
    pub fn get(&self, key: &str) -> Option<&JsonVal> {
        if let JsonVal::Obj(entries) = self {
            entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else {
            None
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        if let JsonVal::Str(s) = self {
            Some(s.as_str())
        } else {
            None
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        if let JsonVal::Bool(b) = self {
            Some(*b)
        } else {
            None
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        if let JsonVal::Num(n) = self {
            if *n >= 0.0 {
                Some(*n as u64)
            } else {
                None
            }
        } else {
            None
        }
    }

    pub fn as_arr(&self) -> Option<&[JsonVal]> {
        if let JsonVal::Arr(a) = self {
            Some(a.as_slice())
        } else {
            None
        }
    }
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub fn parse_json(input: &str) -> Result<JsonVal, String> {
    let bytes = input.trim_start_matches('\u{feff}').as_bytes();
    let mut pos = 0usize;
    let val = parse_json_value(bytes, &mut pos)?;
    skip_json_ws(bytes, &mut pos);
    Ok(val)
}

fn skip_json_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && matches!(bytes[*pos], b' ' | b'\t' | b'\r' | b'\n') {
        *pos += 1;
    }
}

fn parse_json_value(bytes: &[u8], pos: &mut usize) -> Result<JsonVal, String> {
    skip_json_ws(bytes, pos);
    if *pos >= bytes.len() {
        return Err("Unexpected end of JSON".to_string());
    }
    match bytes[*pos] {
        b'"' => parse_json_string(bytes, pos).map(JsonVal::Str),
        b'{' => {
            *pos += 1;
            let mut entries = Vec::new();
            skip_json_ws(bytes, pos);
            if *pos < bytes.len() && bytes[*pos] == b'}' {
                *pos += 1;
                return Ok(JsonVal::Obj(entries));
            }
            loop {
                skip_json_ws(bytes, pos);
                let key = parse_json_string(bytes, pos)?;
                skip_json_ws(bytes, pos);
                if *pos >= bytes.len() || bytes[*pos] != b':' {
                    return Err("Expected ':' in JSON object".to_string());
                }
                *pos += 1;
                let v = parse_json_value(bytes, pos)?;
                entries.push((key, v));
                skip_json_ws(bytes, pos);
                if *pos < bytes.len() && bytes[*pos] == b',' {
                    *pos += 1;
                    skip_json_ws(bytes, pos);
                    if *pos < bytes.len() && bytes[*pos] == b'}' {
                        *pos += 1;
                        break;
                    }
                } else if *pos < bytes.len() && bytes[*pos] == b'}' {
                    *pos += 1;
                    break;
                } else {
                    return Err("Expected ',' or '}' in JSON object".to_string());
                }
            }
            Ok(JsonVal::Obj(entries))
        }
        b'[' => {
            *pos += 1;
            let mut items = Vec::new();
            skip_json_ws(bytes, pos);
            if *pos < bytes.len() && bytes[*pos] == b']' {
                *pos += 1;
                return Ok(JsonVal::Arr(items));
            }
            loop {
                let v = parse_json_value(bytes, pos)?;
                items.push(v);
                skip_json_ws(bytes, pos);
                if *pos < bytes.len() && bytes[*pos] == b',' {
                    *pos += 1;
                    skip_json_ws(bytes, pos);
                    if *pos < bytes.len() && bytes[*pos] == b']' {
                        *pos += 1;
                        break;
                    }
                } else if *pos < bytes.len() && bytes[*pos] == b']' {
                    *pos += 1;
                    break;
                } else {
                    return Err("Expected ',' or ']' in JSON array".to_string());
                }
            }
            Ok(JsonVal::Arr(items))
        }
        b't' if bytes[*pos..].starts_with(b"true") => {
            *pos += 4;
            Ok(JsonVal::Bool(true))
        }
        b'f' if bytes[*pos..].starts_with(b"false") => {
            *pos += 5;
            Ok(JsonVal::Bool(false))
        }
        b'n' if bytes[*pos..].starts_with(b"null") => {
            *pos += 4;
            Ok(JsonVal::Null)
        }
        b'-' | b'0'..=b'9' => {
            let start = *pos;
            if bytes[*pos] == b'-' {
                *pos += 1;
            }
            while *pos < bytes.len()
                && matches!(bytes[*pos], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
            {
                *pos += 1;
            }
            let s = std::str::from_utf8(&bytes[start..*pos]).map_err(|e| e.to_string())?;
            let n = s.parse::<f64>().map_err(|e| e.to_string())?;
            Ok(JsonVal::Num(n))
        }
        other => Err(format!("Unexpected byte '{}' in JSON", other as char)),
    }
}

fn parse_json_string(bytes: &[u8], pos: &mut usize) -> Result<String, String> {
    if *pos >= bytes.len() || bytes[*pos] != b'"' {
        return Err("Expected '\"' to start JSON string".to_string());
    }
    *pos += 1;
    let mut out = String::new();
    while *pos < bytes.len() {
        let b = bytes[*pos];
        if b == b'"' {
            *pos += 1;
            return Ok(out);
        }
        if b == b'\\' {
            *pos += 1;
            if *pos >= bytes.len() {
                return Err("Unterminated escape in JSON string".to_string());
            }
            match bytes[*pos] {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000c}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    if *pos + 4 >= bytes.len() {
                        return Err("Short \\u escape".to_string());
                    }
                    let hex = std::str::from_utf8(&bytes[*pos + 1..=*pos + 4])
                        .map_err(|e| e.to_string())?;
                    let code = u32::from_str_radix(hex, 16).map_err(|e| e.to_string())?;
                    if let Some(ch) = char::from_u32(code) {
                        out.push(ch);
                    }
                    *pos += 4;
                }
                other => out.push(other as char),
            }
            *pos += 1;
        } else {
            let rest = std::str::from_utf8(&bytes[*pos..]).map_err(|e| e.to_string())?;
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            *pos += ch.len_utf8();
        }
    }
    Err("Unterminated JSON string".to_string())
}

// ============================================================================
// PURE-RUST SHA-256 + HMAC-SHA256 + STREAM CIPHER FOR PASSWORD VAULT
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut padded = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut o_key = [0x5cu8; 64];
    let mut i_key = [0x36u8; 64];
    for i in 0..64 {
        o_key[i] ^= k_block[i];
        i_key[i] ^= k_block[i];
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&i_key);
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);

    let mut outer = Vec::with_capacity(96);
    outer.extend_from_slice(&o_key);
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

fn derive_vault_keys(secret: &str, salt: &[u8; 16]) -> ([u8; 32], [u8; 32]) {
    let mut state = Vec::with_capacity(secret.len() + 24);
    state.extend_from_slice(b"SpaceBrowserVault-v1:");
    state.extend_from_slice(secret.as_bytes());
    state.extend_from_slice(salt);
    let mut digest = sha256(&state);
    for round in 0..4096u32 {
        let mut buf = [0u8; 52];
        buf[..32].copy_from_slice(&digest);
        buf[32..48].copy_from_slice(salt);
        buf[48..52].copy_from_slice(&round.to_le_bytes());
        digest = sha256(&buf);
    }
    let enc_key = hmac_sha256(&digest, b"enc-stream");
    let mac_key = hmac_sha256(&digest, b"mac-verify");
    (enc_key, mac_key)
}

fn os_random_16() -> [u8; 16] {
    let mut out = [0u8; 16];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        if f.read_exact(&mut out).is_ok() {
            return out;
        }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0x5A17_9E37_79B9_7F4A);
    let seed = sha256(&nanos.to_le_bytes());
    out.copy_from_slice(&seed[..16]);
    out
}

const VAULT_MAGIC_OPEN: &[u8; 8] = b"SBVLT01O";
const VAULT_MAGIC_LOCK: &[u8; 8] = b"SBVLT01L";
const LOCAL_DEFAULT_KEY: &str = "space-browser-local-vault-seal-v0.9";

pub fn encrypt_vault_payload(plaintext: &[u8], master_password: Option<&str>) -> Vec<u8> {
    let has_master = master_password.map(|p| !p.is_empty()).unwrap_or(false);
    let secret = if has_master {
        master_password.unwrap_or(LOCAL_DEFAULT_KEY)
    } else {
        LOCAL_DEFAULT_KEY
    };
    let salt = os_random_16();
    let (enc_key, mac_key) = derive_vault_keys(secret, &salt);

    let mut ciphertext = Vec::with_capacity(plaintext.len());
    for (block_idx, chunk) in plaintext.chunks(32).enumerate() {
        let mut ctr_msg = [0u8; 24];
        ctr_msg[..16].copy_from_slice(&salt);
        ctr_msg[16..24].copy_from_slice(&(block_idx as u64).to_le_bytes());
        let keystream = hmac_sha256(&enc_key, &ctr_msg);
        for (i, &b) in chunk.iter().enumerate() {
            ciphertext.push(b ^ keystream[i]);
        }
    }

    let magic = if has_master {
        VAULT_MAGIC_LOCK
    } else {
        VAULT_MAGIC_OPEN
    };
    let mut out = Vec::with_capacity(8 + 16 + 32 + ciphertext.len());
    out.extend_from_slice(magic);
    out.extend_from_slice(&salt);
    let mut mac_input = Vec::with_capacity(24 + ciphertext.len());
    mac_input.extend_from_slice(magic);
    mac_input.extend_from_slice(&salt);
    mac_input.extend_from_slice(&ciphertext);
    let tag = hmac_sha256(&mac_key, &mac_input);
    out.extend_from_slice(&tag);
    out.extend_from_slice(&ciphertext);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultDecryptOutcome {
    Unlocked(Vec<u8>),
    LockedNeedsMasterPassword,
    WrongMasterPassword,
    Corrupt(String),
}

pub fn decrypt_vault_payload(blob: &[u8], master_password: Option<&str>) -> VaultDecryptOutcome {
    if blob.len() < 56 {
        return VaultDecryptOutcome::Corrupt("Vault file truncated".to_string());
    }
    let magic = &blob[0..8];
    let is_locked = if magic == VAULT_MAGIC_LOCK {
        true
    } else if magic == VAULT_MAGIC_OPEN {
        false
    } else {
        return VaultDecryptOutcome::Corrupt("Unrecognized vault header".to_string());
    };

    if is_locked && master_password.map(|p| p.is_empty()).unwrap_or(true) {
        return VaultDecryptOutcome::LockedNeedsMasterPassword;
    }

    let secret = if is_locked {
        master_password.unwrap_or("")
    } else {
        LOCAL_DEFAULT_KEY
    };
    let mut salt = [0u8; 16];
    salt.copy_from_slice(&blob[8..24]);
    let expected_tag = &blob[24..56];
    let ciphertext = &blob[56..];

    let (enc_key, mac_key) = derive_vault_keys(secret, &salt);
    let mut mac_input = Vec::with_capacity(24 + ciphertext.len());
    mac_input.extend_from_slice(magic);
    mac_input.extend_from_slice(&salt);
    mac_input.extend_from_slice(ciphertext);
    let actual_tag = hmac_sha256(&mac_key, &mac_input);
    if actual_tag.as_slice() != expected_tag {
        return if is_locked {
            VaultDecryptOutcome::WrongMasterPassword
        } else {
            VaultDecryptOutcome::Corrupt("Vault integrity check failed".to_string())
        };
    }

    let mut plaintext = Vec::with_capacity(ciphertext.len());
    for (block_idx, chunk) in ciphertext.chunks(32).enumerate() {
        let mut ctr_msg = [0u8; 24];
        ctr_msg[..16].copy_from_slice(&salt);
        ctr_msg[16..24].copy_from_slice(&(block_idx as u64).to_le_bytes());
        let keystream = hmac_sha256(&enc_key, &ctr_msg);
        for (i, &b) in chunk.iter().enumerate() {
            plaintext.push(b ^ keystream[i]);
        }
    }
    VaultDecryptOutcome::Unlocked(plaintext)
}

pub fn generate_strong_password(len: usize) -> String {
    const CHARSET: &[u8] =
        b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_=+";
    let n = len.clamp(12, 64);
    let mut out = String::with_capacity(n);
    let seed1 = os_random_16();
    let seed2 = os_random_16();
    let mut stream = Vec::new();
    for blk in 0..((n / 32) + 2) {
        let mut msg = [0u8; 36];
        msg[..16].copy_from_slice(&seed1);
        msg[16..32].copy_from_slice(&seed2);
        msg[32..36].copy_from_slice(&(blk as u32).to_le_bytes());
        stream.extend_from_slice(&sha256(&msg));
    }
    for i in 0..n {
        let idx = (stream[i] as usize) % CHARSET.len();
        out.push(CHARSET[idx] as char);
    }
    out
}

// ============================================================================
// FAVORITES & CROSS-BROWSER BOOKMARK IMPORTERS
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoriteEntry {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub folder: String,
    pub pinned_to_bar: bool,
}

#[derive(Debug, Clone)]
pub struct FavoritesStore {
    pub entries: Vec<FavoriteEntry>,
    next_id: u64,
}

impl Default for FavoritesStore {
    fn default() -> Self {
        let mut store = Self {
            entries: Vec::new(),
            next_id: 1,
        };
        // Default Row 2 Pinned Favorites matching the Internet 2 Cosmic Chrome screenshot
        store.add_or_update("🌌 Internet 2", "space://home.space", "Toolbar", true);
        store.add_or_update(
            "🎻 Conservatory",
            "space://conservatory.space",
            "Toolbar",
            true,
        );
        store.add_or_update(
            "🌐 Space-SML.com",
            "https://space-sml.com/index.sml",
            "Toolbar",
            true,
        );
        // Built-in Space Portals available in All Favorites (and 1-click pinnable anytime!)
        store.add_or_update(
            "📖 SML & 10 Fonts",
            "space://sml.docs/reference.space",
            "Built-in Spaces",
            false,
        );
        store.add_or_update(
            "✍ Anne's Study",
            "space://anne.local/index.space",
            "Built-in Spaces",
            false,
        );
        store.add_or_update(
            "🎭 Prog Guild",
            "space://prog.ring/hub.space",
            "Built-in Spaces",
            false,
        );
        store.add_or_update(
            "🎛 Rust DSP",
            "space://dsp.rust/main.space",
            "Built-in Spaces",
            false,
        );
        store
    }
}

impl FavoritesStore {
    pub fn default_path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)?;
        Some(home.join(".space_browser").join("favorites.json"))
    }

    pub fn load_from_default_disk() -> Option<Self> {
        let p = Self::default_path()?;
        if !p.is_file() {
            return None;
        }
        let raw = std::fs::read_to_string(&p).ok()?;
        Self::from_json(&raw).ok()
    }

    pub fn save_to_default_disk(&self) -> Result<PathBuf, String> {
        let p = Self::default_path().ok_or_else(|| "Could not locate home folder".to_string())?;
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&p, self.to_json()).map_err(|e| e.to_string())?;
        Ok(p)
    }

    pub fn is_favorited(&self, url: &str) -> bool {
        let norm = normalize_bookmark_key(url);
        self.entries
            .iter()
            .any(|e| normalize_bookmark_key(&e.url) == norm)
    }

    pub fn toggle_favorite(&mut self, title: &str, url: &str) -> bool {
        let norm = normalize_bookmark_key(url);
        if let Some(pos) = self
            .entries
            .iter()
            .position(|e| normalize_bookmark_key(&e.url) == norm)
        {
            self.entries.remove(pos);
            false
        } else {
            let clean_title = if title.trim().is_empty() {
                url.trim()
            } else {
                title.trim()
            };
            self.add_or_update(clean_title, url, "Toolbar", true);
            true
        }
    }

    pub fn pinned_entries(&self) -> impl Iterator<Item = &FavoriteEntry> {
        self.entries.iter().filter(|e| e.pinned_to_bar)
    }

    pub fn add_or_update(
        &mut self,
        title: &str,
        url: &str,
        folder: &str,
        pinned_to_bar: bool,
    ) -> bool {
        let clean_url = url.trim();
        if clean_url.is_empty()
            || clean_url.to_ascii_lowercase().starts_with("javascript:")
            || clean_url.to_ascii_lowercase().starts_with("place:")
        {
            return false;
        }
        let clean_title = if title.trim().is_empty() {
            clean_url.to_string()
        } else {
            title.trim().to_string()
        };
        let clean_folder = if folder.trim().is_empty() {
            "Favorites".to_string()
        } else {
            folder.trim().to_string()
        };
        let norm = normalize_bookmark_key(clean_url);
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| normalize_bookmark_key(&e.url) == norm)
        {
            if !title.trim().is_empty() {
                existing.title = clean_title;
            }
            if pinned_to_bar {
                existing.pinned_to_bar = true;
            }
            return false;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push(FavoriteEntry {
            id,
            title: clean_title,
            url: clean_url.to_string(),
            folder: clean_folder,
            pinned_to_bar,
        });
        true
    }

    pub fn remove_by_id(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() != before
    }

    pub fn remove_by_url(&mut self, url: &str) -> bool {
        let norm = normalize_bookmark_key(url);
        let before = self.entries.len();
        self.entries
            .retain(|e| normalize_bookmark_key(&e.url) != norm);
        self.entries.len() != before
    }

    pub fn set_pinned(&mut self, id: u64, pinned: bool) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.pinned_to_bar = pinned;
        }
    }

    pub fn remove_imported(&mut self) -> usize {
        let before = self.entries.len();
        self.entries
            .retain(|e| e.folder == "Toolbar" || e.folder == "Built-in Spaces");
        before.saturating_sub(self.entries.len())
    }

    pub fn folders(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for e in &self.entries {
            set.insert(e.folder.clone());
        }
        set.into_iter().collect()
    }

    pub fn to_json(&self) -> String {
        let mut out = String::from("{\n  \"favorites\": [\n");
        for (idx, e) in self.entries.iter().enumerate() {
            let comma = if idx + 1 < self.entries.len() { "," } else { "" };
            out.push_str(&format!(
                "    {{ \"id\": {}, \"title\": \"{}\", \"url\": \"{}\", \"folder\": \"{}\", \"pinned_to_bar\": {} }}{}\n",
                e.id,
                json_escape(&e.title),
                json_escape(&e.url),
                json_escape(&e.folder),
                e.pinned_to_bar,
                comma
            ));
        }
        out.push_str("  ]\n}\n");
        out
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let root = parse_json(raw)?;
        let arr = root
            .get("favorites")
            .and_then(|v| v.as_arr())
            .ok_or_else(|| "Missing 'favorites' array in JSON".to_string())?;
        let mut store = Self {
            entries: Vec::new(),
            next_id: 1,
        };
        for item in arr {
            let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let folder = item
                .get("folder")
                .and_then(|v| v.as_str())
                .unwrap_or("Favorites");
            let pinned = item
                .get("pinned_to_bar")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            store.add_or_update(title, url, folder, pinned);
        }
        Ok(store)
    }

    pub fn to_netscape_html(&self) -> String {
        let mut out = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
             <!-- Exported by SpaceBrowser v0.9 -->\n\
             <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
             <TITLE>Bookmarks</TITLE>\n\
             <H1>Bookmarks</H1>\n\
             <DL><p>\n",
        );
        for folder in self.folders() {
            out.push_str(&format!(
                "    <DT><H3>{}</H3>\n    <DL><p>\n",
                html_escape(&folder)
            ));
            for e in self.entries.iter().filter(|x| x.folder == folder) {
                out.push_str(&format!(
                    "        <DT><A HREF=\"{}\">{}</A>\n",
                    html_escape(&e.url),
                    html_escape(&e.title)
                ));
            }
            out.push_str("    </DL><p>\n");
        }
        out.push_str("</DL><p>\n");
        out
    }

    /// Auto-detects Netscape HTML (`bookmarks.html`), Chromium `Bookmarks` JSON,
    /// Apple Safari `Bookmarks.plist` XML, SpaceBrowser `favorites.json`, or CSV!
    pub fn import_bookmarks_from_str(
        &mut self,
        content: &str,
        source_hint: &str,
    ) -> Result<(usize, String), String> {
        let trimmed = content.trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            return Err("Bookmark file is empty".to_string());
        }

        let lower_head: String = trimmed.chars().take(512).collect::<String>().to_ascii_lowercase();
        let parsed: (Vec<(String, String, String)>, &str) = if lower_head.contains("<!doctype netscape-bookmark")
            || lower_head.contains("<dl>")
            || lower_head.contains("<dt><a ")
            || lower_head.contains("<a href=")
        {
            (
                parse_netscape_bookmarks_html(trimmed, source_hint),
                "HTML Bookmarks",
            )
        } else if lower_head.contains("<plist") && trimmed.contains("WebBookmarkType") {
            (
                parse_safari_plist_xml(trimmed, source_hint),
                "Safari Plist",
            )
        } else if trimmed.starts_with('{') {
            let root = parse_json(trimmed)?;
            if root.get("roots").is_some() {
                (
                    parse_chromium_bookmarks_json_val(&root, source_hint),
                    "Chromium/Chrome/Brave/Edge JSON",
                )
            } else if let Some(arr) = root.get("favorites").and_then(|v| v.as_arr()) {
                let mut items = Vec::new();
                for item in arr {
                    if let Some(u) = item.get("url").and_then(|v| v.as_str()) {
                        let t = item.get("title").and_then(|v| v.as_str()).unwrap_or(u);
                        let f = item
                            .get("folder")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Imported");
                        items.push((t.to_string(), u.to_string(), f.to_string()));
                    }
                }
                (items, "SpaceBrowser Favorites JSON")
            } else {
                return Err("Unrecognized JSON bookmark structure".to_string());
            }
        } else {
            // Try CSV (`title,url` or `name,url`)
            let rows = parse_csv_rows(trimmed);
            let mut items = Vec::new();
            if rows.len() >= 2 {
                let hdr: Vec<String> = rows[0]
                    .iter()
                    .map(|h| h.trim().to_ascii_lowercase())
                    .collect();
                let url_col = hdr
                    .iter()
                    .position(|h| h.contains("url") || h.contains("href") || h.contains("uri"));
                let title_col = hdr
                    .iter()
                    .position(|h| h.contains("title") || h.contains("name") || h == "label");
                if let Some(u_idx) = url_col {
                    for r in &rows[1..] {
                        if let Some(u) = r.get(u_idx) {
                            if !u.trim().is_empty() {
                                let t = title_col
                                    .and_then(|ti| r.get(ti))
                                    .map(|s| s.as_str())
                                    .unwrap_or(u.as_str());
                                items.push((
                                    t.to_string(),
                                    u.to_string(),
                                    format!("Imported ({})", source_hint),
                                ));
                            }
                        }
                    }
                }
            }
            if items.is_empty() {
                return Err(
                    "Could not detect HTML, Chrome/Edge/Brave JSON, Safari Plist, or CSV bookmarks"
                        .to_string(),
                );
            }
            (items, "CSV Bookmarks")
        };

        let mut added = 0usize;
        for (title, url, folder) in parsed.0 {
            if self.add_or_update(&title, &url, &folder, false) {
                added += 1;
            }
        }
        Ok((added, parsed.1.to_string()))
    }

    /// Scans locally installed browsers (Chrome, Brave, Edge, Chromium, Vivaldi, Arc, Safari, Firefox)
    /// and imports discovered bookmarks cleanly without duplicates.
    pub fn import_from_installed_browsers(&mut self) -> (usize, Vec<String>) {
        let mut total_added = 0usize;
        let mut sources_found = Vec::new();

        let Some(home) = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
        else {
            return (0, sources_found);
        };

        // 1. Chromium-family browsers across macOS, Linux, and Windows
        let mut chromium_dirs: Vec<(&str, PathBuf)> = Vec::new();
        #[cfg(target_os = "macos")]
        {
            let app_sup = home.join("Library").join("Application Support");
            chromium_dirs.push(("Chrome", app_sup.join("Google").join("Chrome")));
            chromium_dirs.push(("Brave", app_sup.join("BraveSoftware").join("Brave-Browser")));
            chromium_dirs.push(("Edge", app_sup.join("Microsoft Edge")));
            chromium_dirs.push(("Chromium", app_sup.join("Chromium")));
            chromium_dirs.push(("Vivaldi", app_sup.join("Vivaldi")));
            chromium_dirs.push(("Arc", app_sup.join("Arc").join("User Data")));
        }
        #[cfg(target_os = "linux")]
        {
            let cfg = home.join(".config");
            chromium_dirs.push(("Chrome", cfg.join("google-chrome")));
            chromium_dirs.push(("Brave", cfg.join("BraveSoftware").join("Brave-Browser")));
            chromium_dirs.push(("Edge", cfg.join("microsoft-edge")));
            chromium_dirs.push(("Chromium", cfg.join("chromium")));
            chromium_dirs.push(("Vivaldi", cfg.join("vivaldi")));
        }
        #[cfg(target_os = "windows")]
        {
            if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
                chromium_dirs.push(("Chrome", local.join("Google").join("Chrome").join("User Data")));
                chromium_dirs.push((
                    "Brave",
                    local.join("BraveSoftware").join("Brave-Browser").join("User Data"),
                ));
                chromium_dirs.push(("Edge", local.join("Microsoft").join("Edge").join("User Data")));
            }
        }

        for (browser_name, user_data_dir) in chromium_dirs {
            if !user_data_dir.is_dir() {
                continue;
            }
            let mut profile_files = vec![user_data_dir.join("Default").join("Bookmarks")];
            if let Ok(rd) = std::fs::read_dir(&user_data_dir) {
                for entry in rd.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("Profile ") {
                        profile_files.push(entry.path().join("Bookmarks"));
                    }
                }
            }
            let mut browser_count = 0usize;
            for bm_file in profile_files {
                if bm_file.is_file() {
                    if let Ok(raw) = std::fs::read_to_string(&bm_file) {
                        if let Ok((added, _)) = self.import_bookmarks_from_str(&raw, browser_name) {
                            browser_count += added;
                        }
                    }
                }
            }
            if browser_count > 0 {
                total_added += browser_count;
                sources_found.push(format!("{} (+{})", browser_name, browser_count));
            }
        }

        // 2. Apple Safari (`~/Library/Safari/Bookmarks.plist` via `/usr/bin/plutil`)
        #[cfg(target_os = "macos")]
        {
            let safari_plist = home.join("Library").join("Safari").join("Bookmarks.plist");
            if safari_plist.is_file() {
                if let Ok(out) = Command::new("/usr/bin/plutil")
                    .args(["-convert", "xml1", "-o", "-"])
                    .arg(&safari_plist)
                    .output()
                {
                    if out.status.success() {
                        if let Ok(xml) = String::from_utf8(out.stdout) {
                            let items = parse_safari_plist_xml(&xml, "Safari");
                            let mut safari_added = 0usize;
                            for (t, u, f) in items {
                                if self.add_or_update(&t, &u, &f, false) {
                                    safari_added += 1;
                                }
                            }
                            if safari_added > 0 {
                                total_added += safari_added;
                                sources_found.push(format!("Safari (+{})", safari_added));
                            }
                        }
                    }
                }
            }
        }

        // 3. Mozilla Firefox (`places.sqlite` via temp copy + `sqlite3` CLI if available)
        let ff_profiles_dir = if cfg!(target_os = "macos") {
            home.join("Library")
                .join("Application Support")
                .join("Firefox")
                .join("Profiles")
        } else if cfg!(target_os = "windows") {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.clone())
                .join("Mozilla")
                .join("Firefox")
                .join("Profiles")
        } else {
            home.join(".mozilla").join("firefox")
        };

        if ff_profiles_dir.is_dir() {
            let mut ff_added = 0usize;
            if let Ok(rd) = std::fs::read_dir(&ff_profiles_dir) {
                for entry in rd.flatten() {
                    let places = entry.path().join("places.sqlite");
                    if !places.is_file() {
                        continue;
                    }
                    let tmp_db = std::env::temp_dir().join("space_browser_ff_places_import.sqlite");
                    if std::fs::copy(&places, &tmp_db).is_ok() {
                        if let Ok(out) = Command::new("sqlite3")
                            .arg("-separator")
                            .arg("\t")
                            .arg(&tmp_db)
                            .arg("SELECT COALESCE(b.title, p.title, p.url), p.url FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1 AND p.url NOT LIKE 'place:%';")
                            .output()
                        {
                            if out.status.success() {
                                if let Ok(txt) = String::from_utf8(out.stdout) {
                                    for line in txt.lines() {
                                        if let Some((t, u)) = line.split_once('\t') {
                                            if self.add_or_update(t, u, "Imported (Firefox)", false) {
                                                ff_added += 1;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        let _ = std::fs::remove_file(&tmp_db);
                    }
                }
            }
            if ff_added > 0 {
                total_added += ff_added;
                sources_found.push(format!("Firefox (+{})", ff_added));
            }
        }

        (total_added, sources_found)
    }
}

fn normalize_bookmark_key(url: &str) -> String {
    url.trim().trim_end_matches('/').to_string()
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

/// Parses Netscape Bookmark HTML files (`bookmarks.html`) exported by Chrome, Safari, Firefox, Edge, or Brave.
pub fn parse_netscape_bookmarks_html(
    html: &str,
    source_hint: &str,
) -> Vec<(String, String, String)> {
    let mut results = Vec::new();
    let mut folder_stack: Vec<String> = Vec::new();

    for raw_line in html.lines() {
        let line = raw_line.trim();
        let upper = line.to_ascii_uppercase();

        if upper.contains("</DL>") {
            let _ = folder_stack.pop();
        }
        if let Some(h3_pos) = upper.find("<H3") {
            if let Some(gt) = line[h3_pos..].find('>') {
                let after = &line[h3_pos + gt + 1..];
                if let Some(end_h3) = after.to_ascii_uppercase().find("</H3>") {
                    let folder_name = html_unescape(after[..end_h3].trim());
                    if !folder_name.is_empty() {
                        folder_stack.push(folder_name);
                    }
                }
            }
        }
        if let Some(a_pos) = upper.find("<A ") {
            let a_slice = &line[a_pos..];
            let a_upper = a_slice.to_ascii_uppercase();
            if let Some(href_idx) = a_upper.find("HREF=") {
                let after_href = &a_slice[href_idx + 5..].trim_start();
                let (url, rest_after_url) = if let Some(stripped) = after_href.strip_prefix('"') {
                    if let Some(end_q) = stripped.find('"') {
                        (&stripped[..end_q], &stripped[end_q + 1..])
                    } else {
                        continue;
                    }
                } else if let Some(stripped) = after_href.strip_prefix('\'') {
                    if let Some(end_q) = stripped.find('\'') {
                        (&stripped[..end_q], &stripped[end_q + 1..])
                    } else {
                        continue;
                    }
                } else {
                    continue;
                };
                if let Some(gt) = rest_after_url.find('>') {
                    let after_gt = &rest_after_url[gt + 1..];
                    let title_raw = if let Some(end_a) = after_gt.to_ascii_uppercase().find("</A>") {
                        &after_gt[..end_a]
                    } else {
                        after_gt
                    };
                    let clean_url = html_unescape(url.trim());
                    let clean_title = html_unescape(title_raw.trim());
                    let folder = folder_stack
                        .last()
                        .cloned()
                        .unwrap_or_else(|| format!("Imported ({})", source_hint));
                    results.push((clean_title, clean_url, folder));
                }
            }
        }
    }
    results
}

/// Parses Chromium / Chrome / Brave / Edge `Bookmarks` JSON recursively.
pub fn parse_chromium_bookmarks_json(
    raw_json: &str,
    source_hint: &str,
) -> Result<Vec<(String, String, String)>, String> {
    let root = parse_json(raw_json)?;
    Ok(parse_chromium_bookmarks_json_val(&root, source_hint))
}

fn parse_chromium_bookmarks_json_val(
    root: &JsonVal,
    source_hint: &str,
) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let Some(roots) = root.get("roots") else {
        return out;
    };
    if let JsonVal::Obj(entries) = roots {
        for (root_key, node) in entries {
            let default_folder = match root_key.as_str() {
                "bookmark_bar" => format!("{} Bar", source_hint),
                "other" => format!("{} Other", source_hint),
                "synced" => format!("{} Synced", source_hint),
                other => format!("{} ({})", source_hint, other),
            };
            collect_chromium_node(node, &default_folder, source_hint, &mut out);
        }
    }
    out
}

fn collect_chromium_node(
    node: &JsonVal,
    current_folder: &str,
    source_hint: &str,
    out: &mut Vec<(String, String, String)>,
) {
    let node_type = node.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if node_type == "url" {
        if let Some(url) = node.get("url").and_then(|v| v.as_str()) {
            let name = node.get("name").and_then(|v| v.as_str()).unwrap_or(url);
            out.push((name.to_string(), url.to_string(), current_folder.to_string()));
        }
    } else if let Some(children) = node.get("children").and_then(|v| v.as_arr()) {
        let next_folder = node
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|n| !n.trim().is_empty())
            .map(|n| format!("{} / {}", source_hint, n.trim()))
            .unwrap_or_else(|| current_folder.to_string());
        for child in children {
            collect_chromium_node(child, &next_folder, source_hint, out);
        }
    }
}

/// Parses Apple Safari `Bookmarks.plist` converted to XML1 (`plutil -convert xml1`).
pub fn parse_safari_plist_xml(xml: &str, source_hint: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut current_key = String::new();
    let mut last_title = String::new();
    let mut last_url = String::new();
    let mut current_folder = format!("Imported ({})", source_hint);

    for raw_line in xml.lines() {
        let line = raw_line.trim();
        if let Some(k) = extract_xml_tag(line, "key") {
            current_key = k;
        } else if let Some(val) = extract_xml_tag(line, "string") {
            let unescaped = html_unescape(&val);
            match current_key.as_str() {
                "URLString" => {
                    last_url = unescaped;
                }
                "title" | "Title" => {
                    if unescaped != "BookmarksMenu" && unescaped != "BookmarksBar" {
                        if last_url.is_empty() && current_key == "Title" {
                            current_folder = format!("{} / {}", source_hint, unescaped);
                        } else {
                            last_title = unescaped;
                        }
                    }
                }
                "WebBookmarkType" if unescaped == "WebBookmarkTypeLeaf" => {}
                _ => {}
            }
            current_key.clear();
        } else if line == "</dict>" && !last_url.is_empty() {
            let t = if last_title.is_empty() {
                last_url.clone()
            } else {
                last_title.clone()
            };
            out.push((t, last_url.clone(), current_folder.clone()));
            last_url.clear();
            last_title.clear();
        }
    }
    out
}

fn extract_xml_tag(line: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let rest = line.strip_prefix(&open)?;
    let inner = rest.strip_suffix(&close)?;
    Some(inner.to_string())
}

// ============================================================================
// PASSWORDS MANAGER & MULTI-BROWSER / PASSWORD-MANAGER IMPORTERS
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordEntry {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub username: String,
    pub password: String,
    pub notes: String,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct PasswordVault {
    pub entries: Vec<PasswordEntry>,
    next_id: u64,
    master_password: Option<String>,
    pub locked_blob: Option<Vec<u8>>,
}

impl Default for PasswordVault {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 1,
            master_password: None,
            locked_blob: None,
        }
    }
}

impl PasswordVault {
    pub fn default_path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)?;
        Some(home.join(".space_browser").join("passwords_vault.dat"))
    }

    pub fn is_locked(&self) -> bool {
        self.locked_blob.is_some()
    }

    pub fn has_master_password(&self) -> bool {
        self.master_password
            .as_ref()
            .map(|p| !p.is_empty())
            .unwrap_or(false)
    }

    pub fn load_from_default_disk() -> Option<Self> {
        let p = Self::default_path()?;
        if !p.is_file() {
            return None;
        }
        let blob = std::fs::read(&p).ok()?;
        Some(Self::from_encrypted_blob(blob))
    }

    pub fn from_encrypted_blob(blob: Vec<u8>) -> Self {
        match decrypt_vault_payload(&blob, None) {
            VaultDecryptOutcome::Unlocked(plain) => {
                if let Ok(txt) = String::from_utf8(plain) {
                    if let Ok(vault) = Self::from_json(&txt) {
                        return vault;
                    }
                }
                Self::default()
            }
            VaultDecryptOutcome::LockedNeedsMasterPassword => Self {
                entries: Vec::new(),
                next_id: 1,
                master_password: None,
                locked_blob: Some(blob),
            },
            _ => Self::default(),
        }
    }

    pub fn unlock_with_master_password(&mut self, password: &str) -> Result<usize, String> {
        let Some(blob) = self.locked_blob.as_ref() else {
            return Ok(self.entries.len());
        };
        match decrypt_vault_payload(blob, Some(password)) {
            VaultDecryptOutcome::Unlocked(plain) => {
                let txt = String::from_utf8(plain).map_err(|e| e.to_string())?;
                let parsed = Self::from_json(&txt)?;
                self.entries = parsed.entries;
                self.next_id = parsed.next_id;
                self.master_password = Some(password.to_string());
                self.locked_blob = None;
                Ok(self.entries.len())
            }
            VaultDecryptOutcome::WrongMasterPassword => {
                Err("Incorrect Master Password".to_string())
            }
            VaultDecryptOutcome::LockedNeedsMasterPassword => {
                Err("Please enter your Master Password".to_string())
            }
            VaultDecryptOutcome::Corrupt(e) => Err(e),
        }
    }

    pub fn set_master_password(&mut self, new_master: Option<String>) {
        self.master_password = new_master.filter(|s| !s.is_empty());
    }

    pub fn lock_now(&mut self) -> Result<(), String> {
        if !self.has_master_password() {
            return Err("Set a Master Password first before locking the vault".to_string());
        }
        let blob = self.to_encrypted_blob();
        self.entries.clear();
        self.locked_blob = Some(blob);
        Ok(())
    }

    pub fn to_encrypted_blob(&self) -> Vec<u8> {
        if let Some(locked) = &self.locked_blob {
            return locked.clone();
        }
        let json = self.to_json();
        encrypt_vault_payload(json.as_bytes(), self.master_password.as_deref())
    }

    pub fn save_to_default_disk(&self) -> Result<PathBuf, String> {
        let p = Self::default_path().ok_or_else(|| "Could not locate home folder".to_string())?;
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let blob = self.to_encrypted_blob();
        std::fs::write(&p, blob).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
        }
        Ok(p)
    }

    pub fn add_or_update(
        &mut self,
        title: &str,
        url: &str,
        username: &str,
        password: &str,
        notes: &str,
        source: &str,
    ) -> bool {
        let clean_url = url.trim();
        let clean_user = username.trim();
        if clean_url.is_empty() && title.trim().is_empty() && clean_user.is_empty() {
            return false;
        }
        let derived_title = if !title.trim().is_empty() {
            title.trim().to_string()
        } else {
            url::Url::parse(clean_url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.to_string()))
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| clean_url.to_string())
        };
        let norm_url = normalize_bookmark_key(clean_url);
        if let Some(existing) = self.entries.iter_mut().find(|e| {
            normalize_bookmark_key(&e.url) == norm_url
                && e.username.eq_ignore_ascii_case(clean_user)
        }) {
            if !password.is_empty() {
                existing.password = password.to_string();
            }
            if !notes.trim().is_empty() {
                existing.notes = notes.trim().to_string();
            }
            if !derived_title.is_empty() {
                existing.title = derived_title;
            }
            return false;
        }

        let id = self.next_id;
        self.next_id += 1;
        self.entries.push(PasswordEntry {
            id,
            title: derived_title,
            url: clean_url.to_string(),
            username: clean_user.to_string(),
            password: password.to_string(),
            notes: notes.trim().to_string(),
            source: if source.trim().is_empty() {
                "SpaceBrowser".to_string()
            } else {
                source.trim().to_string()
            },
        });
        true
    }

    pub fn remove_by_id(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() != before
    }

    pub fn find_for_url(&self, target_url: &str) -> Option<&PasswordEntry> {
        let target_norm = normalize_bookmark_key(target_url);
        if let Some(exact) = self
            .entries
            .iter()
            .find(|e| normalize_bookmark_key(&e.url) == target_norm)
        {
            return Some(exact);
        }
        let target_host = url::Url::parse(target_url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))?;
        self.entries.iter().find(|e| {
            url::Url::parse(&e.url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
                .as_deref()
                == Some(target_host.as_str())
        })
    }

    pub fn to_json(&self) -> String {
        let mut out = String::from("{\n  \"credentials\": [\n");
        for (idx, e) in self.entries.iter().enumerate() {
            let comma = if idx + 1 < self.entries.len() { "," } else { "" };
            out.push_str(&format!(
                "    {{ \"id\": {}, \"title\": \"{}\", \"url\": \"{}\", \"username\": \"{}\", \"password\": \"{}\", \"notes\": \"{}\", \"source\": \"{}\" }}{}\n",
                e.id,
                json_escape(&e.title),
                json_escape(&e.url),
                json_escape(&e.username),
                json_escape(&e.password),
                json_escape(&e.notes),
                json_escape(&e.source),
                comma
            ));
        }
        out.push_str("  ]\n}\n");
        out
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let root = parse_json(raw)?;
        let arr = root
            .get("credentials")
            .and_then(|v| v.as_arr())
            .ok_or_else(|| "Missing 'credentials' array".to_string())?;
        let mut vault = Self::default();
        for item in arr {
            let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let username = item.get("username").and_then(|v| v.as_str()).unwrap_or("");
            let password = item.get("password").and_then(|v| v.as_str()).unwrap_or("");
            let notes = item.get("notes").and_then(|v| v.as_str()).unwrap_or("");
            let source = item
                .get("source")
                .and_then(|v| v.as_str())
                .unwrap_or("SpaceBrowser");
            vault.add_or_update(title, url, username, password, notes, source);
        }
        Ok(vault)
    }

    pub fn to_chrome_compatible_csv(&self) -> String {
        let mut out = String::from("name,url,username,password,note\n");
        for e in &self.entries {
            out.push_str(&format!(
                "{},{},{},{},{}\n",
                csv_quote(&e.title),
                csv_quote(&e.url),
                csv_quote(&e.username),
                csv_quote(&e.password),
                csv_quote(&e.notes),
            ));
        }
        out
    }

    /// Imports passwords from:
    /// - Google Chrome / Brave / Edge / Vivaldi CSV (`name,url,username,password,note`)
    /// - Apple Safari / macOS Passwords CSV (`Title,URL,Username,Password,Notes,OTPAuth`)
    /// - Mozilla Firefox CSV (`url,username,password,...`)
    /// - Bitwarden CSV (`...,name,notes,...,login_uri,login_username,login_password,...`) & Bitwarden JSON
    /// - 1Password CSV (`Title,Url,Username,Password,Notes`)
    /// - LastPass / KeePass CSV (`url,username,password,extra,name,...` or `Account,Login Name,Password,Web Site,Comments`)
    pub fn import_passwords_from_str(&mut self, raw: &str) -> Result<(usize, usize, String), String> {
        if self.is_locked() {
            return Err("Unlock the Passwords Vault before importing credentials".to_string());
        }
        let trimmed = raw.trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            return Err("Password import file is empty".to_string());
        }

        // JSON formats: Bitwarden JSON or SpaceBrowser Vault JSON
        if trimmed.starts_with('{') {
            let root = parse_json(trimmed)?;
            if let Some(items) = root.get("items").and_then(|v| v.as_arr()) {
                let mut added = 0usize;
                let mut updated = 0usize;
                for item in items {
                    let Some(login) = item.get("login") else {
                        continue;
                    };
                    let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let notes = item.get("notes").and_then(|v| v.as_str()).unwrap_or("");
                    let user = login.get("username").and_then(|v| v.as_str()).unwrap_or("");
                    let pass = login.get("password").and_then(|v| v.as_str()).unwrap_or("");
                    let uri = login
                        .get("uris")
                        .and_then(|v| v.as_arr())
                        .and_then(|a| a.first())
                        .and_then(|u| u.get("uri"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if !pass.is_empty() || !user.is_empty() {
                        if self.add_or_update(name, uri, user, pass, notes, "Bitwarden JSON") {
                            added += 1;
                        } else {
                            updated += 1;
                        }
                    }
                }
                return Ok((added, updated, "Bitwarden JSON".to_string()));
            }
            if let Some(creds) = root.get("credentials").and_then(|v| v.as_arr()) {
                let mut added = 0usize;
                let mut updated = 0usize;
                for item in creds {
                    let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
                    let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
                    let user = item.get("username").and_then(|v| v.as_str()).unwrap_or("");
                    let pass = item.get("password").and_then(|v| v.as_str()).unwrap_or("");
                    let notes = item.get("notes").and_then(|v| v.as_str()).unwrap_or("");
                    if self.add_or_update(title, url, user, pass, notes, "SpaceBrowser JSON") {
                        added += 1;
                    } else {
                        updated += 1;
                    }
                }
                return Ok((added, updated, "SpaceBrowser JSON".to_string()));
            }
            return Err("Unrecognized JSON password export format".to_string());
        }

        // RFC-4180 CSV formats
        let rows = parse_csv_rows(trimmed);
        if rows.len() < 2 {
            return Err("CSV file must contain a header row and at least one credential row".to_string());
        }

        let headers: Vec<String> = rows[0]
            .iter()
            .map(|h| h.trim().to_ascii_lowercase())
            .collect();

        let source_label = if headers.iter().any(|h| h == "login_uri" || h == "login_password") {
            "Bitwarden CSV"
        } else if headers.iter().any(|h| h == "otpauth")
            || (rows[0].iter().any(|h| h.trim() == "Title")
                && rows[0].iter().any(|h| h.trim() == "URL"))
        {
            "Safari / Apple Passwords CSV"
        } else if headers.iter().any(|h| h == "httprealm" || h == "formactionorigin") {
            "Firefox CSV"
        } else if headers.iter().any(|h| h == "grouping") {
            "LastPass CSV"
        } else if headers.iter().any(|h| h == "login name" || h == "web site") {
            "KeePass CSV"
        } else if rows[0].iter().any(|h| h.trim() == "Title") {
            "1Password CSV"
        } else {
            "Chrome / Brave / Edge CSV"
        };

        let find_col = |candidates: &[&str]| -> Option<usize> {
            for &cand in candidates {
                if let Some(idx) = headers.iter().position(|h| h == cand) {
                    return Some(idx);
                }
            }
            None
        };

        let title_col = find_col(&["name", "title", "account", "service"]);
        let url_col = find_col(&[
            "url",
            "login_uri",
            "website",
            "web site",
            "origin",
            "formactionorigin",
            "uri",
        ]);
        let user_col = find_col(&[
            "username",
            "login_username",
            "login name",
            "user",
            "email",
            "login",
        ]);
        let pass_col = find_col(&["password", "login_password", "pass"]);
        let notes_col = find_col(&["note", "notes", "extra", "comments"]);

        if pass_col.is_none() && user_col.is_none() {
            return Err(format!(
                "Could not identify username/password columns in CSV header: {:?}",
                rows[0]
            ));
        }

        let mut added = 0usize;
        let mut updated = 0usize;
        for row in &rows[1..] {
            if row.iter().all(|c| c.trim().is_empty()) {
                continue;
            }
            let get_cell = |col: Option<usize>| -> &str {
                col.and_then(|i| row.get(i))
                    .map(|s| s.as_str())
                    .unwrap_or("")
            };
            let title = get_cell(title_col);
            let url = get_cell(url_col);
            let user = get_cell(user_col);
            let pass = get_cell(pass_col);
            let notes = get_cell(notes_col);
            if url.trim().is_empty() && title.trim().is_empty() && user.trim().is_empty() {
                continue;
            }
            if self.add_or_update(title, url, user, pass, notes, source_label) {
                added += 1;
            } else {
                updated += 1;
            }
        }

        Ok((added, updated, source_label.to_string()))
    }
}

fn csv_quote(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Full RFC-4180 CSV parser supporting quoted fields, embedded newlines, and escaped `""` quotes.
pub fn parse_csv_rows(input: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    let _ = chars.next();
                    current_field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current_field.push(ch);
            }
        } else {
            match ch {
                '"' if current_field.trim().is_empty() => {
                    current_field.clear();
                    in_quotes = true;
                }
                ',' => {
                    current_row.push(std::mem::take(&mut current_field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        let _ = chars.next();
                    }
                    current_row.push(std::mem::take(&mut current_field));
                    rows.push(std::mem::take(&mut current_row));
                }
                '\n' => {
                    current_row.push(std::mem::take(&mut current_field));
                    rows.push(std::mem::take(&mut current_row));
                }
                other => current_field.push(other),
            }
        }
    }
    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field);
        rows.push(current_row);
    }
    rows
}

// ============================================================================
// UNIFIED FAVORITES & PASSWORDS MANAGER UI STATE & RENDERER
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultTab {
    Favorites,
    Passwords,
}

#[derive(Debug, Clone)]
pub enum VaultUiAction {
    None,
    Navigate(String),
    NavigateAndAutofill {
        url: String,
        username: String,
        password: String,
    },
    CopyText(String, String),
    RequestImportBookmarksDialog,
    RequestExportBookmarksDialog,
    RequestImportPasswordsDialog,
    RequestExportPasswordsDialog,
    FavoritesChanged(String),
    PasswordsChanged(String),
    Toast(String),
}

#[derive(Debug, Clone)]
pub struct VaultUiState {
    pub open: bool,
    pub active_tab: VaultTab,
    pub fav_search: String,
    pub fav_folder_filter: String,
    pub new_fav_title: String,
    pub new_fav_url: String,
    pub new_fav_folder: String,
    pub new_fav_pinned: bool,

    pub pw_search: String,
    pub new_pw_title: String,
    pub new_pw_url: String,
    pub new_pw_user: String,
    pub new_pw_pass: String,
    pub new_pw_notes: String,
    pub revealed_pw_ids: BTreeSet<u64>,
    pub master_unlock_input: String,
    pub new_master_input: String,
    pub status_banner: String,
}

impl Default for VaultUiState {
    fn default() -> Self {
        Self {
            open: false,
            active_tab: VaultTab::Favorites,
            fav_search: String::new(),
            fav_folder_filter: "All".to_string(),
            new_fav_title: String::new(),
            new_fav_url: String::new(),
            new_fav_folder: "Toolbar".to_string(),
            new_fav_pinned: true,
            pw_search: String::new(),
            new_pw_title: String::new(),
            new_pw_url: String::new(),
            new_pw_user: String::new(),
            new_pw_pass: String::new(),
            new_pw_notes: String::new(),
            revealed_pw_ids: BTreeSet::new(),
            master_unlock_input: String::new(),
            new_master_input: String::new(),
            status_banner: String::new(),
        }
    }
}

pub fn render_favorites_and_passwords_window(
    ctx: &egui::Context,
    ui_state: &mut VaultUiState,
    favorites: &mut FavoritesStore,
    passwords: &mut PasswordVault,
    current_page_title: &str,
    current_page_url: &str,
    dialog_busy: bool,
) -> VaultUiAction {
    if !ui_state.open {
        return VaultUiAction::None;
    }

    let mut action = VaultUiAction::None;
    let mut keep_open = ui_state.open;

    egui::Window::new("★ All Favorites & 🔑 Passwords Manager")
        .open(&mut keep_open)
        .resizable(true)
        .default_width(780.0)
        .default_height(580.0)
        .show(ctx, |ui| {
            // Top Tab Switcher
            ui.horizontal(|ui| {
                let fav_lbl = format!("★ All Favorites & Bookmarks ({})", favorites.entries.len());
                let pw_lbl = if passwords.is_locked() {
                    "🔑 Passwords Manager (🔒 Locked)".to_string()
                } else {
                    format!("🔑 Passwords Manager ({})", passwords.entries.len())
                };
                if ui
                    .selectable_label(
                        ui_state.active_tab == VaultTab::Favorites,
                        RichText::new(fav_lbl).size(13.5).strong(),
                    )
                    .clicked()
                {
                    ui_state.active_tab = VaultTab::Favorites;
                }
                ui.separator();
                if ui
                    .selectable_label(
                        ui_state.active_tab == VaultTab::Passwords,
                        RichText::new(pw_lbl).size(13.5).strong(),
                    )
                    .clicked()
                {
                    ui_state.active_tab = VaultTab::Passwords;
                }
            });

            if !ui_state.status_banner.is_empty() {
                ui.add_space(4.0);
                ui.colored_label(Color32::from_rgb(56, 189, 248), &ui_state.status_banner);
            }
            ui.separator();

            match ui_state.active_tab {
                VaultTab::Favorites => {
                    action = render_favorites_tab(
                        ui,
                        ui_state,
                        favorites,
                        current_page_title,
                        current_page_url,
                        dialog_busy,
                    );
                }
                VaultTab::Passwords => {
                    action = render_passwords_tab(
                        ui,
                        ui_state,
                        passwords,
                        current_page_title,
                        current_page_url,
                        dialog_busy,
                    );
                }
            }
        });

    ui_state.open = keep_open;
    action
}

fn render_favorites_tab(
    ui: &mut egui::Ui,
    ui_state: &mut VaultUiState,
    favorites: &mut FavoritesStore,
    current_page_title: &str,
    current_page_url: &str,
    dialog_busy: bool,
) -> VaultUiAction {
    let mut action = VaultUiAction::None;

    // Import / Export / Quick Add Action Bar
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(
                RichText::new("🌐 Auto-Import from Installed Browsers")
                    .color(Color32::from_rgb(56, 189, 248))
                    .strong(),
            )
            .on_hover_text(
                "Automatically scans Safari, Chrome, Brave, Edge, Vivaldi, Arc, and Firefox profiles",
            )
            .clicked()
        {
            let (added, sources) = favorites.import_from_installed_browsers();
            let msg = if sources.is_empty() {
                "ℹ No new bookmarks found in local browser profiles (or use 'Import Bookmarks File…' for Safari/Firefox exports)".to_string()
            } else {
                format!(
                    "✔ Imported {} bookmark(s) from {}",
                    added,
                    sources.join(", ")
                )
            };
            ui_state.status_banner = msg.clone();
            action = VaultUiAction::FavoritesChanged(msg);
        }

        if ui
            .add_enabled(
                !dialog_busy,
                egui::Button::new("📂 Import Bookmarks File (HTML / JSON / CSV)…"),
            )
            .on_hover_text(
                "Import bookmarks.html (Safari/Chrome/Firefox/Edge), Chrome Bookmarks JSON, or CSV",
            )
            .clicked()
        {
            action = VaultUiAction::RequestImportBookmarksDialog;
        }

        if ui
            .add_enabled(
                !dialog_busy,
                egui::Button::new("💾 Export Favorites (.html)…"),
            )
            .clicked()
        {
            action = VaultUiAction::RequestExportBookmarksDialog;
        }

        if ui.button("➕ Bookmark Current Page").clicked() {
            let t = if current_page_title.trim().is_empty() {
                current_page_url
            } else {
                current_page_title
            };
            favorites.add_or_update(t, current_page_url, "Toolbar", true);
            let msg = format!("★ Added '{}' to Favorites", t);
            ui_state.status_banner = msg.clone();
            action = VaultUiAction::FavoritesChanged(msg);
        }

        if ui
            .button("🧹 Clear Imported")
            .on_hover_text("Remove imported bookmarks while keeping SpaceBrowser Toolbar & Built-in Spaces")
            .clicked()
        {
            let removed = favorites.remove_imported();
            let msg = format!("🗑 Removed {} imported bookmark(s)", removed);
            ui_state.status_banner = msg.clone();
            action = VaultUiAction::FavoritesChanged(msg);
        }
    });

    ui.add_space(4.0);

    ui.collapsing("➕ Add Custom Favorite", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Title:");
            ui.add(egui::TextEdit::singleline(&mut ui_state.new_fav_title).desired_width(150.0));
            ui.label("URL:");
            ui.add(
                egui::TextEdit::singleline(&mut ui_state.new_fav_url)
                    .hint_text("space:// or https://")
                    .desired_width(220.0),
            );
            ui.label("Folder:");
            ui.add(egui::TextEdit::singleline(&mut ui_state.new_fav_folder).desired_width(105.0));
            ui.checkbox(&mut ui_state.new_fav_pinned, "Pin to Top Bar");
            if ui.button("✔ Add").clicked() && !ui_state.new_fav_url.trim().is_empty() {
                favorites.add_or_update(
                    &ui_state.new_fav_title,
                    &ui_state.new_fav_url,
                    &ui_state.new_fav_folder,
                    ui_state.new_fav_pinned,
                );
                let msg = format!("★ Added favorite '{}'", ui_state.new_fav_url.trim());
                ui_state.new_fav_title.clear();
                ui_state.new_fav_url.clear();
                ui_state.status_banner = msg.clone();
                action = VaultUiAction::FavoritesChanged(msg);
            }
        });
    });

    ui.add_space(4.0);

    // Search + Folder Filter Row
    ui.horizontal_wrapped(|ui| {
        ui.label("🔍 Search:");
        ui.add(
            egui::TextEdit::singleline(&mut ui_state.fav_search)
                .hint_text("Filter by title, URL, or folder…")
                .desired_width(240.0),
        );
        if !ui_state.fav_search.is_empty() && ui.small_button("✖").clicked() {
            ui_state.fav_search.clear();
        }
        ui.separator();
        let all_folders = favorites.folders();
        if ui
            .selectable_label(ui_state.fav_folder_filter == "All", "All Folders")
            .clicked()
        {
            ui_state.fav_folder_filter = "All".to_string();
        }
        for folder in all_folders {
            let sel = ui_state.fav_folder_filter == folder;
            if ui.selectable_label(sel, &folder).clicked() {
                ui_state.fav_folder_filter = folder;
            }
        }
    });

    ui.add_space(6.0);

    let q = ui_state.fav_search.trim().to_ascii_lowercase();
    let folder_filter = ui_state.fav_folder_filter.clone();
    let snapshot: Vec<FavoriteEntry> = favorites
        .entries
        .iter()
        .filter(|e| {
            (folder_filter == "All" || e.folder == folder_filter)
                && (q.is_empty()
                    || e.title.to_ascii_lowercase().contains(&q)
                    || e.url.to_ascii_lowercase().contains(&q)
                    || e.folder.to_ascii_lowercase().contains(&q))
        })
        .cloned()
        .collect();

    egui::ScrollArea::vertical()
        .max_height(390.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if snapshot.is_empty() {
                ui.label("No favorites match your filter.");
                return;
            }
            for entry in snapshot {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        let pin_lbl = if entry.pinned_to_bar {
                            RichText::new("📌 Bar").color(Color32::from_rgb(251, 191, 36))
                        } else {
                            RichText::new("📍 Pin").color(Color32::from_rgb(148, 163, 184))
                        };
                        if ui
                            .small_button(pin_lbl)
                            .on_hover_text(if entry.pinned_to_bar {
                                "Pinned to Menu Bar Row 2 — click to unpin"
                            } else {
                                "Click to pin this favorite to Menu Bar Row 2"
                            })
                            .clicked()
                        {
                            favorites.set_pinned(entry.id, !entry.pinned_to_bar);
                            action = VaultUiAction::FavoritesChanged(format!(
                                "Updated bar pin for '{}'",
                                entry.title
                            ));
                        }

                        if ui
                            .link(RichText::new(&entry.title).strong())
                            .on_hover_text(&entry.url)
                            .clicked()
                        {
                            action = VaultUiAction::Navigate(entry.url.clone());
                        }

                        ui.label(
                            RichText::new(format!("[{}]", entry.folder))
                                .size(11.0)
                                .color(Color32::from_rgb(168, 85, 247)),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button(
                                    RichText::new("🗑 Remove").color(Color32::from_rgb(248, 113, 113)),
                                )
                                .clicked()
                            {
                                favorites.remove_by_id(entry.id);
                                let msg = format!("🗑 Removed favorite '{}'", entry.title);
                                ui_state.status_banner = msg.clone();
                                action = VaultUiAction::FavoritesChanged(msg);
                            }
                            if ui.small_button("📋 Copy URL").clicked() {
                                action = VaultUiAction::CopyText(
                                    entry.url.clone(),
                                    format!("📋 Copied {}", entry.url),
                                );
                            }
                            if ui.small_button("🚀 Open").clicked() {
                                action = VaultUiAction::Navigate(entry.url.clone());
                            }
                        });
                    });
                    ui.monospace(
                        RichText::new(&entry.url)
                            .size(11.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                });
            }
        });

    action
}

fn render_passwords_tab(
    ui: &mut egui::Ui,
    ui_state: &mut VaultUiState,
    passwords: &mut PasswordVault,
    current_page_title: &str,
    current_page_url: &str,
    dialog_busy: bool,
) -> VaultUiAction {
    let mut action = VaultUiAction::None;

    if passwords.is_locked() {
        ui.group(|ui| {
            ui.label(
                RichText::new("🔒 Vault is Encrypted & Locked with Your Master Password")
                    .size(14.0)
                    .color(Color32::from_rgb(251, 191, 36))
                    .strong(),
            );
            ui.horizontal(|ui| {
                ui.label("Master Password:");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut ui_state.master_unlock_input)
                        .password(true)
                        .desired_width(220.0),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter || ui.button("🔓 Unlock Vault").clicked() {
                    match passwords.unlock_with_master_password(&ui_state.master_unlock_input) {
                        Ok(n) => {
                            ui_state.master_unlock_input.clear();
                            let msg = format!("🔓 Unlocked {} saved credential(s)", n);
                            ui_state.status_banner = msg.clone();
                            action = VaultUiAction::Toast(msg);
                        }
                        Err(e) => {
                            ui_state.status_banner = format!("✖ {}", e);
                        }
                    }
                }
            });
        });
        return action;
    }

    // Top Import / Export / Security Bar
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                !dialog_busy,
                egui::Button::new(
                    RichText::new("📂 Import Passwords (CSV / JSON)…")
                        .color(Color32::from_rgb(56, 189, 248))
                        .strong(),
                ),
            )
            .on_hover_text(
                "Supports Chrome, Safari / Apple Passwords, Firefox, Edge, Brave, Bitwarden (CSV & JSON), 1Password, LastPass & KeePass",
            )
            .clicked()
        {
            action = VaultUiAction::RequestImportPasswordsDialog;
        }

        if ui
            .add_enabled(
                !dialog_busy,
                egui::Button::new("💾 Export Passwords (.csv)…"),
            )
            .clicked()
        {
            action = VaultUiAction::RequestExportPasswordsDialog;
        }

        if ui.button("🎲 Generate Strong Password").clicked() {
            let gen = generate_strong_password(20);
            ui_state.new_pw_pass = gen.clone();
            ui_state.status_banner =
                "🎲 Generated 20-char password & copied to clipboard!".to_string();
            action = VaultUiAction::CopyText(
                gen,
                "🎲 Generated & copied strong 20-char password".to_string(),
            );
        }

        if passwords.has_master_password() && ui.button("🔒 Lock Vault Now").clicked() {
            if let Err(e) = passwords.lock_now() {
                ui_state.status_banner = e;
            } else {
                ui_state.revealed_pw_ids.clear();
                ui_state.status_banner = "🔒 Passwords Vault locked".to_string();
            }
        }
    });

    ui.add_space(4.0);

    ui.collapsing(
        "🛡 Vault Encryption & Optional Master Password (SHA-256 + HMAC Authenticated)",
        |ui| {
            ui.label(
                RichText::new(
                    "Credentials are always stored encrypted on disk (~/.space_browser/passwords_vault.dat, mode 0600). Optionally set a Master Password so unlocking is required.",
                )
                .size(11.5)
                .color(Color32::from_rgb(148, 163, 184)),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("New Master Password:");
                ui.add(
                    egui::TextEdit::singleline(&mut ui_state.new_master_input)
                        .password(true)
                        .desired_width(180.0),
                );
                if ui.button("🔐 Set Master Password").clicked()
                    && !ui_state.new_master_input.is_empty()
                {
                    passwords.set_master_password(Some(ui_state.new_master_input.clone()));
                    ui_state.new_master_input.clear();
                    let msg = "🔐 Master Password enabled & encrypted vault updated".to_string();
                    ui_state.status_banner = msg.clone();
                    action = VaultUiAction::PasswordsChanged(msg);
                }
                if passwords.has_master_password() && ui.button("🔓 Remove Master Password").clicked()
                {
                    passwords.set_master_password(None);
                    let msg = "✔ Removed Master Password requirement".to_string();
                    ui_state.status_banner = msg.clone();
                    action = VaultUiAction::PasswordsChanged(msg);
                }
            });
        },
    );

    ui.collapsing("➕ Add New Login Credential", |ui| {
        egui::Grid::new("add_credential_grid")
            .num_columns(4)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Site / Title:");
                ui.add(
                    egui::TextEdit::singleline(&mut ui_state.new_pw_title)
                        .hint_text(current_page_title)
                        .desired_width(160.0),
                );
                ui.label("URL:");
                ui.add(
                    egui::TextEdit::singleline(&mut ui_state.new_pw_url)
                        .hint_text(current_page_url)
                        .desired_width(240.0),
                );
                ui.end_row();

                ui.label("Username:");
                ui.add(egui::TextEdit::singleline(&mut ui_state.new_pw_user).desired_width(160.0));
                ui.label("Password:");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.new_pw_pass).desired_width(175.0),
                    );
                    if ui
                        .small_button("🎲")
                        .on_hover_text("Generate strong password")
                        .clicked()
                    {
                        ui_state.new_pw_pass = generate_strong_password(20);
                    }
                });
                ui.end_row();

                ui.label("Notes:");
                ui.add(egui::TextEdit::singleline(&mut ui_state.new_pw_notes).desired_width(160.0));
                if ui.button("📍 Use Current Page URL").clicked() {
                    ui_state.new_pw_url = current_page_url.to_string();
                    if ui_state.new_pw_title.is_empty() {
                        ui_state.new_pw_title = current_page_title.to_string();
                    }
                }
                if ui.button("✔ Save Credential").clicked() {
                    let target_u = if ui_state.new_pw_url.trim().is_empty() {
                        current_page_url.to_string()
                    } else {
                        ui_state.new_pw_url.clone()
                    };
                    passwords.add_or_update(
                        &ui_state.new_pw_title,
                        &target_u,
                        &ui_state.new_pw_user,
                        &ui_state.new_pw_pass,
                        &ui_state.new_pw_notes,
                        "SpaceBrowser",
                    );
                    ui_state.new_pw_title.clear();
                    ui_state.new_pw_url.clear();
                    ui_state.new_pw_user.clear();
                    ui_state.new_pw_pass.clear();
                    ui_state.new_pw_notes.clear();
                    let msg = format!("🔑 Saved login for {}", target_u);
                    ui_state.status_banner = msg.clone();
                    action = VaultUiAction::PasswordsChanged(msg);
                }
                ui.end_row();
            });
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("🔍 Search Vault:");
        ui.add(
            egui::TextEdit::singleline(&mut ui_state.pw_search)
                .hint_text("Search site, URL, username, or notes…")
                .desired_width(280.0),
        );
        if !ui_state.pw_search.is_empty() && ui.small_button("✖").clicked() {
            ui_state.pw_search.clear();
        }
        ui.label(
            RichText::new("Tip: Export CSV from Safari/Chrome/Firefox/Bitwarden/1Password Settings → Import above")
                .size(11.0)
                .color(Color32::from_rgb(148, 163, 184)),
        );
    });

    ui.add_space(6.0);

    let q = ui_state.pw_search.trim().to_ascii_lowercase();
    let snapshot: Vec<PasswordEntry> = passwords
        .entries
        .iter()
        .filter(|e| {
            q.is_empty()
                || e.title.to_ascii_lowercase().contains(&q)
                || e.url.to_ascii_lowercase().contains(&q)
                || e.username.to_ascii_lowercase().contains(&q)
                || e.notes.to_ascii_lowercase().contains(&q)
                || e.source.to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    egui::ScrollArea::vertical()
        .max_height(360.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if snapshot.is_empty() {
                ui.label(
                    "No saved credentials yet. Click '📂 Import Passwords (CSV / JSON)…' or '➕ Add New Login Credential'.",
                );
                return;
            }

            for entry in snapshot {
                let is_revealed = ui_state.revealed_pw_ids.contains(&entry.id);
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&entry.title).strong());
                        ui.label(
                            RichText::new(format!("[{}]", entry.source))
                                .size(11.0)
                                .color(Color32::from_rgb(56, 189, 248)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button(
                                    RichText::new("🗑 Remove").color(Color32::from_rgb(248, 113, 113)),
                                )
                                .clicked()
                            {
                                passwords.remove_by_id(entry.id);
                                ui_state.revealed_pw_ids.remove(&entry.id);
                                let msg = format!("🗑 Removed login '{}'", entry.title);
                                ui_state.status_banner = msg.clone();
                                action = VaultUiAction::PasswordsChanged(msg);
                            }
                            if ui
                                .small_button(
                                    RichText::new("🚀 Launch & Fill")
                                        .color(Color32::from_rgb(251, 191, 36)),
                                )
                                .on_hover_text("Open URL and auto-fill username & password")
                                .clicked()
                                && !entry.url.is_empty()
                            {
                                action = VaultUiAction::NavigateAndAutofill {
                                    url: entry.url.clone(),
                                    username: entry.username.clone(),
                                    password: entry.password.clone(),
                                };
                            }
                            if ui.small_button("📋 Pass").clicked() {
                                action = VaultUiAction::CopyText(
                                    entry.password.clone(),
                                    format!("📋 Copied password for {}", entry.title),
                                );
                            }
                            if ui.small_button("📋 User").clicked() {
                                action = VaultUiAction::CopyText(
                                    entry.username.clone(),
                                    format!("📋 Copied username for {}", entry.title),
                                );
                            }
                            if ui
                                .small_button(if is_revealed { "🙈 Hide" } else { "👁 Show" })
                                .clicked()
                            {
                                if is_revealed {
                                    ui_state.revealed_pw_ids.remove(&entry.id);
                                } else {
                                    ui_state.revealed_pw_ids.insert(entry.id);
                                }
                            }
                        });
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(
                            RichText::new(&entry.url)
                                .size(11.0)
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                        ui.separator();
                        ui.label(format!("👤 {}", entry.username));
                        ui.separator();
                        if is_revealed {
                            ui.monospace(
                                RichText::new(&entry.password)
                                    .color(Color32::from_rgb(253, 224, 71)),
                            );
                        } else {
                            ui.monospace("••••••••••••");
                        }
                        if !entry.notes.is_empty() {
                            ui.separator();
                            ui.label(
                                RichText::new(&entry.notes)
                                    .size(11.0)
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );
                        }
                    });
                });
            }
        });

    action
}

pub fn build_webview_autofill_script(username: &str, password: &str) -> String {
    let u = json_escape(username);
    let p = json_escape(password);
    format!(
        r#"(function() {{
            var u = "{u}";
            var p = "{p}";
            function setVal(el, val) {{
                if (!el) return;
                el.focus();
                el.value = val;
                el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                el.dispatchEvent(new Event('change', {{ bubbles: true }}));
            }}
            var pw = document.querySelector('input[type="password"]');
            if (pw) {{
                setVal(pw, p);
                var form = pw.form || document;
                var usr = form.querySelector('input[type="email"], input[name*="user" i], input[name*="login" i], input[name*="email" i], input[type="text"]');
                if (usr) setVal(usr, u);
            }}
        }})();"#
    )
}

#[allow(dead_code)]
pub fn autofill_sml_state(state: &mut HashMap<String, String>, username: &str, password: &str) {
    for u_key in ["username", "user", "email", "login", "account"] {
        if state.contains_key(u_key) {
            state.insert(u_key.to_string(), username.to_string());
        }
    }
    for p_key in ["password", "pass", "pwd", "secret"] {
        if state.contains_key(p_key) {
            state.insert(p_key.to_string(), password.to_string());
        }
    }
}
