use faa_tfr::{Query, Tfrs};

fn centroid(a: &faa_tfr::Area) -> (f64, f64) {
    let r = &a.polygons[0][0];
    let n = r.len() as f64;
    (
        r.iter().map(|p| p[1]).sum::<f64>() / n,
        r.iter().map(|p| p[0]).sum::<f64>() / n,
    )
}

#[test]
fn real_feed_point_time_and_altitude() {
    let tfrs = Tfrs::from_geojson(include_str!("tfr.geojson")).unwrap();
    assert!(tfrs.areas.len() > 20);
    let vip = tfrs.areas.iter().find(|a| a.notam_id == "6/2862").unwrap();
    let (lat, lon) = centroid(vip);
    let start = vip.effective.unwrap();
    let inside_window = Query::at(lat, lon).unix_time(start + 60);
    assert!(tfrs
        .query(&inside_window)
        .iter()
        .any(|a| a.notam_id == "6/2862"));
    let before = Query::at(lat, lon).unix_time(start - 60);
    assert!(!tfrs.query(&before).iter().any(|a| a.notam_id == "6/2862"));
    if vip.ceiling_ref.as_deref() == Some("AGL") {
        let above = Query::at(lat, lon)
            .unix_time(start + 60)
            .agl_ft(vip.ceiling_ft.unwrap() + 100.0);
        assert!(!tfrs.query(&above).iter().any(|a| a.notam_id == "6/2862"));
    }
    // Middle of the Atlantic: nothing.
    assert!(tfrs.query(&Query::at(30.0, -50.0)).is_empty());
}
