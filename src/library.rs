//! Picture folder: downloaded pictures with a .json description next to each,
//! "Liked" subfolder (never deleted), clean-up by age and size, list of disliked pictures.

use crate::util::{date_str, safe_name, Rng};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub id: String,
    pub source: String,
    /// category text key, e.g. "cat_sea" (or "cat_own")
    pub category: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub page: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub prompt: Option<String>,
    /// what is on the picture (title, description or tags)
    #[serde(default)]
    pub title: String,
    /// where it was taken
    #[serde(default)]
    pub place: String,
    /// GPS position (latitude, longitude)
    #[serde(default)]
    pub geo: Option<(f64, f64)>,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    pub saved: i64,
}

pub const IMAGE_EXT: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

pub fn is_image(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| IMAGE_EXT.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false)
}

pub struct Library {
    pub dir: PathBuf,
}

impl Library {
    pub fn new(dir: impl Into<PathBuf>) -> Library {
        Library { dir: dir.into() }
    }

    pub fn liked_dir(&self) -> PathBuf {
        self.dir.join("Liked")
    }

    pub fn key(source: &str, id: &str) -> String {
        format!("{}_{}", safe_name(source), safe_name(id))
    }

    /// Saves a downloaded picture and its description; returns the picture path.
    pub fn save(&self, bytes: &[u8], ext: &str, meta: &Meta) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(&self.dir)?;
        let name = format!("{}_{}.{}", date_str(meta.saved), Self::key(&meta.source, &meta.id), ext);
        let p = self.dir.join(name);
        let tmp = p.with_extension("part");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, &p)?;
        std::fs::write(p.with_extension("json"), serde_json::to_vec_pretty(meta).unwrap_or_default())?;
        Ok(p)
    }

    pub fn meta(p: &Path) -> Option<Meta> {
        serde_json::from_slice(&std::fs::read(p.with_extension("json")).ok()?).ok()
    }

    fn images_in(d: &Path) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d)
            .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && is_image(p)).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    /// All pictures (main folder + Liked).
    pub fn pictures(&self) -> Vec<PathBuf> {
        let mut v = Self::images_in(&self.dir);
        v.extend(Self::images_in(&self.liked_dir()));
        v
    }

    pub fn is_liked(&self, p: &Path) -> bool {
        p.parent().map(|d| d == self.liked_dir()).unwrap_or(false)
    }

    /// Already downloaded (in the folder or in Liked)?
    pub fn has(&self, source: &str, id: &str) -> bool {
        let k = format!("_{}.", Self::key(source, id));
        self.pictures().iter().any(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.contains(&k)).unwrap_or(false))
    }

    /// Moves a picture (and its description) to Liked; returns the new path.
    pub fn like(&self, p: &Path) -> std::io::Result<PathBuf> {
        if self.is_liked(p) || !p.starts_with(&self.dir) {
            return Ok(p.to_path_buf());
        }
        let ld = self.liked_dir();
        std::fs::create_dir_all(&ld)?;
        let np = ld.join(p.file_name().unwrap_or_default());
        std::fs::rename(p, &np)?;
        let _ = std::fs::rename(p.with_extension("json"), np.with_extension("json"));
        Ok(np)
    }

    /// Deletes a picture of our folder and its description (pictures of other folders are never deleted).
    pub fn delete(&self, p: &Path) {
        if p.starts_with(&self.dir) {
            let _ = std::fs::remove_file(p);
            let _ = std::fs::remove_file(p.with_extension("json"));
        }
    }

    fn age_time(p: &Path) -> i64 {
        if let Some(m) = Self::meta(p) {
            if m.saved > 0 {
                return m.saved;
            }
        }
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(i64::MAX)
    }

    /// Deletes old pictures (not Liked, not those in `keep`); then the oldest ones while the folder is over the limit.
    pub fn cleanup(&self, keep_days: u32, size_limit_mb: u32, keep: &[PathBuf], now: i64) -> usize {
        let mut removed = 0;
        let mut files: Vec<(i64, u64, PathBuf)> = Self::images_in(&self.dir)
            .into_iter()
            .map(|p| (Self::age_time(&p), std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0), p))
            .collect();
        files.sort();
        let protected = |p: &Path| keep.iter().any(|k| k == p);
        if keep_days > 0 {
            let limit = now - keep_days as i64 * 86_400;
            files.retain(|(t, _, p)| {
                if *t < limit && !protected(p) {
                    self.delete(p);
                    removed += 1;
                    false
                } else {
                    true
                }
            });
        }
        if size_limit_mb > 0 {
            let max = size_limit_mb as u64 * 1_048_576;
            let mut total: u64 = files.iter().map(|f| f.1).sum();
            for (_, size, p) in &files {
                if total <= max {
                    break;
                }
                if protected(p) {
                    continue;
                }
                self.delete(p);
                total = total.saturating_sub(*size);
                removed += 1;
            }
        }
        // descriptions left without a picture
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("json")
                    && !IMAGE_EXT.iter().any(|x| p.with_extension(x).exists())
                {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
        removed
    }

    /// A random saved picture (offline mode), of the category when possible.
    pub fn random(&self, category: Option<&str>, rng: &mut Rng, not: &[PathBuf]) -> Option<PathBuf> {
        let all: Vec<PathBuf> = self.pictures().into_iter().filter(|p| !not.contains(p)).collect();
        if let Some(c) = category {
            let same: Vec<&PathBuf> = all.iter().filter(|p| Self::meta(p).map(|m| m.category == c).unwrap_or(false)).collect();
            if !same.is_empty() {
                return Some(same[rng.below(same.len())].clone());
            }
        }
        if all.is_empty() { None } else { Some(all[rng.below(all.len())].clone()) }
    }

    /// (pictures, bytes, liked)
    pub fn stats(&self) -> (usize, u64, usize) {
        let all = self.pictures();
        let bytes = all.iter().map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();
        let liked = all.iter().filter(|p| self.is_liked(p)).count();
        (all.len(), bytes, liked)
    }
}

/// Disliked pictures ("source_id" lines) in %APPDATA%\Wallpapers\disliked.txt.
pub struct Disliked {
    path: PathBuf,
    pub set: HashSet<String>,
}

impl Disliked {
    pub fn load(path: PathBuf) -> Disliked {
        let set = std::fs::read_to_string(&path).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        Disliked { path, set }
    }
    pub fn contains(&self, source: &str, id: &str) -> bool {
        self.set.contains(&Library::key(source, id))
    }
    pub fn add(&mut self, source: &str, id: &str) {
        if self.set.insert(Library::key(source, id)) {
            if let Some(d) = self.path.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
                let _ = writeln!(f, "{}", Library::key(source, id));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wp-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn meta(id: &str, saved: i64, cat: &str) -> Meta {
        Meta { id: id.into(), source: "wallhaven".into(), category: cat.into(), saved, ..Default::default() }
    }

    #[test]
    fn save_like_cleanup() {
        let d = tmp("lib");
        let lib = Library::new(&d);
        let now = 2_000_000_000;
        let old = lib.save(b"old", "jpg", &meta("a1", now - 30 * 86_400, "cat_sea")).unwrap();
        let old_liked = lib.save(b"old2", "jpg", &meta("a2", now - 40 * 86_400, "cat_sea")).unwrap();
        let current = lib.save(b"cur", "jpg", &meta("a3", now - 25 * 86_400, "cat_space")).unwrap();
        let fresh = lib.save(b"fresh", "png", &meta("a4", now - 86_400, "cat_sea")).unwrap();
        assert!(lib.has("wallhaven", "a1"));
        assert!(!lib.has("wallhaven", "zz"));
        let liked = lib.like(&old_liked).unwrap();
        assert!(lib.is_liked(&liked));
        assert_eq!(Library::meta(&liked).unwrap().id, "a2");
        let removed = lib.cleanup(20, 0, &[current.clone()], now);
        assert_eq!(removed, 1);
        assert!(!old.exists() && !old.with_extension("json").exists());
        assert!(liked.exists() && current.exists() && fresh.exists());
        assert_eq!(lib.stats().0, 3);
        assert_eq!(lib.stats().2, 1);
        let mut r = Rng::seeded(7);
        let p = lib.random(Some("cat_space"), &mut r, &[]).unwrap();
        assert_eq!(p, current);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn size_limit_removes_oldest() {
        let d = tmp("size");
        let lib = Library::new(&d);
        let big = vec![0u8; 700_000];
        let a = lib.save(&big, "jpg", &meta("s1", 100, "x")).unwrap();
        let b = lib.save(&big, "jpg", &meta("s2", 200, "x")).unwrap();
        assert_eq!(lib.cleanup(0, 1, &[], 300), 1);
        assert!(!a.exists() && b.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn disliked_list() {
        let d = tmp("dis");
        let mut x = Disliked::load(d.join("disliked.txt"));
        x.add("bing", "OHR.Abc");
        let y = Disliked::load(d.join("disliked.txt"));
        assert!(y.contains("bing", "OHR.Abc"));
        assert!(!y.contains("bing", "other"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
