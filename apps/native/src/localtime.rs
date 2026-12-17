// <wtl> project: orca | file: apps/native/src/localtime.rs | author: watchthelight </wtl>
//! This computer's clock for the sun dial (lib/dial.ts, `minutesNow` and `dayOf`): the time of
//! day now, and the instant at which the clock shows each minute of today. The time zone and
//! its skipped and repeated hours are Windows' own, as the page's `Date` has them.
#![allow(unsafe_code)]

use orca_interface::dial::{Day, day_of, even_day};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::{
    DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, GetUserDefaultLocaleName, TIME_NOSECONDS,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{
    FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime,
    TzSpecificLocalTimeToSystemTime,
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

/// An instant on this computer's clock: year, month, day, hour and minute.
fn local_parts(unix_ms: u64) -> Option<SYSTEMTIME> {
    let ticks = (unix_ms as i64 + EPOCH_MS) as u64 * TICKS_MS;
    let universal = time_of(ticks)?;
    let mut shown = SYSTEMTIME::default();
    // SAFETY: both pointers are to values that live through the call; no zone given is the
    // computer's own.
    unsafe { SystemTimeToTzSpecificLocalTime(None, &universal, &mut shown) }.ok()?;
    Some(shown)
}

/// The language and region the listener's Windows is set to (`en-US`), as `Intl` reads them.
fn locale_name() -> String {
    let mut name = [0u16; 85];
    // SAFETY: the buffer is the length Windows asks for locale names to have.
    let length = unsafe { GetUserDefaultLocaleName(&mut name) };
    String::from_utf16_lossy(&name[..(length.max(1) as usize - 1)])
}

/// `Dec 13, 2026` or with the time `Dec 13, 2026, 6:02 PM`, as an English (United States)
/// page writes a medium date and a short time.
pub fn en_us(year: u16, month: u16, day: u16, hour: u16, minute: u16, time: bool) -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let date = format!("{} {day}, {year}", MONTHS[usize::from(month.clamp(1, 12)) - 1]);
    if !time {
        return date;
    }
    let (twelve, half) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!("{date}, {twelve}:{minute:02} {half}")
}

/// An instant written in this computer's time zone and the listener's language
/// (`toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })`, and with no time
/// `toLocaleDateString`). English (United States) is written the way a page writes it; any other
/// language by Windows' own short date and time, which stand for the page's medium date.
/// `None` when Windows gives no answer.
pub fn text(unix_ms: u64, time: bool) -> Option<String> {
    let at = local_parts(unix_ms)?;
    let name = locale_name();
    if name.is_empty() || name == "en-US" {
        return Some(en_us(at.wYear, at.wMonth, at.wDay, at.wHour, at.wMinute, time));
    }
    let mut wide: Vec<u16> = name.encode_utf16().collect();
    wide.push(0);
    let locale = windows::core::PCWSTR(wide.as_ptr());
    let mut day = [0u16; 80];
    // SAFETY: the locale name is zero ended and lives through the call; the buffer is the
    // length given.
    let written = unsafe {
        GetDateFormatEx(
            locale,
            DATE_SHORTDATE,
            Some(&at),
            windows::core::PCWSTR::null(),
            Some(&mut day),
            windows::core::PCWSTR::null(),
        )
    };
    if written <= 1 {
        return None;
    }
    let mut out = String::from_utf16_lossy(&day[..written as usize - 1]);
    if time {
        let mut clock = [0u16; 40];
        // SAFETY: as above.
        let written = unsafe {
            GetTimeFormatEx(
                locale,
                TIME_NOSECONDS,
                Some(&at),
                windows::core::PCWSTR::null(),
                Some(&mut clock),
            )
        };
        if written > 1 {
            out.push_str(", ");
            out.push_str(&String::from_utf16_lossy(&clock[..written as usize - 1]));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{day_for, en_us, minutes_now, text, today};

    #[test]
    fn an_english_us_date_is_written_as_a_page_writes_it() {
        assert_eq!(en_us(2026, 12, 13, 18, 2, true), "Dec 13, 2026, 6:02 PM");
        assert_eq!(en_us(2026, 12, 13, 0, 5, true), "Dec 13, 2026, 12:05 AM");
        assert_eq!(en_us(2026, 12, 13, 12, 0, false), "Dec 13, 2026");
    }

    #[test]
    fn this_computers_clock_gives_a_date_and_a_time() {
        let said = text(1_797_184_937_812, true).expect("an answer");
        assert!(said.contains("2026") || said.contains("26"), "{said}");
    }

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
