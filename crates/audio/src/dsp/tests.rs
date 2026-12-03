
use super::*;

const RATE: u32 = 48_000;

fn sine(
    freq: f32,
    amp: f32,
    frames: usize,
    channels: usize,
) -> Vec<f32> {
    let mut v = Vec::with_capacity(frames * channels);
    for n in 0..frames {
        let s = amp * (2.0 * std::f32::consts::PI * freq * n as f32 / RATE as f32).sin();
        for _ in 0..channels {
            v.push(s);
        }
    }
    v
}

/// Peak amplitude of the second half of a mono-like signal (once settled).
fn settled_peak(
    buf: &[f32],
    channels: usize,
) -> f32 {
    buf[buf.len() / 2..]
        .iter()
        .step_by(channels)
        .fold(0.0f32, |m, s| m.max(s.abs()))
}

/// Frequency estimated from the zero crossings of the first channel.
fn frequency(
    buf: &[f32],
    channels: usize,
) -> f32 {
    let mono: Vec<f32> = buf.iter().step_by(channels).copied().collect();
    let crossings = mono.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    crossings as f32 * RATE as f32 / mono.len() as f32
}

fn eq_with(
    band: usize,
    gain: f32,
) -> Equalizer {
    let mut gains = [0.0; EQ_BANDS];
    gains[band] = gain;
    let mut eq = Equalizer::new(RATE, 2);
    eq.set(EqSettings { enabled: true, preamp_db: 0.0, gains_db: gains });
    eq
}

fn run_eq(
    eq: &mut Equalizer,
    freq: f32,
) -> f32 {
    let mut buf = sine(freq, 0.1, RATE as usize, 2);
    for chunk in buf.chunks_mut(512) {
        eq.process(chunk);
    }
    settled_peak(&buf, 2) / 0.1
}

#[test]
fn flat_equalizer_changes_nothing() {
    let mut eq = Equalizer::new(RATE, 2);
    let original = sine(1000.0, 0.5, 4800, 2);
    let mut buf = original.clone();
    eq.process(&mut buf);
    assert_eq!(buf, original);
    assert!(eq.is_bypassed());
}

#[test]
fn boosted_band_raises_its_own_frequency_only() {
    // +12 dB is a factor of about 3.98.
    let at_center = run_eq(&mut eq_with(5, 12.0), 1000.0);
    assert!((3.5..4.4).contains(&at_center), "center gain {at_center}");
    let far = run_eq(&mut eq_with(5, 12.0), 100.0);
    assert!((0.9..1.15).contains(&far), "far gain {far}");
}

#[test]
fn cut_lowers_the_band() {
    let gain = run_eq(&mut eq_with(7, -12.0), 4000.0);
    assert!((0.2..0.3).contains(&gain), "gain {gain}");
}

#[test]
fn shelves_reach_the_ends_of_the_spectrum() {
    let low = run_eq(&mut eq_with(0, 12.0), 25.0);
    assert!(low > 2.5, "low shelf {low}");
    let high = run_eq(&mut eq_with(9, 12.0), 19_000.0);
    assert!(high > 2.5, "high shelf {high}");
}

#[test]
fn preamp_scales_the_signal() {
    let mut eq = Equalizer::new(RATE, 2);
    eq.set(EqSettings { enabled: true, preamp_db: -6.0, gains_db: [0.0; EQ_BANDS] });
    let gain = run_eq(&mut eq, 1000.0);
    assert!((0.48..0.52).contains(&gain), "gain {gain}");
}

#[test]
fn disabling_glides_back_to_bypass() {
    let mut eq = eq_with(5, 12.0);
    run_eq(&mut eq, 1000.0);
    eq.set(EqSettings::FLAT);
    let mut buf = sine(1000.0, 0.1, 480, 2);
    for _ in 0..40 {
        eq.process(&mut buf);
    }
    assert!(eq.is_bypassed());
}

#[test]
fn out_of_range_settings_are_clamped() {
    let s = EqSettings {
        enabled: true,
        preamp_db: f32::NAN,
        gains_db: [99.0; EQ_BANDS],
    }
    .clamped();
    assert_eq!(s.preamp_db, 0.0);
    assert!(s.gains_db.iter().all(|g| *g == EQ_RANGE_DB));
}

#[test]
fn presets_are_in_range_and_recognised() {
    for preset in EqPreset::ALL {
        let s = preset.settings();
        assert_eq!(s.clamped(), s, "{}", preset.id());
        assert!(s.preamp_db <= 0.0);
        assert_eq!(EqPreset::from_id(preset.id()), Some(preset));
        assert_eq!(EqPreset::matching(&preset.gains_db()), Some(preset));
    }
    assert_eq!(EqPreset::from_id("nope"), None);
}

#[test]
fn limiter_never_exceeds_its_ceiling() {
    let mut limiter = Limiter::new(RATE, 2);
    // A burst at 2.5 times full scale in the middle of quiet music.
    let mut buf = sine(220.0, 0.3, RATE as usize, 2);
    for v in &mut buf[40_000..60_000] {
        *v *= 8.0;
    }
    for chunk in buf.chunks_mut(441 * 2) {
        limiter.process(chunk);
    }
    let peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak <= Limiter::CEILING + 1e-4, "peak {peak}");
    assert!(peak > 0.9, "the limiter should still let the level through: {peak}");
}

#[test]
fn limiter_is_transparent_below_the_ceiling() {
    let mut limiter = Limiter::new(RATE, 2);
    let original = sine(440.0, 0.5, 4800, 2);
    let mut buf = original.clone();
    limiter.process(&mut buf);
    let delay = limiter.latency_frames() * 2;
    for i in delay..buf.len() {
        assert!((buf[i] - original[i - delay]).abs() < 1e-5, "sample {i}");
    }
}

#[test]
fn limiter_off_lets_everything_through() {
    let mut limiter = Limiter::new(RATE, 2);
    limiter.set_enabled(false);
    let mut buf = sine(440.0, 2.0, 4800, 2);
    limiter.process(&mut buf);
    let peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak > 1.9, "peak {peak}");
}

#[test]
fn loudness_of_a_reference_sine() {
    // A 1 kHz sine at -20 dBFS on both channels is close to -20 LUFS (K-weighting adds
    // about 0.7 dB there, and a stereo pair counts twice).
    let mut meter = LoudnessMeter::new(RATE, 2);
    meter.push(&sine(1000.0, 0.1, RATE as usize * 3, 2));
    let lufs = meter.integrated().expect("measured");
    assert!((-21.2..-19.2).contains(&lufs), "{lufs} LUFS");
}

#[test]
fn loudness_follows_the_level() {
    let measure = |amp: f32| {
        let mut meter = LoudnessMeter::new(RATE, 2);
        meter.push(&sine(1000.0, amp, RATE as usize * 2, 2));
        meter.integrated().expect("measured")
    };
    let diff = measure(0.2) - measure(0.1);
    assert!((diff - 6.02).abs() < 0.1, "{diff} dB");
}

#[test]
fn silence_has_no_loudness() {
    let mut meter = LoudnessMeter::new(RATE, 2);
    meter.push(&vec![0.0; RATE as usize * 4]);
    assert_eq!(meter.integrated(), None);
}

#[test]
fn normalizer_brings_a_loud_track_down_and_a_quiet_one_up() {
    let level = |amp: f32| {
        let mut n = Normalizer::new(RATE, 2);
        let mut buf = sine(1000.0, amp, RATE as usize * 8, 2);
        for chunk in buf.chunks_mut(2048) {
            n.process(chunk, 2);
        }
        (settled_peak(&buf, 2), n.gain_db())
    };
    let (loud_peak, loud_gain) = level(0.9);
    assert!(loud_gain < -1.0 && loud_peak < 0.9, "{loud_gain} dB, peak {loud_peak}");
    let (quiet_peak, quiet_gain) = level(0.05);
    assert!(quiet_gain > 1.0 && quiet_peak > 0.05, "{quiet_gain} dB, peak {quiet_peak}");
    let (_, gain) = level(0.2);
    // About -14 dBFS peak for a stereo sine is near the target: little correction.
    assert!(gain.abs() < 6.5);
}

#[test]
fn crossfade_never_plays_both_tracks_loudly() {
    assert_eq!(crossfade_gains(0.0), (1.0, 0.0));
    let (out, inn) = crossfade_gains(1.0);
    assert!(out.abs() < 1e-6 && (inn - 1.0).abs() < 1e-6);
    assert_eq!(crossfade_gains(-3.0), crossfade_gains(0.0));
    assert_eq!(crossfade_gains(9.0), crossfade_gains(1.0));
    let mut last = (1.0, 0.0);
    for i in 0..=100 {
        let (out, inn) = crossfade_gains(i as f32 / 100.0);
        // The outgoing track only goes down, the incoming one only goes up.
        assert!(out <= last.0 + 1e-6 && inn >= last.1 - 1e-6);
        // Whenever one is loud, the other is nearly silent.
        assert!(out.min(inn) < 0.2, "{out} / {inn} at {i} %");
        last = (out, inn);
    }
}

#[test]
fn tuning_derives_the_stages() {
    assert!(Tuning::NEUTRAL.is_neutral());
    // Speed with the pitch kept: stretch only.
    let t = Tuning { speed: 1.5, preserve_pitch: true, semitones: 0.0 };
    assert!((t.pitch_ratio() - 1.0).abs() < 1e-9);
    assert!((t.stretch_speed() - 1.5).abs() < 1e-9);
    // Tape: the pitch follows the speed, nothing to stretch.
    let t = Tuning { speed: 1.5, preserve_pitch: false, semitones: 0.0 };
    assert!((t.pitch_ratio() - 1.5).abs() < 1e-9);
    assert!((t.stretch_speed() - 1.0).abs() < 1e-9);
    // One octave up at normal speed.
    let t = Tuning { speed: 1.0, preserve_pitch: true, semitones: 12.0 };
    assert!((t.pitch_ratio() - 2.0).abs() < 1e-9);
    assert!((t.stretch_speed() - 0.5).abs() < 1e-9);
    assert_eq!(
        Tuning { speed: f32::NAN, preserve_pitch: true, semitones: 99.0 }.clamped(),
        Tuning { speed: 1.0, preserve_pitch: true, semitones: 12.0 }
    );
}

fn stretch_all(
    speed: f64,
    input: &[f32],
) -> Vec<f32> {
    let mut stretch = TimeStretch::new(RATE, 2, speed);
    let mut out = Vec::new();
    for chunk in input.chunks(1024 * 2) {
        stretch.process(chunk, &mut out);
    }
    stretch.finish(&mut out);
    out
}

#[test]
fn stretch_changes_the_duration_not_the_pitch() {
    let input = sine(440.0, 0.5, RATE as usize * 2, 2);
    for speed in [0.5, 0.75, 1.5, 2.0] {
        let out = stretch_all(speed, &input);
        let ratio = (input.len() as f64 / out.len() as f64) / speed;
        assert!((0.95..1.05).contains(&ratio), "speed {speed}: duration ratio {ratio}");
        let hz = frequency(&out[RATE as usize / 2..out.len() - RATE as usize / 2], 2);
        assert!((hz - 440.0).abs() < 12.0, "speed {speed}: {hz} Hz");
        let peak = settled_peak(&out, 2);
        assert!((0.4..0.6).contains(&peak), "speed {speed}: peak {peak}");
    }
}

#[test]
fn stretch_keeps_the_start_sharp() {
    let input = sine(440.0, 0.5, RATE as usize, 2);
    let out = stretch_all(1.5, &input);
    // No fade-in: the first hop is not windowed, so it carries full level quickly.
    let early = out[..2 * 1200].iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(early > 0.4, "{early}");
}

#[test]
fn shifter_raises_the_pitch() {
    let input = sine(440.0, 0.5, RATE as usize * 2, 2);
    let mut shifter = RateShifter::new(2, 2.0);
    let mut out = Vec::new();
    for chunk in input.chunks(1024 * 2) {
        shifter.process(chunk, &mut out);
    }
    let ratio = input.len() as f64 / out.len() as f64;
    assert!((1.98..2.02).contains(&ratio), "{ratio}");
    let hz = frequency(&out, 2);
    assert!((hz - 880.0).abs() < 8.0, "{hz} Hz");
}

#[test]
fn shifter_at_unit_ratio_is_transparent() {
    let input = sine(440.0, 0.5, 4800, 2);
    let mut shifter = RateShifter::new(2, 1.0);
    let mut out = Vec::new();
    shifter.process(&input, &mut out);
    // One frame of history lags the output; what is produced matches the input.
    let n = out.len();
    assert!(n >= input.len() - 8);
    for i in 2..n / 2 - 2 {
        assert!(
            (out[i * 2] - input[(i - 1) * 2 + 2]).abs() < 1e-3
                || (out[i * 2] - input[i * 2]).abs() < 1e-3
        );
    }
}
