//! Small sounds made from scratch, so there are no recordings to ship. They
//! are off until someone switches them on.
use std::f32::consts::TAU;

const RATE: f32 = 22050.;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Sound {
    Meow,
    Chirp,
    Mew,
    Squeak,
    Purr,
    Bell,
}
pub const ALL: [Sound; 6] = [
    Sound::Meow,
    Sound::Chirp,
    Sound::Mew,
    Sound::Squeak,
    Sound::Purr,
    Sound::Bell,
];

/// Straight lines between `(time, value)` stops.
fn line(t: f32, stops: &[(f32, f32)]) -> f32 {
    for w in stops.windows(2) {
        if t < w[1].0 {
            let u = ((t - w[0].0) / (w[1].0 - w[0].0)).max(0.);
            return w[0].1 + (w[1].1 - w[0].1) * u;
        }
    }
    stops.last().unwrap().1
}
type Stops<'a> = &'a [(f32, f32)];

/// A voice is a stack of overtones, shaped by two moving resonances. All
/// times run from 0 to 1.
fn voice(length: f32, pitch: Stops, low: Stops, high: Stops, loud: Stops, trill: f32) -> Vec<f32> {
    let n = (length * RATE) as usize;
    let mut phase = 0f32;
    (0..n)
        .map(|i| {
            let (t, u) = (i as f32 / RATE, i as f32 / n as f32);
            let f = line(u, pitch) * (1. + 0.012 * (t * 38.).sin());
            phase = (phase + f / RATE).fract();
            let (a, b) = (line(u, low), line(u, high));
            let peak = |f: f32, at: f32, wide: f32| 1. / (1. + ((f - at) / wide).powi(2));
            let mut v = 0.;
            let mut h = 1.;
            while h * f < 6500. {
                let tone = 0.10 + 1.1 * peak(h * f, a, 190.) + 0.75 * peak(h * f, b, 260.);
                v += tone / h.powf(0.7) * (phase * h * TAU).sin();
                h += 1.;
            }
            let shake = 1. - trill * (0.5 + 0.5 * (t * 27. * TAU).sin()) * (1. - u);
            v * line(u, loud) * shake
        })
        .collect()
}
fn purr() -> Vec<f32> {
    let (mut seed, mut low, mut lower) = (0x02f6_e2b1_u32, 0f32, 0f32);
    let n = (1.7 * RATE) as usize;
    (0..n)
        .map(|i| {
            let u = i as f32 / n as f32;
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = seed as f32 / u32::MAX as f32 * 2. - 1.;
            low += (noise - low) * 0.10;
            lower += (low - lower) * 0.10;
            // Twenty six soft beats a second, a little slower breathing in.
            let rate = if u < 0.5 { 24. } else { 27. };
            let beat = (i as f32 / RATE * rate).fract();
            let pulse = (-beat * 7.).exp() + 0.16;
            let breath = line(
                u,
                &[
                    (0., 0.),
                    (0.12, 1.),
                    (0.45, 0.8),
                    (0.52, 0.35),
                    (0.6, 0.9),
                    (0.88, 0.8),
                    (1., 0.),
                ],
            );
            lower * pulse * breath
        })
        .collect()
}
fn bell() -> Vec<f32> {
    let n = (0.5 * RATE) as usize;
    (0..n)
        .map(|i| {
            let ring = |t: f32| {
                if t < 0. {
                    return 0.;
                }
                [
                    (2350., 1., 9.),
                    (3890., 0.6, 13.),
                    (5470., 0.4, 18.),
                    (7120., 0.2, 26.),
                ]
                .iter()
                .map(|(f, a, d)| a * (t * f * TAU).sin() * (-t * d).exp())
                .sum::<f32>()
                    * (t * 900.).min(1.)
            };
            let t = i as f32 / RATE;
            (ring(t) + 0.5 * ring(t - 0.085)) * (1. - i as f32 / n as f32)
        })
        .collect()
}

/// The sound as a complete wave file.
pub fn wave(kind: Sound) -> Vec<u8> {
    let soft = [(0., 0.), (0.12, 1.), (0.6, 0.85), (1., 0.)];
    let (samples, peak) = match kind {
        Sound::Meow => (
            voice(
                0.62,
                &[(0., 470.), (0.3, 690.), (0.6, 620.), (1., 400.)],
                &[(0., 420.), (0.3, 950.), (0.65, 900.), (1., 480.)],
                &[(0., 2300.), (0.3, 1750.), (0.65, 1250.), (1., 850.)],
                &soft,
                0.,
            ),
            0.26,
        ),
        Sound::Chirp => (
            voice(
                0.3,
                &[(0., 430.), (0.5, 520.), (1., 860.)],
                &[(0., 450.), (1., 800.)],
                &[(0., 1500.), (1., 2100.)],
                &[(0., 0.), (0.15, 0.8), (0.75, 1.), (1., 0.)],
                0.85,
            ),
            0.24,
        ),
        Sound::Mew => (
            voice(
                0.3,
                &[(0., 760.), (0.35, 980.), (1., 700.)],
                &[(0., 700.), (0.4, 1000.), (1., 700.)],
                &[(0., 2600.), (1., 1800.)],
                &soft,
                0.,
            ),
            0.15,
        ),
        Sound::Squeak => (
            voice(
                0.15,
                &[(0., 1500.), (0.5, 2100.), (1., 1700.)],
                &[(0., 1700.), (1., 1900.)],
                &[(0., 3500.), (1., 3800.)],
                &soft,
                0.,
            ),
            0.14,
        ),
        Sound::Purr => (purr(), 0.22),
        Sound::Bell => (bell(), 0.09),
    };
    let most = samples.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&[1, 0, 1, 0]);
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&(RATE as u32 * 2).to_le_bytes());
    out.extend_from_slice(&[2, 0, 16, 0]);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    for v in samples {
        out.extend_from_slice(&((v / most * peak * 32767.) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sounds_are_soft_and_end_in_silence() {
        for kind in ALL {
            let w = wave(kind);
            assert_eq!(
                w.len(),
                44 + u32::from_le_bytes([w[40], w[41], w[42], w[43]]) as usize
            );
            let s: Vec<_> = w[44..]
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]) as i32)
                .collect();
            let most = s.iter().map(|v| v.abs()).max().unwrap();
            assert!((1500..9000).contains(&most), "{kind:?} {most}");
            // No click at either end.
            assert!(
                s[0].abs() < 200 && s.last().unwrap().abs() < 200,
                "{kind:?}"
            );
            std::fs::write(format!("target/{kind:?}.wav"), w).unwrap();
        }
    }
}
