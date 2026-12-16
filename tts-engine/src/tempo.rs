//! Changes the pace of speech without changing its pitch (WSOLA).
//!
//! Kokoro's own speed input drops sounds above 1x, so speech is made at 1x
//! and then stretched here.

/// `speed` above 1 makes the audio shorter.
pub fn stretch(input: &[f32], rate: u32, speed: f32) -> Vec<f32> {
    let window = ((rate as usize * 30) / 1000) & !1;
    if (speed - 1.0).abs() < 0.01 || input.len() < window * 2 {
        return input.to_vec();
    }
    let hop = window / 2;
    let search = rate as usize / 100;
    // A periodic Hann window: two halves that overlap add up to 1.
    let fade: Vec<f32> = (0..window)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / window as f32).cos())
        .collect();
    let length = (input.len() as f32 / speed) as usize;
    let mut out = vec![0.0; length + window];
    let mut previous = 0;
    for (n, position) in (0..length).step_by(hop).enumerate() {
        let ideal = ((position as f32 * speed) as usize).min(input.len() - window);
        let start = if n == 0 {
            0
        } else {
            // Take the piece near `ideal` that best continues the last one.
            let target = &input[(previous + hop).min(input.len() - window)..][..window];
            let low = ideal.saturating_sub(search);
            let high = (ideal + search).min(input.len() - window);
            (low..=high)
                .max_by(|&a, &b| {
                    similarity(target, &input[a..]).total_cmp(&similarity(target, &input[b..]))
                })
                .unwrap_or(ideal)
        };
        for i in 0..window {
            let gain = if n == 0 && i < hop { 1.0 } else { fade[i] };
            out[position + i] += input[start + i] * gain;
        }
        previous = start;
    }
    out.truncate(length);
    out
}

fn similarity(a: &[f32], b: &[f32]) -> f32 {
    let (mut dot, mut energy) = (0.0, 1e-9);
    for (x, y) in a.iter().zip(b).step_by(2) {
        dot += x * y;
        energy += y * y;
    }
    dot / energy.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_pitch_and_changes_length() {
        let rate = 24_000;
        let tone: Vec<f32> = (0..rate)
            .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / rate as f32).sin())
            .collect();
        for speed in [0.5, 1.5, 2.0] {
            let out = stretch(&tone, rate, speed);
            let seconds = out.len() as f32 / rate as f32;
            assert!((seconds - 1.0 / speed).abs() < 0.01);
            let middle = &out[rate as usize / 10..out.len() - rate as usize / 10];
            let crossings = middle
                .windows(2)
                .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
                .count();
            let frequency = crossings as f32 / (middle.len() as f32 / rate as f32);
            assert!(
                (frequency - 220.0).abs() < 6.0,
                "{speed}x gave {frequency} Hz"
            );
        }
    }
}
