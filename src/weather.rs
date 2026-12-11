//! Weather from Open-Meteo (free, no key), place search (Open-Meteo geocoding) and approximate
//! location from the internet address (ipapi.co).

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sky {
    Sunny,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
    ClearNight,
}

/// WMO weather code → icon.
pub fn sky(code: i64, is_day: bool) -> Sky {
    match code {
        0 | 1 if !is_day => Sky::ClearNight,
        0 => Sky::Sunny,
        1 | 2 => Sky::Partly,
        3 => Sky::Cloudy,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95..=99 => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

pub fn sky_key(s: Sky) -> &'static str {
    match s {
        Sky::Sunny => "w_sunny",
        Sky::Partly => "w_partly",
        Sky::Cloudy => "w_cloudy",
        Sky::Fog => "w_fog",
        Sky::Rain => "w_rain",
        Sky::Snow => "w_snow",
        Sky::Storm => "w_storm",
        Sky::ClearNight => "w_clear_night",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Day {
    pub date: String,
    pub code: i64,
    pub max: f64,
    pub min: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Weather {
    pub place: String,
    pub temp: f64,
    pub feels: f64,
    pub code: i64,
    pub is_day: bool,
    pub days: Vec<Day>,
    pub night_code: i64,
    pub night_temp: f64,
    pub updated: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

pub fn forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}\
         &current=temperature_2m,apparent_temperature,weather_code,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min\
         &hourly=temperature_2m,weather_code&timezone=auto&forecast_days=6"
    )
}

pub fn geocode_url(name: &str, country: &str, lang: &str) -> String {
    format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=10&language={lang}&format=json&countryCode={country}",
        crate::util::url_encode(name.trim())
    )
}

pub const IP_URL: &str = "https://ipapi.co/json/";

fn arr<'a>(v: &'a Value, a: &str, b: &str) -> Option<&'a Vec<Value>> {
    v.get(a)?.get(b)?.as_array()
}

pub fn parse(json: &str, place: &str, now: i64) -> Result<Weather, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let cur = v.get("current").ok_or("no current weather")?;
    let num = |x: &Value, k: &str| x.get(k).and_then(Value::as_f64).ok_or(format!("no {k}"));
    let dates = arr(&v, "daily", "time").ok_or("no daily")?;
    let codes = arr(&v, "daily", "weather_code").ok_or("no daily codes")?;
    let maxs = arr(&v, "daily", "temperature_2m_max").ok_or("no max")?;
    let mins = arr(&v, "daily", "temperature_2m_min").ok_or("no min")?;
    let mut days = Vec::new();
    for i in 0..dates.len().min(codes.len()).min(maxs.len()).min(mins.len()) {
        days.push(Day {
            date: dates[i].as_str().unwrap_or("").to_string(),
            code: codes[i].as_i64().unwrap_or(3),
            max: maxs[i].as_f64().unwrap_or(0.0),
            min: mins[i].as_f64().unwrap_or(0.0),
        });
    }
    if days.is_empty() {
        return Err("no days".into());
    }
    // tonight: today 21:00 … tomorrow 06:00
    let (mut night_temp, mut night_code) = (f64::MAX, 0);
    if let (Some(ht), Some(htemp), Some(hcode)) =
        (arr(&v, "hourly", "time"), arr(&v, "hourly", "temperature_2m"), arr(&v, "hourly", "weather_code"))
    {
        let today = &days[0].date;
        let tomorrow = days.get(1).map(|d| d.date.clone()).unwrap_or_default();
        for i in 0..ht.len().min(htemp.len()).min(hcode.len()) {
            let t = ht[i].as_str().unwrap_or("");
            let hour: u32 = t.get(11..13).and_then(|h| h.parse().ok()).unwrap_or(12);
            let tonight = (t.starts_with(today.as_str()) && hour >= 21) || (t.starts_with(tomorrow.as_str()) && hour <= 6);
            if tonight {
                let temp = htemp[i].as_f64().unwrap_or(0.0);
                night_temp = night_temp.min(temp);
                if t.starts_with(tomorrow.as_str()) && hour == 0 {
                    night_code = hcode[i].as_i64().unwrap_or(0);
                }
            }
        }
    }
    if night_temp == f64::MAX {
        night_temp = days[0].min;
        night_code = days[0].code;
    }
    Ok(Weather {
        place: place.to_string(),
        temp: num(cur, "temperature_2m")?,
        feels: num(cur, "apparent_temperature")?,
        code: cur.get("weather_code").and_then(Value::as_i64).unwrap_or(3),
        is_day: cur.get("is_day").and_then(Value::as_i64).unwrap_or(1) == 1,
        days,
        night_code,
        night_temp,
        updated: now,
    })
}

pub fn parse_geocode(json: &str) -> Vec<Place> {
    let v: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(_) => return vec![],
    };
    let mut out = Vec::new();
    for r in v.get("results").and_then(Value::as_array).into_iter().flatten() {
        let (Some(lat), Some(lon), Some(name)) = (r["latitude"].as_f64(), r["longitude"].as_f64(), r["name"].as_str()) else {
            continue;
        };
        let mut full = name.to_string();
        if let Some(c) = r["country"].as_str() {
            full.push_str(", ");
            full.push_str(c);
        }
        out.push(Place { name: full, lat, lon });
    }
    out
}

pub fn parse_ip(json: &str) -> Option<Place> {
    let v: Value = serde_json::from_str(json).ok()?;
    Some(Place {
        name: v["city"].as_str()?.to_string(),
        lat: v["latitude"].as_f64()?,
        lon: v["longitude"].as_f64()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"current":{"time":"2026-12-11T14:00","temperature_2m":-2.4,"apparent_temperature":-6.8,"weather_code":3,"is_day":1},
      "daily":{"time":["2026-12-11","2026-12-12","2026-12-13"],"weather_code":[3,73,0],"temperature_2m_max":[1.2,-0.5,2.0],"temperature_2m_min":[-4.1,-6.0,-3.3]},
      "hourly":{"time":["2026-12-11T20:00","2026-12-11T22:00","2026-12-12T00:00","2026-12-12T05:00","2026-12-12T09:00"],
                "temperature_2m":[-3.0,-4.5,-5.2,-6.1,-2.0],"weather_code":[3,2,1,1,3]}}"#;

    #[test]
    fn parse_forecast() {
        let w = parse(SAMPLE, "Rīga", 1).unwrap();
        assert_eq!(w.temp, -2.4);
        assert_eq!(w.feels, -6.8);
        assert_eq!(w.days.len(), 3);
        assert_eq!(w.days[1].code, 73);
        assert_eq!(w.night_temp, -6.1);
        assert_eq!(w.night_code, 1);
        assert!(parse("{}", "x", 0).is_err());
    }

    #[test]
    fn codes_to_icons() {
        assert_eq!(sky(0, true), Sky::Sunny);
        assert_eq!(sky(0, false), Sky::ClearNight);
        assert_eq!(sky(61, true), Sky::Rain);
        assert_eq!(sky(75, true), Sky::Snow);
        assert_eq!(sky(95, true), Sky::Storm);
        assert_eq!(sky(45, true), Sky::Fog);
        assert_eq!(sky(3, false), Sky::Cloudy);
    }

    #[test]
    fn places() {
        let g = r#"{"results":[{"name":"Rīga","latitude":56.946,"longitude":24.10589,"country":"Latvija"}]}"#;
        let p = parse_geocode(g);
        assert_eq!(p[0].name, "Rīga, Latvija");
        assert!(parse_geocode(r#"{"generationtime_ms":0.1}"#).is_empty());
        let ip = parse_ip(r#"{"city":"Riga","latitude":56.95,"longitude":24.1}"#).unwrap();
        assert_eq!(ip.name, "Riga");
        assert!(geocode_url("Rīga", "LV", "lv").contains("name=R%C4%AB"));
    }
}
