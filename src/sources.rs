//! Picture sources: request addresses and reading of their answers (no network code here,
//! so everything can be tested). The download itself is in worker.rs.

use crate::util::url_encode;
use serde_json::Value;

/// One picture found by a source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub id: String,
    pub url: String,
    pub author: String,
    pub page: String,
    /// extra request headers for the download
    pub headers: Vec<(String, String)>,
    /// Unsplash asks to call this address when a picture is used
    pub ping: Option<String>,
    /// what is on the picture (title, description or tags)
    pub title: String,
    /// where it was taken, e.g. "Fitz Roy, Patagonia, Argentina"
    pub place: String,
    /// GPS position (latitude, longitude) when the source knows it
    pub geo: Option<(f64, f64)>,
    /// day when the picture was uploaded, "YYYY-MM-DD" (empty = unknown)
    pub created: String,
}

/// True when the text names a year (1900–2099) other than `year`, e.g. "Happy New Year 2015".
pub fn has_other_year(text: &str, year: u32) -> bool {
    let b = text.as_bytes();
    let mut i = 0;
    while i + 4 <= b.len() {
        let is_year = b[i..i + 4].iter().all(u8::is_ascii_digit)
            && (b[i] == b'1' && b[i + 1] == b'9' || b[i] == b'2' && b[i + 1] == b'0')
            && (i == 0 || !b[i - 1].is_ascii_digit())
            && (i + 4 == b.len() || !b[i + 4].is_ascii_digit());
        if is_year && text[i..i + 4].parse::<u32>().ok() != Some(year) {
            return true;
        }
        i += 1;
    }
    false
}

/// Bing "copyright": "Place, Country (© Author/Agency)" → (place, author).
fn split_copyright(s: &str) -> (String, String) {
    match s.rfind(" (©").or_else(|| s.rfind("(©")) {
        Some(i) => (s[..i].trim().to_string(), s[i..].trim().trim_start_matches('(').trim_end_matches(')').trim().to_string()),
        None => (String::new(), s.trim().to_string()),
    }
}

fn text(v: &Value) -> String {
    v.as_str().map(|s| s.trim().replace(['\n', '\r'], " ")).unwrap_or_default()
}

pub type Headers = Vec<(String, String)>;

fn h(k: &str, v: &str) -> (String, String) {
    (k.to_string(), v.to_string())
}

fn parse(json: &str) -> Value {
    serde_json::from_str(json).unwrap_or(Value::Null)
}

// ---------------------------------------------------------------- Bing (picture of the day, UHD)

pub fn bing_url(lang: &str) -> String {
    let mkt = match lang {
        "lv" => "lv-LV",
        "ru" => "ru-RU",
        "uk" => "uk-UA",
        _ => "en-US",
    };
    format!("https://www.bing.com/HPImageArchive.aspx?format=js&idx=0&n=8&mkt={mkt}")
}

pub fn parse_bing(json: &str) -> Vec<Found> {
    let v = parse(json);
    let mut out = Vec::new();
    for im in v["images"].as_array().into_iter().flatten() {
        let Some(base) = im["urlbase"].as_str() else { continue };
        let id = base.rsplit("id=").next().unwrap_or(base).trim_start_matches("OHR.").to_string();
        let (place, author) = split_copyright(im["copyright"].as_str().unwrap_or("Bing"));
        out.push(Found {
            id: id.split('_').next().unwrap_or(&id).to_string(),
            url: format!("https://www.bing.com{base}_UHD.jpg"),
            // other markets send just "Info" as the title
            title: Some(text(&im["title"])).filter(|t| !t.eq_ignore_ascii_case("info")).unwrap_or_default(),
            place,
            author: if author.is_empty() { "Bing".into() } else { author },
            page: im["copyrightlink"].as_str().unwrap_or("https://www.bing.com").to_string(),
            ..Default::default()
        });
    }
    out
}

// ---------------------------------------------------------------- Wallhaven (no key for safe pictures)

pub fn wallhaven_url(query: &str, min_w: u32, min_h: u32, seed: u64) -> String {
    format!(
        "https://wallhaven.cc/api/v1/search?q={}&categories=100&purity=100&atleast={min_w}x{min_h}&ratios=landscape&sorting=random&seed={}",
        url_encode(query),
        seed % 1_000_000
    )
}

/// Newest pictures first (no random seed): for categories that want only fresh pictures.
pub fn wallhaven_new_url(query: &str, min_w: u32, min_h: u32) -> String {
    format!(
        "https://wallhaven.cc/api/v1/search?q={}&categories=100&purity=100&atleast={min_w}x{min_h}&ratios=landscape&sorting=date_added&order=desc",
        url_encode(query)
    )
}

pub fn parse_wallhaven(json: &str) -> Vec<Found> {
    let v = parse(json);
    let mut out = Vec::new();
    for d in v["data"].as_array().into_iter().flatten() {
        // only safe-for-work pictures, whatever the server says
        if d["purity"].as_str().unwrap_or("sfw") != "sfw" {
            continue;
        }
        let (Some(id), Some(path)) = (d["id"].as_str(), d["path"].as_str()) else { continue };
        out.push(Found {
            id: id.to_string(),
            url: path.to_string(),
            author: "wallhaven.cc".into(),
            page: d["url"].as_str().unwrap_or("").to_string(),
            created: text(&d["created_at"]).chars().take(10).collect(),
            ..Default::default()
        });
    }
    out
}

/// Details of one Wallhaven picture (the search answer has no tags).
pub fn wallhaven_info_url(id: &str) -> String {
    format!("https://wallhaven.cc/api/v1/w/{}", url_encode(id))
}

/// Tags of a Wallhaven picture as "mountain, lake, forest" (at most 8).
pub fn parse_wallhaven_tags(json: &str) -> String {
    let v = parse(json);
    let tags: Vec<String> = v["data"]["tags"].as_array().into_iter().flatten().map(|t| text(&t["name"])).filter(|s| !s.is_empty()).take(8).collect();
    tags.join(", ")
}

// ---------------------------------------------------------------- NASA Astronomy Picture of the Day

pub fn nasa_url(key: &str) -> String {
    let k = if key.trim().is_empty() { "DEMO_KEY" } else { key.trim() };
    format!("https://api.nasa.gov/planetary/apod?api_key={}&count=6&thumbs=false", url_encode(k))
}

pub fn parse_nasa(json: &str) -> Vec<Found> {
    let v = parse(json);
    let mut out = Vec::new();
    for a in v.as_array().into_iter().flatten() {
        if a["media_type"].as_str() != Some("image") {
            continue;
        }
        let Some(url) = a["hdurl"].as_str().or_else(|| a["url"].as_str()) else { continue };
        let date = a["date"].as_str().unwrap_or("");
        out.push(Found {
            id: date.to_string(),
            url: url.to_string(),
            author: a["copyright"].as_str().map(|s| s.trim().replace('\n', " ")).unwrap_or_else(|| "NASA".into()),
            page: format!("https://apod.nasa.gov/apod/ap{}.html", date.replace('-', "").get(2..).unwrap_or("")),
            title: text(&a["title"]),
            ..Default::default()
        });
    }
    out
}

// ---------------------------------------------------------------- Unsplash (free personal key)

pub fn unsplash_request(query: &str, key: &str) -> (String, Headers) {
    (
        format!("https://api.unsplash.com/photos/random?query={}&orientation=landscape&content_filter=high", url_encode(query)),
        vec![h("Authorization", &format!("Client-ID {}", key.trim())), h("Accept-Version", "v1")],
    )
}

pub fn parse_unsplash(json: &str, width: u32, key: &str) -> Vec<Found> {
    let v = parse(json);
    let Some(raw) = v["urls"]["raw"].as_str() else { return vec![] };
    let sep = if raw.contains('?') { '&' } else { '?' };
    let loc = &v["location"];
    let mut place = text(&loc["name"]);
    if place.is_empty() {
        place = [text(&loc["city"]), text(&loc["country"])].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ");
    }
    let geo = match (loc["position"]["latitude"].as_f64(), loc["position"]["longitude"].as_f64()) {
        (Some(la), Some(lo)) if la != 0.0 || lo != 0.0 => Some((la, lo)),
        _ => None,
    };
    let mut title = text(&v["description"]);
    if title.is_empty() {
        title = text(&v["alt_description"]);
    }
    vec![Found {
        created: text(&v["created_at"]).chars().take(10).collect(),
        title,
        place,
        geo,
        id: v["id"].as_str().unwrap_or("").to_string(),
        url: format!("{raw}{sep}w={width}&fm=jpg&q=85"),
        author: v["user"]["name"].as_str().unwrap_or("Unsplash").to_string(),
        page: v["links"]["html"].as_str().unwrap_or("").to_string(),
        ping: v["links"]["download_location"].as_str().map(|s| s.to_string()),
        headers: vec![h("Authorization", &format!("Client-ID {}", key.trim()))],
    }]
}

// ---------------------------------------------------------------- Pexels (free personal key)

pub fn pexels_request(query: &str, key: &str, page: usize) -> (String, Headers) {
    (
        format!("https://api.pexels.com/v1/search?query={}&orientation=landscape&size=large&per_page=40&page={page}", url_encode(query)),
        vec![h("Authorization", key.trim())],
    )
}

pub fn parse_pexels(json: &str) -> Vec<Found> {
    let v = parse(json);
    let mut out = Vec::new();
    for p in v["photos"].as_array().into_iter().flatten() {
        let Some(url) = p["src"]["original"].as_str() else { continue };
        out.push(Found {
            id: p["id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
            url: url.to_string(),
            author: p["photographer"].as_str().unwrap_or("Pexels").to_string(),
            title: text(&p["alt"]),
            page: p["url"].as_str().unwrap_or("").to_string(),
            ..Default::default()
        });
    }
    out
}

// ---------------------------------------------------------------- AI pictures

/// Prompt from the category words (or the user's own prompt).
pub fn ai_prompt(query: &str, own: &str) -> String {
    if !own.trim().is_empty() {
        return own.trim().to_string();
    }
    format!("beautiful {query}, wide desktop wallpaper, highly detailed, sharp focus, natural light, no text, no watermark")
}

pub fn pollinations_url(prompt: &str, seed: u64) -> String {
    format!(
        "https://image.pollinations.ai/prompt/{}?width=1920&height=1080&nologo=true&seed={}",
        url_encode(prompt),
        seed % 1_000_000_000
    )
}

pub fn openai_request(prompt: &str, key: &str) -> (String, Headers, Vec<u8>) {
    let body = serde_json::json!({"model": "gpt-image-1", "prompt": prompt, "size": "1536x1024", "n": 1});
    (
        "https://api.openai.com/v1/images/generations".into(),
        vec![h("Authorization", &format!("Bearer {}", key.trim())), h("Content-Type", "application/json")],
        body.to_string().into_bytes(),
    )
}

/// The base64 picture in an OpenAI answer.
pub fn parse_openai(json: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let v = parse(json);
    let b = v["data"][0]["b64_json"].as_str()?;
    base64::engine::general_purpose::STANDARD.decode(b).ok()
}

pub fn stability_request(prompt: &str, key: &str) -> (String, Headers, Vec<u8>) {
    let boundary = "----WallpapersFormBoundary7d2a";
    let mut body = Vec::new();
    for (name, val) in [("prompt", prompt), ("aspect_ratio", "16:9"), ("output_format", "jpeg")] {
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n").as_bytes());
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (
        "https://api.stability.ai/v2beta/stable-image/generate/core".into(),
        vec![
            h("Authorization", &format!("Bearer {}", key.trim())),
            h("Accept", "image/*"),
            h("Content-Type", &format!("multipart/form-data; boundary={boundary}")),
        ],
        body,
    )
}

/// Smallest usable size of a picture: pictures from the internet must be about Full HD (1920×1080, a little
/// less is allowed), otherwise they look blurry on the desktop; other pictures only must not be tiny.
pub fn big_enough(w: u32, h: u32, strict: bool) -> bool {
    if strict { w >= 1900 && h >= 1000 } else { w >= 1000 && h >= 500 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bing() {
        let j = r#"{"images":[{"urlbase":"/th?id=OHR.SnowyOwl_EN-US123","title":"Winter guest","copyright":"Snowy owl, Ontario, Canada (© Someone/Getty)","copyrightlink":"https://x"}]}"#;
        let f = parse_bing(j);
        assert_eq!(f[0].id, "SnowyOwl");
        assert_eq!(f[0].title, "Winter guest");
        assert_eq!(f[0].place, "Snowy owl, Ontario, Canada");
        assert_eq!(f[0].author, "© Someone/Getty");
        assert_eq!(split_copyright("Just text"), (String::new(), "Just text".to_string()));
        assert_eq!(parse_wallhaven_tags(r#"{"data":{"tags":[{"name":"mountain"},{"name":"lake"}]}}"#), "mountain, lake");
        assert_eq!(f[0].url, "https://www.bing.com/th?id=OHR.SnowyOwl_EN-US123_UHD.jpg");
        assert!(bing_url("lv").ends_with("mkt=lv-LV"));
    }

    #[test]
    fn other_years() {
        assert!(has_other_year("Happy New Year 2015", 2027));
        assert!(has_other_year("fireworks, 2025, night", 2027));
        assert!(has_other_year("new year 2026", 2027));
        assert!(!has_other_year("New Year 2027, snow", 2027));
        assert!(!has_other_year("fireworks, city, 4000x3000, id 120250", 2027));
        assert!(!has_other_year("", 2027));
        assert!(has_other_year("2027 and 1999", 2027));
    }

    #[test]
    fn wallhaven_dates() {
        let j = r#"{"data":[{"id":"a","path":"https://w/a.jpg","url":"https://wallhaven.cc/w/a","purity":"sfw","created_at":"2026-12-02 10:11:12"}]}"#;
        assert_eq!(parse_wallhaven(j)[0].created, "2026-12-02");
        assert!(wallhaven_new_url("new year", 1920, 1080).contains("sorting=date_added&order=desc"));
    }

    #[test]
    fn wallhaven() {
        let j = r#"{"data":[{"id":"abc","path":"https://w.wallhaven.cc/full/ab/wallhaven-abc.jpg","url":"https://wallhaven.cc/w/abc","purity":"sfw"},
                            {"id":"bad","path":"https://x/y.jpg","purity":"sketchy"}]}"#;
        let f = parse_wallhaven(j);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].id, "abc");
        assert!(wallhaven_url("sea ocean", 3840, 2160, 5).contains("q=sea%20ocean&categories=100&purity=100&atleast=3840x2160"));
    }

    #[test]
    fn nasa() {
        let j = r#"[{"date":"2024-05-01","media_type":"image","hdurl":"https://apod.nasa.gov/a.jpg","copyright":"\nJohn"},
                    {"date":"2024-05-02","media_type":"video","url":"https://youtube"}]"#;
        let f = parse_nasa(j);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].author, "John");
        assert_eq!(f[0].page, "https://apod.nasa.gov/apod/ap240501.html");
    }

    #[test]
    fn unsplash_and_pexels() {
        let j = r#"{"id":"u1","urls":{"raw":"https://images.unsplash.com/photo-1?ixid=x"},"user":{"name":"Anna"},
                    "links":{"html":"https://unsplash.com/p","download_location":"https://api.unsplash.com/photos/u1/download"}}"#;
        let f = parse_unsplash(j, 3840, "k");
        assert_eq!(f[0].url, "https://images.unsplash.com/photo-1?ixid=x&w=3840&fm=jpg&q=85");
        assert_eq!(f[0].ping.as_deref(), Some("https://api.unsplash.com/photos/u1/download"));
        let p = r#"{"photos":[{"id":77,"url":"https://pexels.com/p/77","photographer":"Ben","src":{"original":"https://images.pexels.com/77.jpeg"}}]}"#;
        let f = parse_pexels(p);
        assert_eq!(f[0].id, "77");
        assert_eq!(f[0].author, "Ben");
    }

    #[test]
    fn ai() {
        assert!(ai_prompt("sea", "").starts_with("beautiful sea"));
        assert_eq!(ai_prompt("sea", " red boat "), "red boat");
        assert!(pollinations_url("a b", 12).starts_with("https://image.pollinations.ai/prompt/a%20b?width=1920"));
        let (_, hd, body) = stability_request("x", "k");
        assert!(String::from_utf8(body).unwrap().contains("name=\"prompt\"\r\n\r\nx\r\n"));
        assert!(hd.iter().any(|(k, v)| k == "Content-Type" && v.contains("boundary=")));
        let j = r#"{"data":[{"b64_json":"aGVsbG8="}]}"#;
        assert_eq!(parse_openai(j).unwrap(), b"hello");
    }

    #[test]
    fn resolution_minimum() {
        assert!(big_enough(1920, 1080, true));
        assert!(big_enough(3840, 2160, true));
        assert!(!big_enough(1280, 720, true));
        assert!(!big_enough(1600, 900, true));
        assert!(!big_enough(1080, 1920, true)); // portrait
        assert!(big_enough(1536, 1024, false));
        assert!(!big_enough(800, 600, false));
    }
}
