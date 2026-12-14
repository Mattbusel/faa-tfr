//! Is this point inside an FAA Temporary Flight Restriction (TFR) at this time and altitude?
//!
//! Reads the GeoJSON of [faa-tfr-geojson](https://github.com/Mattbusel/faa-tfr-geojson), which
//! rebuilds every current TFR from tfr.faa.gov each hour with each area's outline, floor,
//! ceiling and UTC times, at one stable URL:
//!
//! `https://github.com/Mattbusel/faa-tfr-geojson/releases/latest/download/tfr.geojson`
//!
//! This crate has no HTTP client; fetch the file with whatever you already use.
//!
//! ```
//! # let geojson = include_str!("../tests/sample.geojson");
//! use faa_tfr::{Tfrs, Query};
//!
//! let tfrs = Tfrs::from_geojson(geojson)?;
//! let hits = tfrs.query(&Query::at(26.70, -80.04).unix_time(1_797_300_000));
//! for area in hits {
//!     println!("{} {} {:?}-{:?} ft", area.notam_id, area.kind, area.floor_ft, area.ceiling_ft);
//! }
//! # Ok::<(), serde_json::Error>(())
//! ```
//!
//! Not for navigation: get an official briefing before flight. For live checks of whole drone
//! tracks against TFRs and the rest of FAA airspace, with alerts when a TFR is issued over your
//! sites: [UAS Pro](https://uas.tensorust.com/?channel=faa-tfr-crate&utm_source=faa-tfr-crate).
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use serde::Deserialize;

/// One TFR area with its outline.
#[derive(Debug, Clone)]
pub struct Area {
    /// FAA NOTAM id, for example `6/2991`.
    pub notam_id: String,
    /// TFR type as the FAA lists it: `SECURITY`, `VIP`, `HAZARDS`, `SPACE OPERATIONS`, `SPECIAL`...
    pub kind: String,
    /// Area name, for example `Area A`.
    pub area: String,
    /// FAA description (place and dates).
    pub description: Option<String>,
    /// Floor in feet, with [`Area::floor_ref`].
    pub floor_ft: Option<f64>,
    /// `AGL`, `MSL` or `FL`.
    pub floor_ref: Option<String>,
    /// Ceiling in feet, with [`Area::ceiling_ref`].
    pub ceiling_ft: Option<f64>,
    /// `AGL`, `MSL` or `FL`.
    pub ceiling_ref: Option<String>,
    /// Start, Unix seconds UTC; `None` = already in effect.
    pub effective: Option<i64>,
    /// End, Unix seconds UTC; `None` = until further notice.
    pub expires: Option<i64>,
    /// The FAA detail page.
    pub faa_url: Option<String>,
    /// Polygons, each a list of rings (outer first), each ring of `[lon, lat]`.
    pub polygons: Vec<Vec<Vec<[f64; 2]>>>,
}

impl Area {
    /// Whether the area is in effect at `t` (Unix seconds UTC).
    pub fn active_at(&self, t: i64) -> bool {
        self.effective.map_or(true, |e| e <= t) && self.expires.map_or(true, |x| t < x)
    }

    /// Whether `(lat, lon)` is inside the outline (holes excluded).
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        self.polygons.iter().any(|rings| {
            rings.first().is_some_and(|outer| in_ring(outer, lon, lat))
                && !rings[1..].iter().any(|hole| in_ring(hole, lon, lat))
        })
    }
}

fn in_ring(ring: &[[f64; 2]], x: f64, y: f64) -> bool {
    let mut inside = false;
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let [xi, yi] = ring[i];
        let [xj, yj] = ring[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A point query. Altitudes are only compared when both the query and the area give one in
/// the same reference; anything not comparable counts as inside (the cautious answer).
#[derive(Debug, Clone, Copy)]
pub struct Query {
    lat: f64,
    lon: f64,
    agl_ft: Option<f64>,
    msl_ft: Option<f64>,
    t: Option<i64>,
}

impl Query {
    /// A query at a latitude and longitude (degrees, WGS-84), any altitude, any time.
    pub fn at(lat: f64, lon: f64) -> Self {
        Query {
            lat,
            lon,
            agl_ft: None,
            msl_ft: None,
            t: None,
        }
    }
    /// Height above ground, feet.
    pub fn agl_ft(mut self, ft: f64) -> Self {
        self.agl_ft = Some(ft);
        self
    }
    /// Altitude above mean sea level, feet.
    pub fn msl_ft(mut self, ft: f64) -> Self {
        self.msl_ft = Some(ft);
        self
    }
    /// Only areas in effect at this time (Unix seconds UTC).
    pub fn unix_time(mut self, t: i64) -> Self {
        self.t = Some(t);
        self
    }
}

fn alt_for(q: &Query, r: Option<&str>) -> Option<f64> {
    match r {
        Some("AGL") => q.agl_ft,
        Some("MSL") => q.msl_ft,
        Some("FL") => q.msl_ft, // pressure altitude approximated by MSL
        _ => None,
    }
}

/// Every TFR area in one feed build.
#[derive(Debug, Clone)]
pub struct Tfrs {
    /// When the feed was built (UTC ISO 8601), if given.
    pub generated_utc: Option<String>,
    /// All areas with an outline.
    pub areas: Vec<Area>,
}

#[derive(Deserialize)]
struct Fc {
    generated_utc: Option<String>,
    features: Vec<Feature>,
}
#[derive(Deserialize)]
struct Feature {
    properties: Props,
    geometry: Option<Geometry>,
}
#[derive(Deserialize)]
struct Props {
    notam_id: String,
    #[serde(rename = "type")]
    kind: Option<String>,
    area: Option<String>,
    description: Option<String>,
    floor_ft: Option<f64>,
    floor_ref: Option<String>,
    ceiling_ft: Option<f64>,
    ceiling_ref: Option<String>,
    effective_utc: Option<String>,
    expires_utc: Option<String>,
    faa_url: Option<String>,
}
#[derive(Deserialize)]
#[serde(tag = "type", content = "coordinates")]
enum Geometry {
    Polygon(Vec<Vec<[f64; 2]>>),
    MultiPolygon(Vec<Vec<Vec<[f64; 2]>>>),
}

/// `YYYY-MM-DDTHH:MM:SSZ` to Unix seconds (no leap seconds), without a date library.
fn unix(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (n(11..13)?, n(14..16)?, n(17..19)?);
    // Days from civil (Howard Hinnant).
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

impl Tfrs {
    /// Parses `tfr.geojson` from faa-tfr-geojson.
    pub fn from_geojson(s: &str) -> Result<Self, serde_json::Error> {
        let fc: Fc = serde_json::from_str(s)?;
        let areas = fc
            .features
            .into_iter()
            .filter_map(|f| {
                let polygons = match f.geometry? {
                    Geometry::Polygon(p) => vec![p],
                    Geometry::MultiPolygon(p) => p,
                };
                let p = f.properties;
                Some(Area {
                    notam_id: p.notam_id,
                    kind: p.kind.unwrap_or_default(),
                    area: p.area.unwrap_or_default(),
                    description: p.description,
                    floor_ft: p.floor_ft,
                    floor_ref: p.floor_ref,
                    ceiling_ft: p.ceiling_ft,
                    ceiling_ref: p.ceiling_ref,
                    effective: p.effective_utc.as_deref().and_then(unix),
                    expires: p.expires_utc.as_deref().and_then(unix),
                    faa_url: p.faa_url,
                    polygons,
                })
            })
            .collect();
        Ok(Tfrs {
            generated_utc: fc.generated_utc,
            areas,
        })
    }

    /// Areas that contain the query point and, where comparable, its altitude and time.
    pub fn query(&self, q: &Query) -> Vec<&Area> {
        self.areas
            .iter()
            .filter(|a| q.t.map_or(true, |t| a.active_at(t)))
            .filter(|a| {
                let below_ceiling = match (a.ceiling_ft, alt_for(q, a.ceiling_ref.as_deref())) {
                    (Some(c), Some(h)) => h <= c,
                    _ => true,
                };
                let above_floor = match (a.floor_ft, alt_for(q, a.floor_ref.as_deref())) {
                    (Some(f), Some(h)) => h >= f,
                    _ => true,
                };
                below_ceiling && above_floor
            })
            .filter(|a| a.contains(q.lat, q.lon))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_time() {
        assert_eq!(unix("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix("2026-12-14T00:00:00Z"), Some(1_797_206_400));
    }

    #[test]
    fn ring() {
        let sq = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]];
        assert!(in_ring(&sq, 0.5, 0.5));
        assert!(!in_ring(&sq, 1.5, 0.5));
    }
}
