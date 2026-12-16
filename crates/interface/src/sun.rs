// <wtl> project: orca | file: crates/interface/src/sun.rs | author: watchthelight </wtl>
//! Where the sun is, for the live sky (docs/design/live-sky.md). The maths are NOAA's own
//! solar equations (gml.noaa.gov/grad/solcalc/solareqns.PDF, a United States government work
//! in the public domain), written out from the formulas. Good to a hundredth of a degree,
//! which is far finer than the sky needs.
//!
//! This is `apps/desktop/src/lib/sun.ts` in Rust; `tests/sun.rs` holds it to what the
//! TypeScript gives. It works from an instant and a longitude, so the computer's time zone
//! never enters: the same instant gives the same answer wherever the clock is set.

/// The sun's place in the sky at an instant, seen from a point on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunPosition {
    /// Degrees above the horizon: positive by day, negative at night.
    pub elevation: f64,
    /// Degrees clockwise from true north: 90 is due east, 180 due south, 270 due west.
    pub azimuth: f64,
}

/// The day of the year, 1 on 1 January, and the hours since midnight, both in UTC, for an
/// instant given in milliseconds since the start of 1970. Hours count whole seconds, as the
/// TypeScript reads them off its date.
fn day_and_hours(unix_ms: i64) -> (i64, f64) {
    let seconds = unix_ms.div_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    let hours = (of_day / 3600) as f64
        + ((of_day % 3600) / 60) as f64 / 60.0
        + (of_day % 60) as f64 / 3600.0;
    // The year a day count falls in, by the civil calendar (Howard Hinnant's days-to-civil).
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let march_year = year_of_era + era * 400;
    // Days since 1 March of that year; January and February belong to the next civil year.
    let since_march = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let year = if since_march >= 306 { march_year + 1 } else { march_year };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let day_of_year =
        if since_march >= 306 { since_march - 306 + 1 } else { since_march + 59 + leap as i64 + 1 };
    (day_of_year, hours)
}

/// The sun's elevation and azimuth for a moment and a place: the instant in milliseconds
/// since the start of 1970, degrees north (-90 to 90) and degrees east (-180 to 180).
pub fn sun_position(unix_ms: i64, latitude: f64, longitude: f64) -> SunPosition {
    let (day_of_year, hours) = day_and_hours(unix_ms);
    // Fractional year, in radians.
    let g =
        ((2.0 * std::f64::consts::PI) / 365.0) * ((day_of_year - 1) as f64 + (hours - 12.0) / 24.0);
    // Minutes.
    let eq_time = 229.18
        * (0.000_075 + 0.001_868 * g.cos()
            - 0.032_077 * g.sin()
            - 0.014_615 * (2.0 * g).cos()
            - 0.040_849 * (2.0 * g).sin());
    // Radians.
    let decl = 0.006_918 - 0.399_912 * g.cos() + 0.070_257 * g.sin() - 0.006_758 * (2.0 * g).cos()
        + 0.000_907 * (2.0 * g).sin()
        - 0.002_697 * (3.0 * g).cos()
        + 0.001_48 * (3.0 * g).sin();
    // True solar time in hours, then the hour angle in degrees.
    let true_solar_hours = hours + eq_time / 60.0 + longitude / 15.0;
    let hour_angle = (true_solar_hours - 12.0) * 15.0;
    let lat = latitude.to_radians();
    let ha = hour_angle.to_radians();
    let cos_zenith = lat.sin() * decl.sin() + lat.cos() * decl.cos() * ha.cos();
    let zenith = cos_zenith.clamp(-1.0, 1.0).acos();
    let elevation = 90.0 - zenith.to_degrees();
    // Azimuth, measured clockwise from north.
    let sin_zenith = zenith.sin();
    let azimuth = if sin_zenith < 1e-6 {
        180.0
    } else {
        let cos_az = (lat.sin() * zenith.cos() - decl.sin()) / (lat.cos() * sin_zenith);
        let base = cos_az.clamp(-1.0, 1.0).acos().to_degrees();
        if hour_angle > 0.0 { 360.0 - base } else { base }
    };
    SunPosition { elevation, azimuth }
}
