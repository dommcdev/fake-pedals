use std::time::{Duration, Instant};

const PEDAL_C: u8 = 36;
const MIDDLE_C: u8 = 60;
const UPPER_F: u8 = 65;

fn nearest_pedal(pitch: u8, lowest: u8) -> u8 {
    (PEDAL_C + pitch..=UPPER_F)
        .step_by(12)
        .min_by_key(|note| note.abs_diff(lowest))
        .unwrap()
}

#[derive(Default)]
pub struct Pedals {
    keys: u128,
    pub playing: Option<u8>,
    target: Option<u8>,
    deadline: Option<Instant>,
}

// Intervals above each possible root, independent of octave and inversion.
fn root(pitches: u16) -> Option<u8> {
    const CHORDS: &[&[u8]] = &[
        &[0, 4, 7],
        &[0, 3, 7],
        &[0, 3, 6],
        &[0, 4, 7, 10],
        &[0, 4, 7, 11],
        &[0, 3, 7, 10],
        &[0, 3, 6, 10],
        &[0, 3, 7, 11],
    ];
    let count = pitches.count_ones() as usize;
    if !(3..=4).contains(&count) {
        return None;
    }
    (0..12).find(|&base| {
        CHORDS.iter().any(|shape| {
            shape.len() == count
                && shape
                    .iter()
                    .all(|step| pitches & (1 << ((base + step) % 12)) != 0)
        })
    })
}

impl Pedals {
    pub fn key(&mut self, note: u8, down: bool, now: Instant) {
        if note >= MIDDLE_C {
            return;
        }
        if down {
            self.keys |= 1 << note;
        } else {
            self.keys &= !(1 << note);
        }

        let mut keys = self.keys;
        let mut pitches = 0u16;
        while keys != 0 {
            pitches |= 1 << (keys.trailing_zeros() % 12);
            keys &= keys - 1;
        }
        let lowest = self.keys.trailing_zeros() as u8;
        let (target, delay) = if pitches == 0 {
            (None, 45)
        } else if let Some(base) = root(pitches) {
            (Some(nearest_pedal(base, lowest)), 40)
        } else {
            // Allow extra time for rolled chords, passing notes and staggered releases.
            (
                Some(nearest_pedal(lowest % 12, lowest)),
                if self.playing.is_some() { 125 } else { 75 },
            )
        };
        if target != self.target {
            self.target = target;
            self.deadline = None;
        }
        if target != self.playing {
            // A recognized chord can confirm a pending bass sooner.
            let due = now + Duration::from_millis(delay);
            self.deadline = Some(self.deadline.map_or(due, |old| old.min(due)));
        }
    }

    pub fn clear(&mut self) {
        self.keys = 0;
        self.target = None;
        self.deadline = Some(Instant::now());
    }

    pub fn timeout(&self, now: Instant) -> i32 {
        self.deadline.map_or(-1, |due| {
            due.saturating_duration_since(now)
                .as_micros()
                .div_ceil(1000) as i32
        })
    }

    pub fn settle(&mut self, now: Instant) {
        if self.deadline.is_some_and(|due| now >= due) {
            self.playing = self.target;
            self.deadline = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inversions_and_octave_doublings() {
        for base in 0..12 {
            for third in [3, 4] {
                for inversion in 0..3 {
                    if inversion == 2 && 48 + base + third >= MIDDLE_C {
                        continue; // This voicing crosses the melody split.
                    }
                    let mut p = Pedals::default();
                    let now = Instant::now();
                    for (i, step) in [0, third, 7, 12].into_iter().enumerate() {
                        p.key(
                            36 + base + step + if i < inversion { 12 } else { 0 },
                            true,
                            now,
                        );
                    }
                    p.settle(now + Duration::from_millis(40));
                    let octave = if inversion == 2 { 12 } else { 0 };
                    assert_eq!(p.playing, Some(36 + base + octave));
                    assert_eq!(p.timeout(now), -1);
                }
            }
        }
    }

    #[test]
    fn closest_octave_within_pedal_range() {
        for lowest in 0..=127 {
            for pitch in 0..12 {
                let note = nearest_pedal(pitch, lowest);
                assert!((36..=65).contains(&note));
                assert_eq!(note % 12, pitch);
                assert!(note < 48 || lowest > note - 6);
                assert!(note > 53 || lowest <= note + 6);
            }
        }
    }

    #[test]
    fn rolled_inversion_passing_note_and_release() {
        let mut p = Pedals::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        p.key(47, true, at(0));
        p.key(52, true, at(20));
        p.key(55, true, at(45));
        p.settle(at(75));
        assert_eq!(p.playing, None);
        p.settle(at(85));
        assert_eq!(p.playing, Some(52));
        p.key(57, true, at(90));
        p.settle(at(190));
        assert_eq!(p.playing, Some(52));
        p.key(57, false, at(195));
        for note in [52, 55, 47] {
            p.key(note, false, at(210));
        }
        p.settle(at(250));
        assert_eq!(p.playing, Some(52));
        p.settle(at(255));
        assert_eq!(p.playing, None);
    }

    #[test]
    fn brief_gap_then_inverted_seventh() {
        let mut p = Pedals::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for n in [47, 52, 55] {
            p.key(n, true, start);
        }
        p.settle(at(50));
        for n in [47, 52, 55] {
            p.key(n, false, at(100));
        }
        for n in [47, 50, 53, 55] {
            p.key(n, true, at(130));
        }
        p.settle(at(160));
        assert_eq!(p.playing, Some(52));
        p.settle(at(170));
        assert_eq!(p.playing, Some(43));
    }

    #[test]
    fn ambiguous_cluster_falls_back_to_lowest() {
        let mut p = Pedals::default();
        let now = Instant::now();
        for n in [51, 49, 50] {
            p.key(n, true, now);
        }
        p.settle(now + Duration::from_millis(75));
        assert_eq!(p.playing, Some(49));
    }

    #[test]
    fn melody_cannot_start_change_or_sustain_a_pedal() {
        let mut p = Pedals::default();
        let now = Instant::now();
        p.key(64, true, now);
        assert_eq!(p.timeout(now), -1);
        p.key(64, false, now);
        for n in [52, 55, 59] {
            p.key(n, true, now);
        }
        p.settle(now + Duration::from_millis(40));
        assert_eq!(p.playing, Some(52));
        // Middle C would turn Em into Cmaj7 if included.
        p.key(60, true, now + Duration::from_millis(50));
        assert_eq!(p.timeout(now), -1);
        for n in [52, 55, 59] {
            p.key(n, false, now + Duration::from_millis(100));
        }
        p.settle(now + Duration::from_millis(145));
        assert_eq!(p.playing, None);
    }
}
