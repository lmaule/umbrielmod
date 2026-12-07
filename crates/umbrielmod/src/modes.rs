//! Display modes reported by `umbriel outputs --json`, and the
//! `output.<name>.mode` value (`WIDTHxHEIGHT[@HZ]` or a keyword) built from
//! a choice of resolution and refresh rate.

/// One mode a monitor advertises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    /// Refresh rate in millihertz.
    pub refresh_mhz: u32,
    pub preferred: bool,
    pub current: bool,
}

/// Mode keywords Umbriel accepts, with labels, in menu order.
pub const KEYWORDS: &[(&str, &str)] = &[
    ("preferred", "Preferred"),
    ("highest_refresh", "Highest refresh rate"),
    ("highest_resolution", "Highest resolution"),
];

/// Read the `modes` array of one entry in `umbriel outputs --json`.
pub fn parse(output: &serde_json::Value) -> Vec<Mode> {
    let Some(list) = output.get("modes").and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    let num = |m: &serde_json::Value, k: &str| m.get(k).and_then(serde_json::Value::as_f64);
    let flag =
        |m: &serde_json::Value, k: &str| m.get(k).and_then(serde_json::Value::as_bool).unwrap_or(false);
    let mut out: Vec<Mode> = list
        .iter()
        .filter_map(|m| {
            let mhz = num(m, "refresh_mhz")
                .or_else(|| num(m, "refresh").map(|hz| hz * 1000.0))
                .unwrap_or(0.0);
            Some(Mode {
                width: num(m, "width")? as u32,
                height: num(m, "height")? as u32,
                refresh_mhz: mhz.round() as u32,
                preferred: flag(m, "preferred"),
                current: flag(m, "current"),
            })
        })
        .filter(|m| m.width > 0 && m.height > 0)
        .collect();
    out.dedup();
    out
}

/// Distinct resolutions, most pixels first.
pub fn resolutions(modes: &[Mode]) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for m in modes {
        if !out.contains(&(m.width, m.height)) {
            out.push((m.width, m.height));
        }
    }
    out.sort_by(|a, b| {
        (u64::from(b.0) * u64::from(b.1))
            .cmp(&(u64::from(a.0) * u64::from(a.1)))
            .then(b.0.cmp(&a.0))
    });
    out
}

/// Distinct refresh rates (mHz) for one resolution, fastest first.
pub fn rates(modes: &[Mode], res: (u32, u32)) -> Vec<u32> {
    let mut out: Vec<u32> = modes
        .iter()
        .filter(|m| (m.width, m.height) == res && m.refresh_mhz > 0)
        .map(|m| m.refresh_mhz)
        .collect();
    out.sort_unstable_by(|a, b| b.cmp(a));
    out.dedup();
    out
}

/// What a `mode` value asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    /// `preferred`, `highest_refresh` or `highest_resolution`.
    Keyword(String),
    /// `WxH`, with a refresh rate in Hz when given.
    Exact { res: (u32, u32), hz: Option<f64> },
    /// Anything else, kept as written.
    Other(String),
}

pub fn parse_setting(value: &str) -> Setting {
    let v = value.trim();
    if KEYWORDS.iter().any(|(k, _)| *k == v) {
        return Setting::Keyword(v.to_owned());
    }
    let (size, hz) = match v.split_once('@') {
        Some((s, hz)) => (s, Some(hz)),
        None => (v, None),
    };
    let res = size
        .split_once(['x', 'X'])
        .and_then(|(w, h)| Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?)));
    let hz = match hz.map(|h| h.trim().trim_end_matches("Hz").trim().parse::<f64>()) {
        None => Ok(None),
        Some(Ok(h)) => Ok(Some(h)),
        Some(Err(_)) => Err(()),
    };
    match (res, hz) {
        (Some(res), Ok(hz)) => Setting::Exact { res, hz },
        _ => Setting::Other(v.to_owned()),
    }
}

/// The rate in `rates` (mHz) closest to `hz`, if one is within 0.5 Hz.
pub fn closest_rate(rates: &[u32], hz: f64) -> Option<u32> {
    rates
        .iter()
        .copied()
        .map(|r| (r, (f64::from(r) / 1000.0 - hz).abs()))
        .filter(|(_, d)| *d < 0.5)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(r, _)| r)
}

/// A rate as written in the config: whole hertz, unless another rate of the
/// same resolution rounds to the same number, then up to three decimals.
pub fn hz_text(mhz: u32, siblings: &[u32]) -> String {
    let whole = (f64::from(mhz) / 1000.0).round() as u32;
    let clash = siblings
        .iter()
        .any(|&s| s != mhz && (f64::from(s) / 1000.0).round() as u32 == whole);
    if !clash {
        return whole.to_string();
    }
    let t = format!("{:.3}", f64::from(mhz) / 1000.0);
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A rate for a menu, such as `59.94 Hz`.
pub fn hz_label(mhz: u32) -> String {
    let t = format!("{:.2}", f64::from(mhz) / 1000.0);
    format!("{} Hz", t.trim_end_matches('0').trim_end_matches('.'))
}

pub fn res_label((w, h): (u32, u32)) -> String {
    format!("{w} × {h}")
}

/// The `mode` value for a resolution and an optional rate (mHz).
pub fn value(modes: &[Mode], res: (u32, u32), mhz: Option<u32>) -> String {
    match mhz {
        Some(r) => format!("{}x{}@{}", res.0, res.1, hz_text(r, &rates(modes, res))),
        None => format!("{}x{}", res.0, res.1),
    }
}

/// The mode Umbriel would pick for a keyword, for showing beside it.
pub fn resolve_keyword(modes: &[Mode], keyword: &str) -> Option<Mode> {
    let px = |m: &Mode| u64::from(m.width) * u64::from(m.height);
    match keyword {
        "preferred" => modes
            .iter()
            .find(|m| m.preferred)
            .or_else(|| modes.iter().max_by_key(|m| (px(m), m.refresh_mhz)))
            .copied(),
        "highest_refresh" => modes.iter().max_by_key(|m| (m.refresh_mhz, px(m))).copied(),
        "highest_resolution" => modes.iter().max_by_key(|m| (px(m), m.refresh_mhz)).copied(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(width: u32, height: u32, refresh_mhz: u32) -> Mode {
        Mode {
            width,
            height,
            refresh_mhz,
            preferred: false,
            current: false,
        }
    }

    #[test]
    fn parses_outputs_json() {
        let json = serde_json::json!({"name": "DP-1", "modes": [
            {"width": 2560, "height": 1440, "refresh_mhz": 165000, "preferred": true, "current": true},
            {"width": 1920, "height": 1080, "refresh_mhz": 59940},
            {"height": 1}
        ]});
        let modes = parse(&json);
        assert_eq!(modes.len(), 2);
        assert!(modes[0].preferred && modes[0].current);
        assert_eq!(modes[1].refresh_mhz, 59940);
    }

    #[test]
    fn lists_resolutions_and_rates() {
        let modes = [
            m(1920, 1080, 60000),
            m(2560, 1440, 60000),
            m(2560, 1440, 165000),
            m(1920, 1080, 59940),
            m(1920, 1080, 60000),
        ];
        assert_eq!(resolutions(&modes), vec![(2560, 1440), (1920, 1080)]);
        assert_eq!(rates(&modes, (1920, 1080)), vec![60000, 59940]);
        assert_eq!(rates(&modes, (800, 600)), Vec::<u32>::new());
    }

    #[test]
    fn writes_mode_values() {
        let modes = [m(1920, 1080, 60000), m(1920, 1080, 59940), m(2560, 1440, 143981)];
        assert_eq!(value(&modes, (1920, 1080), Some(60000)), "1920x1080@60");
        assert_eq!(value(&modes, (1920, 1080), Some(59940)), "1920x1080@59.94");
        assert_eq!(value(&modes, (2560, 1440), Some(143981)), "2560x1440@144");
        assert_eq!(value(&modes, (2560, 1440), None), "2560x1440");
        assert_eq!(hz_label(59940), "59.94 Hz");
        assert_eq!(hz_label(165000), "165 Hz");
    }

    #[test]
    fn reads_mode_values() {
        assert_eq!(parse_setting("preferred"), Setting::Keyword("preferred".into()));
        assert_eq!(
            parse_setting("2560x1440@165"),
            Setting::Exact {
                res: (2560, 1440),
                hz: Some(165.0)
            }
        );
        assert_eq!(
            parse_setting("1920x1080"),
            Setting::Exact {
                res: (1920, 1080),
                hz: None
            }
        );
        assert_eq!(parse_setting("fast"), Setting::Other("fast".into()));
        assert_eq!(closest_rate(&[165000, 143981, 60000], 144.0), Some(143981));
        assert_eq!(closest_rate(&[60000], 75.0), None);
    }

    #[test]
    fn resolves_keywords() {
        let mut pref = m(1920, 1080, 60000);
        pref.preferred = true;
        let modes = [pref, m(2560, 1440, 60000), m(1920, 1080, 240000)];
        assert_eq!(resolve_keyword(&modes, "preferred"), Some(pref));
        assert_eq!(
            resolve_keyword(&modes, "highest_refresh").unwrap().refresh_mhz,
            240000
        );
        assert_eq!(resolve_keyword(&modes, "highest_resolution").unwrap().width, 2560);
    }
}
