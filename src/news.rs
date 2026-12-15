//! News for the news widget: the list of RSS feeds per country and language, reading of RSS / Atom
//! (no network code here, so everything can be tested) and choosing the newest headlines.
//!
//! Only these pages are used: Latvian, English and Ukrainian ones. There are no Russian pages
//! (no Russian-language feeds, no ".ru" / "rus." addresses): a test checks the list.

use serde::{Deserialize, Serialize};

/// How many headlines the widget shows.
pub const COUNT: usize = 5;

/// One headline.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub title: String,
    pub link: String,
    /// site name, e.g. "delfi.lv"
    pub source: String,
    /// country code (LV, UA, EU) it was chosen for
    #[serde(default)]
    pub country: String,
    /// publication time, Unix seconds (0 = unknown)
    pub time: i64,
}

/// A feed to read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feed {
    pub url: &'static str,
    pub source: &'static str,
    pub country: &'static str,
}

const fn f(url: &'static str, source: &'static str, country: &'static str) -> Feed {
    Feed { url, source, country }
}

/// Feeds for one country (index in config::NEWS_COUNTRIES) and news language (0 en, 1 lv, 2 uk).
/// When a country has no feed in the language, the English one is used.
pub fn feeds_for(country: usize, lang: usize) -> Vec<Feed> {
    match (country, lang) {
        // Latvia
        (0, 1) => vec![f("https://www.delfi.lv/rss/index.xml", "delfi.lv", "LV"), f("https://www.lsm.lv/rss/", "lsm.lv", "LV")],
        (0, _) => vec![f("https://eng.lsm.lv/rss/", "eng.lsm.lv", "LV")],
        // Ukraine
        (1, 2) => vec![
            f("https://www.pravda.com.ua/rss/", "pravda.com.ua", "UA"),
            f("https://www.ukrinform.ua/rss/block-lastnews", "ukrinform.ua", "UA"),
        ],
        (1, _) => vec![
            f("https://www.ukrinform.net/rss/block-lastnews", "ukrinform.net", "UA"),
            f("https://kyivindependent.com/news-archive/rss", "kyivindependent.com", "UA"),
        ],
        // the world / Europe
        _ => vec![f("https://www.euronews.com/rss?level=theme&name=news", "euronews.com", "EU")],
    }
}

/// All feeds for the chosen countries (bits) and language.
pub fn feeds(country_bits: u32, lang: usize) -> Vec<Feed> {
    (0..3).filter(|i| country_bits >> i & 1 == 1).flat_map(|i| feeds_for(i, lang)).collect()
}

// ---------------------------------------------------------------- text helpers

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => name
                .strip_prefix('#')
                .and_then(|n| match n.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok(),
                    None => n.parse().ok(),
                })
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text of a tag value: CDATA taken out, inner tags dropped, entities decoded, spaces collapsed.
fn clean(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if let Some(inner) = s.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")) {
        s = inner.to_string();
    }
    // inner tags (<b>…</b>)
    let mut no_tags = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => no_tags.push(c),
            _ => {}
        }
    }
    decode_entities(&no_tags).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Content of the first `<name ...>…</name>` in `block` (None when there is none).
fn tag<'a>(block: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}");
    let mut from = 0;
    while let Some(i) = block[from..].find(&open) {
        let at = from + i;
        let after = block[at + open.len()..].chars().next()?;
        if after == '>' || after.is_whitespace() || after == '/' {
            let gt = block[at..].find('>')? + at;
            if block[..gt].ends_with('/') {
                return Some("");
            }
            let close = format!("</{name}>");
            let end = block[gt + 1..].find(&close)? + gt + 1;
            return Some(&block[gt + 1..end]);
        }
        from = at + open.len();
    }
    None
}

/// `href="…"` of the first `<link …/>` that has one (Atom).
fn atom_link(block: &str) -> Option<String> {
    let mut from = 0;
    while let Some(i) = block[from..].find("<link") {
        let at = from + i;
        let gt = block[at..].find('>')? + at;
        let head = &block[at..gt];
        if let Some(h) = head.find("href=\"") {
            let v = &head[h + 6..];
            if let Some(e) = v.find('"') {
                let is_alt = !head.contains("rel=\"") || head.contains("rel=\"alternate\"");
                if is_alt {
                    return Some(decode_entities(&v[..e]));
                }
            }
        }
        from = gt;
    }
    None
}

// ---------------------------------------------------------------- dates

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn month_of(name: &str) -> Option<i64> {
    ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
        .iter()
        .position(|m| name.len() >= 3 && name[..3].eq_ignore_ascii_case(m))
        .map(|i| i as i64 + 1)
}

/// "+0200" / "-05:00" / "GMT" / "Z" → seconds east of UTC.
fn zone_secs(z: &str) -> i64 {
    let z = z.trim();
    let (sign, rest) = match z.chars().next() {
        Some('+') => (1, &z[1..]),
        Some('-') => (-1, &z[1..]),
        _ => return 0,
    };
    let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 4 {
        return 0;
    }
    let (h, m): (i64, i64) = (digits[..2].parse().unwrap_or(0), digits[2..4].parse().unwrap_or(0));
    sign * (h * 3600 + m * 60)
}

/// RFC 822 ("Tue, 15 Dec 2026 19:53:00 +0200") or ISO 8601 ("2026-12-15T19:53:00+02:00") → Unix seconds.
pub fn parse_date(s: &str) -> Option<i64> {
    let s = s.trim();
    let b = s.as_bytes();
    if b.len() >= 10 && b[4] == b'-' && b[7] == b'-' {
        let (y, mo, d): (i64, i64, i64) = (s[0..4].parse().ok()?, s[5..7].parse().ok()?, s[8..10].parse().ok()?);
        let (mut hh, mut mi, mut ss, mut off) = (0i64, 0i64, 0i64, 0i64);
        if b.len() >= 16 && (b[10] == b'T' || b[10] == b' ') {
            hh = s[11..13].parse().ok()?;
            mi = s[14..16].parse().ok()?;
            if b.len() >= 19 && b[16] == b':' {
                ss = s[17..19].parse().ok()?;
            }
            let tail = s.get(19..).unwrap_or("");
            let tail = tail.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
            off = zone_secs(tail);
        }
        return Some(days_from_civil(y, mo, d) * 86_400 + hh * 3600 + mi * 60 + ss - off);
    }
    // RFC 822: [Day,] D Mon YYYY [HH:MM[:SS]] [zone]
    let s = s.split_once(',').map(|x| x.1).unwrap_or(s);
    let mut it = s.split_whitespace();
    let d: i64 = it.next()?.parse().ok()?;
    let mo = month_of(it.next()?)?;
    let y: i64 = it.next()?.parse().ok()?;
    let y = if y < 100 { y + 2000 } else { y };
    let (mut hh, mut mi, mut ss) = (0i64, 0i64, 0i64);
    if let Some(t) = it.next() {
        let mut p = t.split(':');
        hh = p.next()?.parse().ok()?;
        mi = p.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        ss = p.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    }
    let off = it.next().map(zone_secs).unwrap_or(0);
    Some(days_from_civil(y, mo, d) * 86_400 + hh * 3600 + mi * 60 + ss - off)
}

// ---------------------------------------------------------------- feeds

/// Only normal web addresses can be opened from the widget.
pub fn safe_link(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://")) && !u.contains(char::is_whitespace)
}

/// Reads the headlines of an RSS or Atom feed.
pub fn parse_feed(xml: &str, source: &str, country: &str) -> Vec<Item> {
    let mut out = Vec::new();
    for (open, close) in [("<item", "</item>"), ("<entry", "</entry>")] {
        let mut rest = xml;
        while let Some(i) = rest.find(open) {
            let block_start = i + open.len();
            // "<item>" or "<item " only (not "<items>")
            let ok = rest[block_start..].chars().next().map(|c| c == '>' || c.is_whitespace()).unwrap_or(false);
            let Some(e) = rest[block_start..].find(close) else { break };
            let block = &rest[block_start..block_start + e];
            rest = &rest[block_start + e + close.len()..];
            if !ok {
                continue;
            }
            let title = tag(block, "title").map(clean).unwrap_or_default();
            let link = tag(block, "link").map(clean).filter(|l| !l.is_empty()).or_else(|| atom_link(block)).unwrap_or_default();
            let date = ["pubDate", "published", "updated", "dc:date"]
                .iter()
                .find_map(|n| tag(block, n))
                .map(clean)
                .and_then(|d| parse_date(&d))
                .unwrap_or(0);
            if !title.is_empty() && safe_link(&link) {
                out.push(Item { title, link, source: source.to_string(), country: country.to_string(), time: date });
            }
        }
    }
    out
}

/// The newest `n` headlines. Every country gets its share (n / number of countries, rounded down), what is left
/// is filled with the newest of the rest; the same headline is shown once. Newest first.
pub fn choose(mut all: Vec<Item>, n: usize) -> Vec<Item> {
    all.sort_by(|a, b| b.time.cmp(&a.time));
    let mut seen: Vec<String> = Vec::new();
    all.retain(|i| {
        let key = i.title.to_lowercase();
        if seen.contains(&key) {
            false
        } else {
            seen.push(key);
            true
        }
    });
    let mut countries: Vec<&str> = Vec::new();
    for i in &all {
        if !countries.contains(&i.country.as_str()) {
            countries.push(&i.country);
        }
    }
    if countries.is_empty() {
        return vec![];
    }
    let quota = (n / countries.len()).max(1);
    let mut picked: Vec<Item> = Vec::new();
    for c in &countries {
        picked.extend(all.iter().filter(|i| &i.country == c).take(quota).cloned());
    }
    for i in &all {
        if picked.len() >= n {
            break;
        }
        if !picked.contains(i) {
            picked.push(i.clone());
        }
    }
    picked.sort_by(|a, b| b.time.cmp(&a.time));
    picked.truncate(n);
    picked
}

/// "5 min" style age: (number, unit key: "news_min" / "news_hour" / "news_day"). None when the time is unknown.
pub fn age(now: i64, time: i64) -> Option<(i64, &'static str)> {
    if time <= 0 {
        return None;
    }
    let d = (now - time).max(0);
    Some(if d < 3600 {
        ((d / 60).max(1), "news_min")
    } else if d < 86_400 {
        (d / 3600, "news_hour")
    } else {
        (d / 86_400, "news_day")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RSS: &str = r#"<?xml version="1.0"?><rss><channel><title>Site</title>
        <item><title><![CDATA[Ņujorkas lidostā sadūrušās divas lidmašīnas]]></title>
          <link>https://www.delfi.lv/1/a</link><pubDate>Tue, 15 Dec 2026 17:38:36 GMT</pubDate></item>
        <item><title>Tom &amp; Jerry &quot;win&quot; &#8211; <b>big</b></title>
          <link>https://example.org/2</link><pubDate>Tue, 15 Dec 2026 19:53:00 +0200</pubDate></item>
        <item><title>No link</title></item>
        <item><title>Bad link</title><link>javascript:alert(1)</link></item>
        </channel></rss>"#;

    #[test]
    fn rss_items() {
        let v = parse_feed(RSS, "delfi.lv", "LV");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].title, "Ņujorkas lidostā sadūrušās divas lidmašīnas");
        assert_eq!(v[0].link, "https://www.delfi.lv/1/a");
        assert_eq!(v[1].title, "Tom & Jerry \"win\" \u{2013} big");
        assert_eq!(v[0].source, "delfi.lv");
        // 19:53 +0200 = 17:53 UTC, 14 min 24 s after the first item
        assert_eq!(v[1].time - v[0].time, 14 * 60 + 24);
    }

    #[test]
    fn atom_items() {
        let a = r#"<feed><title>x</title><entry><title>Hello</title><link rel="alternate" href="https://a.org/x?a=1&amp;b=2"/>
            <updated>2026-12-15T19:53:00+02:00</updated></entry></feed>"#;
        let v = parse_feed(a, "a.org", "EU");
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].link, "https://a.org/x?a=1&b=2");
        assert_eq!(v[0].time, parse_date("Tue, 15 Dec 2026 17:53:00 GMT").unwrap());
    }

    #[test]
    fn dates() {
        assert_eq!(parse_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(parse_date("1970-01-02T00:00:00Z"), Some(86_400));
        assert_eq!(parse_date("2026-12-15T19:53:00+02:00"), parse_date("2026-12-15T17:53:00Z"));
        assert_eq!(parse_date("Tue, 15 Dec 2026 19:53:00 +0200"), parse_date("2026-12-15T17:53:00Z"));
        assert_eq!(parse_date("nonsense"), None);
    }

    fn item(title: &str, country: &str, time: i64) -> Item {
        Item { title: title.into(), link: "https://x.org/".into(), source: "x".into(), country: country.into(), time }
    }

    #[test]
    fn newest_with_a_share_per_country() {
        // Ukraine posts all the time, Latvia less: both are in the list
        let mut all = Vec::new();
        for i in 0..10 {
            all.push(item(&format!("ua {i}"), "UA", 1000 - i));
        }
        all.push(item("lv 1", "LV", 500));
        all.push(item("lv 2", "LV", 400));
        all.push(item("lv 3", "LV", 300));
        let v = choose(all.clone(), 5);
        assert_eq!(v.len(), 5);
        assert_eq!(v.iter().filter(|i| i.country == "LV").count(), 2);
        assert!(v.windows(2).all(|w| w[0].time >= w[1].time));
        // one country: simply the newest
        let ua: Vec<Item> = all.into_iter().filter(|i| i.country == "UA").collect();
        let v = choose(ua, 5);
        assert_eq!(v[0].title, "ua 0");
        assert_eq!(v.len(), 5);
        // the same headline once
        let v = choose(vec![item("Same", "UA", 5), item("same", "LV", 4)], 5);
        assert_eq!(v.len(), 1);
    }

    #[test]
    fn age_text() {
        assert_eq!(age(1000, 0), None);
        assert_eq!(age(1000, 1000), Some((1, "news_min")));
        assert_eq!(age(10_000, 10_000 - 7200), Some((2, "news_hour")));
        assert_eq!(age(1_000_000, 1_000_000 - 3 * 86_400), Some((3, "news_day")));
    }

    #[test]
    fn no_russian_pages() {
        for country in 0..3 {
            for lang in 0..3 {
                for fd in feeds_for(country, lang) {
                    let host = fd.url.split('/').nth(2).unwrap_or("");
                    assert!(!host.ends_with(".ru") && !host.starts_with("rus.") && !host.contains(".ru."), "{}", fd.url);
                    assert!(fd.url.starts_with("https://"), "{}", fd.url);
                }
            }
        }
        assert_eq!(feeds(0b111, 1).len(), 5);
        assert!(feeds(0, 0).is_empty());
    }

    #[test]
    fn links() {
        assert!(safe_link("https://a.org/x"));
        assert!(!safe_link("file:///c:/x"));
        assert!(!safe_link("https://a.org/x y"));
    }
}
