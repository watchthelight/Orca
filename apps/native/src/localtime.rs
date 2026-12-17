// <wtl> project: orca | file: apps/native/src/localtime.rs | author: watchthelight </wtl>
//! This computer's clock for the sun dial (lib/dial.ts, `minutesNow` and `dayOf`): the time of
//! day now, and the instant at which the clock shows each minute of today. The time zone and
//! its skipped and repeated hours are Windows' own, as the page's `Date` has them.
#![allow(unsafe_code)]

use orca_interface::dial::{Day, day_of, even_day};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{
    FileTimeToSystemTime, SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime,
};

/// Ticks of 100 nanoseconds in a minute, and in a millisecond.
const TICKS_MINUTE: u64 = 600_000_000;
const TICKS_MS: u64 = 10_000;
/// Milliseconds from 1601, where file times begin, to 1970.
const EPOCH_MS: i64 = 11_644_473_600_000;

fn local() -> SYSTEMTIME {
    // SAFETY: a call with no arguments that returns the time by value.
    unsafe { GetLocalTime() }
}

fn ticks_of(time: &SYSTEMTIME) -> Option<u64> {
    let mut file = FILETIME::default();
    // SAFETY: both pointers are to values that live through the call.
    unsafe { SystemTimeToFileTime(time, &mut file) }.ok()?;
    Some((u64::from(file.dwHighDateTime) << 32) | u64::from(file.dwLowDateTime))
}

fn time_of(ticks: u64) -> Option<SYSTEMTIME> {
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut time = SYSTEMTIME::default();
    // SAFETY: as above.
    unsafe { FileTimeToSystemTime(&file, &mut time) }.ok()?;
    Some(time)
}

/// The time of day on this computer's clock, in minutes after midnight, with its seconds.
pub fn minutes_now() -> f64 {
    let now = local();
    f64::from(now.wHour) * 60.0 + f64::from(now.wMinute) + f64::from(now.wSecond) / 60.0
}

/// Today on this computer's clock: year, month and day.
pub fn today() -> (u16, u16, u16) {
    let now = local();
    (now.wYear, now.wMonth, now.wDay)
}

/// Midnight of today as a count of file-time ticks of the clock's own reading, laid on the
/// same line as any other minute of the day so that minutes can be added to it.
fn midnight() -> Option<u64> {
    let now = local();
    ticks_of(&SYSTEMTIME {
        wYear: now.wYear,
        wMonth: now.wMonth,
        wDay: now.wDay,
        ..SYSTEMTIME::default()
    })
}

/// The instant, in milliseconds since 1970, at which this computer's clock shows `minute` of
/// today, 0 to 1440.
fn clock_at(midnight: u64, minute: u32) -> i64 {
    let ticks = midnight + u64::from(minute) * TICKS_MINUTE;
    let as_ms = |ticks: u64| (ticks / TICKS_MS) as i64 - EPOCH_MS;
    let Some(shown) = time_of(ticks) else { return as_ms(ticks) };
    let mut universal = SYSTEMTIME::default();
    // SAFETY: both pointers are to values that live through the call; no zone given is the
    // computer's own.
    let ok = unsafe { TzSpecificLocalTimeToSystemTime(None, &shown, &mut universal) }.is_ok();
    match ok.then(|| ticks_of(&universal)).flatten() {
        Some(utc) => as_ms(utc),
        None => as_ms(ticks),
    }
}

/// The day the dial shows for a place (degrees north, degrees east): today there by this
/// computer's clock. The even day when no place is set.
pub fn day_for(place: Option<(f64, f64)>) -> Day {
    match (place, midnight()) {
        (Some(place), Some(midnight)) => day_of(place, |minute| clock_at(midnight, minute)),
        _ => even_day(),
    }
}

#[cfg(test)]
mod tests {
    use super::{day_for, minutes_now, today};

    #[test]
    fn the_clock_reads_a_time_of_day_and_a_date() {
        let now = minutes_now();
        assert!((0.0..1440.0).contains(&now), "{now}");
        let (year, month, day) = today();
        assert!(year >= 2026 && (1..=12).contains(&month) && (1..=31).contains(&day));
    }

    #[test]
    fn a_place_has_a_real_day_with_a_sunrise_and_a_sunset_and_none_has_the_even_one() {
        // 52.5 N, 13.4 E: the sun rises and sets on every day of the year there.
        let day = day_for(Some((52.5, 13.4)));
        assert!(day.real());
        let (rise, set) = (day.rise.unwrap_or(-1.0), day.set.unwrap_or(-1.0));
        assert!((0.0..1440.0).contains(&rise) && (0.0..1440.0).contains(&set), "{rise} {set}");
        assert!(!day_for(None).real());
    }
}
