use crate::models::Palette;
use image::imageops::FilterType;
use image::DynamicImage;
use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Mutex;

const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024; // 64 MB LRU budget
const MAX_ARTWORK_DIM: u32 = 512;

pub struct ArtworkCache {
    cache_dir: PathBuf,
    http: reqwest::Client,
    mem_lru: Mutex<LruStore>,
}

struct LruStore {
    entries: HashMap<String, Vec<u8>>,
    order: VecDeque<String>,
    total_bytes: usize,
}

impl LruStore {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            total_bytes: 0,
        }
    }

    fn get(&mut self, key: &str) -> Option<Vec<u8>> {
        if let Some(data) = self.entries.get(key).cloned() {
            self.order.retain(|k| k != key);
            self.order.push_back(key.to_string());
            return Some(data);
        }
        None
    }

    fn insert(&mut self, key: String, data: Vec<u8>) {
        if self.entries.contains_key(&key) {
            if let Some(old) = self.entries.remove(&key) {
                self.total_bytes = self.total_bytes.saturating_sub(old.len());
            }
            self.order.retain(|k| k != &key);
        }
        self.total_bytes += data.len();
        self.entries.insert(key.clone(), data);
        self.order.push_back(key);

        while self.total_bytes > MAX_CACHE_BYTES {
            if let Some(evicted_key) = self.order.pop_front() {
                if let Some(old) = self.entries.remove(&evicted_key) {
                    self.total_bytes = self.total_bytes.saturating_sub(old.len());
                }
            } else {
                break;
            }
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.total_bytes = 0;
    }
}

fn hash_key(url: &str) -> String {
    let mut h: u64 = 14695981039346656037;
    for b in url.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    format!("{h:016x}")
}

impl ArtworkCache {
    pub fn new(cache_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&cache_dir);
        Self {
            cache_dir,
            http: reqwest::Client::builder()
                .user_agent("Luma/0.1")
                .timeout(std::time::Duration::from_secs(8))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
            mem_lru: Mutex::new(LruStore::new()),
        }
    }

    pub fn clear_memory(&self) {
        self.mem_lru.lock().unwrap().clear();
    }

    pub async fn get_or_fetch_webp_and_palette(
        &self,
        url_or_data: &str,
    ) -> Result<(String, Palette), String> {
        let key = hash_key(url_or_data);
        let disk_path = self.cache_dir.join(format!("{key}.webp"));

        let mem_hit = self.mem_lru.lock().unwrap().get(&key);
        if let Some(bytes) = mem_hit {
            let palette = tokio::task::spawn_blocking(move || extract_palette_from_bytes(&bytes))
                .await
                .unwrap_or_default();
            return Ok((disk_path.to_string_lossy().to_string(), palette));
        }

        if let Ok(bytes) = std::fs::read(&disk_path) {
            self.mem_lru.lock().unwrap().insert(key.clone(), bytes.clone());
            let palette = tokio::task::spawn_blocking(move || extract_palette_from_bytes(&bytes))
                .await
                .unwrap_or_default();
            return Ok((disk_path.to_string_lossy().to_string(), palette));
        }

        let raw_bytes = if let Some(b64) = url_or_data.strip_prefix("data:image/") {
            let comma = b64.find(',').ok_or("Invalid data URL")?;
            base64_decode(&b64[comma + 1..])?
        } else {
            let resp = self
                .http
                .get(url_or_data)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            resp.bytes().await.map_err(|e| e.to_string())?.to_vec()
        };

        let disk_clone = disk_path.clone();
        let (webp_bytes, palette) = tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, Palette), String> {
            let img = image::load_from_memory(&raw_bytes).map_err(|e| e.to_string())?;
            let resized = if img.width() > MAX_ARTWORK_DIM || img.height() > MAX_ARTWORK_DIM {
                img.resize(MAX_ARTWORK_DIM, MAX_ARTWORK_DIM, FilterType::Triangle)
            } else {
                img
            };
            let palette = extract_palette_from_image(&resized);

            let mut out = Vec::new();
            resized
                .write_to(&mut Cursor::new(&mut out), image::ImageFormat::WebP)
                .map_err(|e| e.to_string())?;
            let _ = std::fs::write(&disk_clone, &out);
            Ok((out, palette))
        })
        .await
        .map_err(|e| e.to_string())??;

        self.mem_lru.lock().unwrap().insert(key, webp_bytes);
        Ok((disk_path.to_string_lossy().to_string(), palette))
    }
}

pub fn extract_palette_from_bytes(bytes: &[u8]) -> Palette {
    match image::load_from_memory(bytes) {
        Ok(img) => extract_palette_from_image(&img),
        Err(_) => Palette::default(),
    }
}

pub fn extract_palette_from_image(img: &DynamicImage) -> Palette {
    let small = img.resize_exact(64, 64, FilterType::Nearest).to_rgb8();
    let mut sum_r: u64 = 0;
    let mut sum_g: u64 = 0;
    let mut sum_b: u64 = 0;
    let mut count: u64 = 0;

    let mut best_sat: f32 = -1.0;
    let mut acc_rgb = (130u8, 175u8, 255u8);

    let mut bright_luma: f32 = -1.0;
    let mut bright_rgb = (240u8, 245u8, 255u8);

    for px in small.pixels() {
        let (r, g, b) = (px[0], px[1], px[2]);
        let max = r.max(g).max(b) as f32;
        let min = r.min(g).min(b) as f32;
        let luma = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;

        if luma > 25.0 && luma < 235.0 {
            sum_r += r as u64;
            sum_g += g as u64;
            sum_b += b as u64;
            count += 1;
        }

        let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
        let score = sat * (1.0 - ((luma - 140.0).abs() / 160.0).min(1.0));
        if score > best_sat {
            best_sat = score;
            acc_rgb = (r, g, b);
        }

        if luma > bright_luma && sat > 0.15 {
            bright_luma = luma;
            bright_rgb = (r, g, b);
        }
    }

    let avg = if count > 0 {
        (
            (sum_r / count) as u8,
            (sum_g / count) as u8,
            (sum_b / count) as u8,
        )
    } else {
        (180, 200, 255)
    };

    Palette {
        primary: format!("rgba({}, {}, {}, 0.95)", bright_rgb.0, bright_rgb.1, bright_rgb.2),
        secondary: format!("rgba({}, {}, {}, 0.78)", avg.0, avg.1, avg.2),
        glow: format!("rgba({}, {}, {}, 0.48)", acc_rgb.0, acc_rgb.1, acc_rgb.2),
    }
}

fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for &b in input.as_bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return Err("Invalid base64 byte".to_string()),
        };
        buf = (buf << 6) | val as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lru_evicts_over_budget() {
        let mut store = LruStore::new();
        let chunk = vec![1u8; 20 * 1024 * 1024]; // 20 MB
        store.insert("a".into(), chunk.clone());
        store.insert("b".into(), chunk.clone());
        store.insert("c".into(), chunk.clone());
        store.insert("d".into(), chunk); // 80 MB > 64 MB
        assert!(store.total_bytes <= MAX_CACHE_BYTES);
        assert!(store.get("a").is_none());
        assert!(store.get("d").is_some());
    }
}
