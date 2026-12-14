# faa-tfr

Is this point inside an FAA Temporary Flight Restriction right now, at this altitude? `faa-tfr` reads the GeoJSON of [faa-tfr-geojson](https://github.com/Mattbusel/faa-tfr-geojson), which rebuilds every current TFR from tfr.faa.gov each hour with each area's outline, floor, ceiling and UTC times, and answers point, altitude and time queries. No HTTP client: fetch the file with what you already use.

```rust
use faa_tfr::{Query, Tfrs};

// https://github.com/Mattbusel/faa-tfr-geojson/releases/latest/download/tfr.geojson
let tfrs = Tfrs::from_geojson(&geojson)?;
let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs() as i64;
for area in tfrs.query(&Query::at(38.8977, -77.0365).agl_ft(200.0).unix_time(now)) {
    println!("inside TFR {} ({}) {:?}", area.notam_id, area.kind, area.faa_url);
}
```

Altitudes are compared only when your query and the area use the same reference (AGL or MSL); anything not comparable counts as inside, the cautious answer.

Not for navigation: get an official briefing before flight. Checking whole drone tracks against TFRs and the rest of FAA airspace live, with alerts when a TFR is issued over your sites: [UAS Pro](https://uas.tensorust.com/?channel=faa-tfr-crate&utm_source=faa-tfr-crate).

Licence: MIT OR Apache-2.0.
