// <wtl> project: orca | file: crates/interface/src/heavens.rs | author: watchthelight </wtl>
//! Where the stars and the Milky Way stand over the listener's place at an instant
//! (docs/design/milky-way.md): `apps/desktop/src/lib/heavens.ts` in Rust, formula for formula.
//!
//! The sky is seen lying on one's back with the head to the north: the zenith in the middle of
//! the window, north at the top, east on the left and west on the right. The window shows it in
//! a stereographic projection out to [`REACH`] degrees from the zenith at the corners. The maths
//! are Meeus, "Astronomical Algorithms" (2nd ed.): the Julian day (ch. 7), the mean sidereal
//! time at Greenwich (ch. 12) and the precession from J2000 (ch. 21).

/// A 3 by 3 matrix, row by row.
pub type Matrix = [f64; 9];

/// How far from the zenith the corners of the window reach, in degrees.
pub const REACH: f64 = 70.0;

/// The Julian day of an instant given in seconds since 1970.
pub fn julian_day(unix_seconds: f64) -> f64 {
    unix_seconds / 86_400.0 + 2_440_587.5
}

/// The mean sidereal time at Greenwich, in degrees, 0 to 360.
pub fn greenwich_sidereal(unix_seconds: f64) -> f64 {
    let d = julian_day(unix_seconds) - 2_451_545.0;
    let t = d / 36_525.0;
    let theta = 280.460_618_37 + 360.985_647_366_29 * d + 0.000_387_933 * t * t
        - (t * t * t) / 38_710_000.0;
    theta.rem_euclid(360.0)
}

/// The local sidereal time, in degrees: the right ascension that stands on the meridian.
pub fn local_sidereal(unix_seconds: f64, longitude: f64) -> f64 {
    (greenwich_sidereal(unix_seconds) + longitude).rem_euclid(360.0)
}

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    out
}

/// The precession from the J2000 equator and equinox to those of an instant (Meeus 21.2 with
/// the IAU 1976 angles).
pub fn precession(unix_seconds: f64) -> Matrix {
    let t = (julian_day(unix_seconds) - 2_451_545.0) / 36_525.0;
    let arcsec = std::f64::consts::PI / 180.0 / 3600.0;
    let zeta = (2306.2181 * t + 0.30188 * t * t + 0.017998 * t * t * t) * arcsec;
    let z = (2306.2181 * t + 1.09468 * t * t + 0.018203 * t * t * t) * arcsec;
    let theta = (2004.3109 * t - 0.42665 * t * t - 0.041833 * t * t * t) * arcsec;
    let (sz, cz) = zeta.sin_cos();
    let (s_z, c_z) = z.sin_cos();
    let (st, ct) = theta.sin_cos();
    [
        cz * ct * c_z - sz * s_z,
        -sz * ct * c_z - cz * s_z,
        -st * c_z,
        cz * ct * s_z + sz * c_z,
        -sz * ct * s_z + cz * c_z,
        -st * s_z,
        cz * st,
        -sz * st,
        ct,
    ]
}

/// From J2000 to the listener's horizon at an instant: a star's J2000 unit vector goes to
/// (east, north, up).
pub fn horizon_of(unix_seconds: f64, latitude: f64, longitude: f64) -> Matrix {
    let lst = local_sidereal(unix_seconds, longitude).to_radians();
    let phi = latitude.to_radians();
    let (st, ct) = lst.sin_cos();
    let (sp, cp) = phi.sin_cos();
    let to_horizon = [-st, ct, 0.0, -sp * ct, -sp * st, cp, cp * ct, cp * st, sp];
    multiply(&to_horizon, &precession(unix_seconds))
}

/// The stereographic radius of the corners: 2 tan(REACH / 2).
pub fn reach_rho() -> f64 {
    2.0 * (REACH.to_radians() / 2.0).tan()
}

/// Device pixels for one stereographic unit, for a canvas of this size in device pixels.
pub fn scale_of(width: f64, height: f64) -> f64 {
    width.hypot(height) / 2.0 / reach_rho()
}

/// The Milky Way comes out once the sun is past astronomical twilight and is all there at the
/// second elevation.
pub const GLOW_FROM: f64 = -18.0;
pub const GLOW_FULL: f64 = -21.0;

/// How far the Milky Way is out, 0 to 1, for a sun elevation in degrees.
pub fn glow_of(elevation: f64) -> f64 {
    let out = ((GLOW_FROM - elevation) / (GLOW_FROM - GLOW_FULL)).clamp(0.0, 1.0);
    out * out * (3.0 - 2.0 * out)
}

/// The place the sky is seen from when none is set: the latitude of the dial's even day and the
/// longitude of the middle of the computer's time zone (minutes east of Greenwich given).
pub fn default_place(offset_minutes_east: f64) -> (f64, f64) {
    (40.0, (offset_minutes_east / 4.0).clamp(-180.0, 180.0))
}

/// Which tiled level of the Milky Way a canvas needs: the coarsest whose pixels per degree are
/// at least the canvas's at the corners. Levels are given by width in pixels, coarsest first.
pub fn level_for(width: f64, height: f64, levels: &[u32]) -> u32 {
    let widening = 1.0 / (REACH.to_radians() / 2.0).cos().powi(2);
    let per_degree = scale_of(width, height) * 1f64.to_radians() * widening;
    for level in levels {
        if f64::from(*level) / 360.0 >= per_degree {
            return *level;
        }
    }
    *levels.last().unwrap_or(&4096)
}

/// The longest the drawn sky may wait before it is drawn again, in milliseconds, so nothing in
/// it lags the real sky by more than `lag` device pixels: never under a second, never over a
/// minute (`redrawMs`).
pub fn redraw_ms(width: f64, height: f64, lag: f64) -> u64 {
    let turn = (360.985_647_366_29_f64 / 86_400.0).to_radians();
    let widening = 1.0 / (REACH.to_radians() / 2.0).cos().powi(2);
    let drift = turn * scale_of(width, height) * widening;
    ((lag / drift) * 1000.0).round().clamp(1000.0, 60_000.0) as u64
}

/// The colour of a star from its B-V index, its brightest channel 1. The temperature is
/// Ballesteros' formula (2012); the colour of a black body at that temperature is Tanner
/// Helland's fit to Mitchell Charity's table. Half of it is given, because the eye sees little
/// colour in a point of light at night.
pub fn star_colour(bv: f64) -> [f32; 3] {
    let b = bv.clamp(-0.4, 2.0);
    let kelvin = 4600.0 * (1.0 / (0.92 * b + 1.7) + 1.0 / (0.92 * b + 0.62));
    let t = kelvin / 100.0;
    let red = if t <= 66.0 { 255.0 } else { 329.698_727_446 * (t - 60.0).powf(-0.133_204_759_2) };
    let green = if t <= 66.0 {
        99.470_802_586_1 * t.ln() - 161.119_568_166_1
    } else {
        288.122_169_528_3 * (t - 60.0).powf(-0.075_514_849_2)
    };
    let blue = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.517_731_223_1 * (t - 10.0).ln() - 305.044_792_730_7
    };
    let half = [red, green, blue].map(|c: f64| 0.5 + 0.5 * (c.clamp(0.0, 255.0) / 255.0));
    let top = half.iter().fold(f64::MIN, |a, b| a.max(*b));
    half.map(|c| (c / top) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn j2000_is_the_julian_day_2451545() {
        // 2000-01-01 12:00 UT.
        assert!((julian_day(946_728_000.0) - 2_451_545.0).abs() < 1e-9);
    }

    #[test]
    fn sidereal_time_of_meeus_example_12a() {
        // 1987 April 10, 0h UT: 13h 10m 46.3668s.
        let expected = (13.0 + 10.0 / 60.0 + 46.3668 / 3600.0) * 15.0;
        assert!((greenwich_sidereal(545_011_200.0) - expected).abs() < 1e-4);
    }

    #[test]
    fn the_sky_turns_about_fifteen_degrees_an_hour() {
        let start = 1_797_303_600.0;
        let turned =
            (local_sidereal(start + 3600.0, -75.0) - local_sidereal(start, -75.0) + 360.0) % 360.0;
        assert!((turned - 15.041).abs() < 1e-3);
    }

    #[test]
    fn the_horizon_matrix_is_a_rotation() {
        let m = horizon_of(1_797_303_600.0, 40.0, 10.0);
        for r in 0..3 {
            for c in 0..3 {
                let dot: f64 = (0..3).map(|k| m[r * 3 + k] * m[c * 3 + k]).sum();
                assert!((dot - if r == c { 1.0 } else { 0.0 }).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn the_glow_comes_out_between_18_and_21_degrees_under() {
        assert_eq!(glow_of(-17.0), 0.0);
        assert_eq!(glow_of(-18.0), 0.0);
        assert!((glow_of(-19.5) - 0.5).abs() < 1e-12);
        assert_eq!(glow_of(-21.0), 1.0);
    }

    #[test]
    fn a_window_of_1100_by_740_wants_the_8192_map_and_one_of_800_the_shipped_one() {
        assert_eq!(level_for(1100.0, 740.0, &[4096, 8192, 16384]), 8192);
        assert_eq!(level_for(800.0, 500.0, &[4096, 8192, 16384]), 4096);
        assert_eq!(level_for(2560.0, 1440.0, &[4096, 8192, 16384]), 16384);
    }

    #[test]
    fn star_colours_are_what_the_typescript_gives() {
        // From `starColour` of lib/heavens.ts, run with node.
        let cases: [(f64, [f32; 3]); 3] = [
            (0.3, [0.952_247_3, 0.961_358_7, 1.0]),
            (1.8, [1.0, 0.871_390_7, 0.764_110_1]),
            (-0.3, [0.847_338_9, 0.897_244_8, 1.0]),
        ];
        for (bv, want) in cases {
            let got = star_colour(bv);
            for i in 0..3 {
                assert!((got[i] - want[i]).abs() < 1e-5, "{bv}: {got:?} against {want:?}");
            }
        }
    }

    #[test]
    fn the_horizon_matrix_is_what_the_typescript_gives() {
        // `horizonOf(new Date(Date.UTC(2026, 11, 16)), 40, 0)` of lib/heavens.ts.
        let want = [
            -0.995_063_244_304_383_8,
            0.099_208_585_069_237_73,
            0.002_607_006_519_786_046_5,
            -0.061_763_462_665_993_314,
            -0.639_622_566_636_99,
            0.766_203_789_424_338_2,
            0.077_681_494_024_901_68,
            0.762_260_210_753_040_1,
            0.642_592_372_028_17,
        ];
        let got = horizon_of(1_797_379_200.0, 40.0, 0.0);
        for i in 0..9 {
            assert!((got[i] - want[i]).abs() < 1e-9, "{i}: {} against {}", got[i], want[i]);
        }
    }

    #[test]
    fn a_redraw_waits_as_long_as_the_typescript_says() {
        assert_eq!(redraw_ms(1100.0, 740.0, 0.35), 6804);
    }
}
