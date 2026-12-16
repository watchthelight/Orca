// <wtl> project: orca | file: crates/interface/tests/sun.rs | author: watchthelight </wtl>
//! The sun's place against moments whose answer is known, as
//! `apps/desktop/src/lib/sun.test.ts` holds it, and against what the TypeScript gives for a
//! spread of moments and places.

use orca_interface::sun::sun_position;

/// Milliseconds since 1970 for a UTC date and time of 2026.
fn in_2026(month: i64, day: i64, hour: i64) -> i64 {
    let before = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][(month - 1) as usize];
    // 2026-01-01T00:00:00Z.
    1_767_225_600_000 + ((before + day - 1) * 24 + hour) * 3_600_000
}

#[test]
fn is_high_over_greenwich_at_noon_on_the_june_solstice() {
    let elevation = sun_position(in_2026(6, 21, 12), 51.48, 0.0).elevation;
    assert!(elevation > 59.0 && elevation < 65.0, "{elevation}");
}

#[test]
fn is_nearly_overhead_at_the_equator_at_noon_on_an_equinox() {
    assert!(sun_position(in_2026(3, 20, 12), 0.0, 0.0).elevation > 85.0);
}

#[test]
fn is_below_the_horizon_at_the_equator_at_midnight() {
    assert!(sun_position(in_2026(3, 20, 0), 0.0, 0.0).elevation < -80.0);
}

#[test]
fn reads_the_instant_off_utc_so_the_longitude_moves_noon() {
    // 90 degrees west, the sun is near its highest six hours after Greenwich noon.
    assert!(sun_position(in_2026(3, 20, 18), 0.0, -90.0).elevation > 85.0);
}

#[test]
fn gives_what_the_typescript_gives() {
    // The lines are what `node crates/interface/tests/sun-points.mjs` prints.
    let mut seen = 0;
    for line in include_str!("sun-points.txt").lines().filter(|line| !line.starts_with('#')) {
        let mut parts = line.split(' ');
        let unix_ms: i64 = parts.next().unwrap().parse().unwrap();
        let numbers: Vec<f64> = parts.map(|part| part.parse().unwrap()).collect();
        let ours = sun_position(unix_ms, numbers[0], numbers[1]);
        assert!(
            (ours.elevation - numbers[2]).abs() < 1e-7,
            "elevation at {line}: {}",
            ours.elevation
        );
        assert!((ours.azimuth - numbers[3]).abs() < 1e-7, "azimuth at {line}: {}", ours.azimuth);
        seen += 1;
    }
    assert_eq!(seen, 64);
}
