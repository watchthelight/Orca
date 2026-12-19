// <wtl> project: orca | file: apps/native/src/discord_call/tone.rs | author: watchthelight </wtl>
//! Optional local cue. Synthesized in memory, never used as a timing sample.
use std::f32::consts::TAU;
use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_NOSTOP, SND_SYNC};
use windows::core::PCWSTR;

const RATE: u32 = 24000;
const NOTES: [(u32, f32, f32); 5] = [
    (85, 697.0, 1209.0),
    (85, 770.0, 1336.0),
    (110, 1200.0, 1800.0),
    (75, 1800.0, 2100.0),
    (145, 880.0, 1320.0),
];

fn wave() -> Vec<u8> {
    let bytes = NOTES.iter().map(|n| n.0).sum::<u32>() * RATE / 1000 * 2;
    let mut data = Vec::with_capacity(44 + bytes as usize);
    data.extend(b"RIFF");
    data.extend((36 + bytes).to_le_bytes());
    data.extend(b"WAVEfmt ");
    data.extend(16u32.to_le_bytes());
    data.extend([1, 0, 1, 0]);
    data.extend(RATE.to_le_bytes());
    data.extend((RATE * 2).to_le_bytes());
    data.extend([2, 0, 16, 0]);
    data.extend(b"data");
    data.extend(bytes.to_le_bytes());
    for (ms, low, high) in NOTES {
        let count = ms * RATE / 1000;
        for i in 0..count {
            let phase = TAU * i as f32 / RATE as f32;
            let ramp = (i.min(count - 1 - i) as f32 / 240.0).min(1.0);
            let sample = ((phase * low).sin() + (phase * high).sin()) * ramp * 850.0;
            data.extend((sample as i16).to_le_bytes());
        }
    }
    data
}

#[allow(unsafe_code)]
pub(super) fn play() -> bool {
    let data = wave();
    // SAFETY: SND_MEMORY reads this complete PCM file. The synchronous
    // worker keeps it alive for the entire call. Never stop another cue.
    unsafe {
        PlaySoundW(
            PCWSTR(data.as_ptr().cast()),
            None,
            SND_MEMORY | SND_SYNC | SND_NODEFAULT | SND_NOSTOP,
        )
        .as_bool()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn cue_is_half_a_second_bounded_and_faded() {
        let data = super::wave();
        assert_eq!(&data[..4], b"RIFF");
        assert_eq!(data.len(), 44 + 24000);
        assert_eq!(&data[40..44], &24000u32.to_le_bytes());
        let samples: Vec<_> =
            data[44..].as_chunks::<2>().0.iter().copied().map(i16::from_le_bytes).collect();
        assert_eq!(samples.first(), Some(&0));
        assert_eq!(samples.last(), Some(&0));
        assert!(samples.iter().any(|s| *s > 500));
        assert!(samples.iter().all(|s| s.unsigned_abs() <= 1700));
    }
}
