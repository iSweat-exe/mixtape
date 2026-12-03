//! Horloge de lecture lissée pour les paroles mot par mot.
//!
//! Le moteur n'est lu que cinq fois par seconde et sa position avance par à-coups
//! (taille des tampons audio). Entre deux lectures on avance donc avec l'horloge
//! de l'interface, et à chaque lecture on se recale en douceur : un petit écart
//! est absorbé peu à peu, un grand écart (déplacement, changement de piste) est
//! suivi aussitôt.

use std::time::Instant;

/// Au-delà de cet écart (ms) entre l'horloge et le moteur, on se cale d'un coup.
const SNAP_MS: f64 = 150.0;
/// Part de l'écart rattrapée à chaque lecture du moteur.
const BLEND: f64 = 0.25;
/// On n'extrapole jamais plus loin que cela sans nouvelle lecture (ms).
const MAX_AHEAD_MS: f64 = 600.0;

#[derive(Debug, Clone, Copy)]
pub(in crate::shell) struct PlayClock {
    base_ms: f64,
    at: Instant,
    playing: bool,
}

impl PlayClock {
    pub fn new(now: Instant) -> Self {
        Self { base_ms: 0.0, at: now, playing: false }
    }

    fn predict(
        &self,
        now: Instant,
    ) -> f64 {
        if !self.playing {
            return self.base_ms;
        }
        let ahead = now.saturating_duration_since(self.at).as_secs_f64() * 1000.0;
        self.base_ms + ahead.min(MAX_AHEAD_MS)
    }

    /// Une nouvelle lecture du moteur : `measured_ms` à l'instant `now`.
    pub fn observe(
        &mut self,
        measured_ms: u64,
        playing: bool,
        now: Instant,
    ) {
        let measured = measured_ms as f64;
        let predicted = self.predict(now);
        let close = (measured - predicted).abs() < SNAP_MS;
        self.base_ms = if playing && self.playing && close {
            predicted + (measured - predicted) * BLEND
        } else {
            measured
        };
        self.at = now;
        self.playing = playing;
    }

    /// Position à l'instant `now`, en millisecondes.
    pub fn position_ms(
        &self,
        now: Instant,
    ) -> u64 {
        self.predict(now).max(0.0) as u64
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::PlayClock;

    fn at(
        t0: Instant,
        ms: u64,
    ) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn advances_between_readings() {
        let t0 = Instant::now();
        let mut c = PlayClock::new(t0);
        c.observe(10_000, true, t0);
        assert_eq!(c.position_ms(at(t0, 100)), 10_100);
    }

    #[test]
    fn small_jitter_is_absorbed_gradually() {
        let t0 = Instant::now();
        let mut c = PlayClock::new(t0);
        c.observe(10_000, true, t0);
        // Le moteur lit 10_240 alors que l'horloge dit 10_200 : écart de 40 ms.
        c.observe(10_240, true, at(t0, 200));
        let p = c.position_ms(at(t0, 200));
        assert!((10_205..10_215).contains(&p), "recalage doux attendu, {p}");
    }

    #[test]
    fn never_jumps_back_by_more_than_a_few_ms() {
        let t0 = Instant::now();
        let mut c = PlayClock::new(t0);
        c.observe(10_000, true, t0);
        let before = c.position_ms(at(t0, 200));
        c.observe(10_100, true, at(t0, 200));
        let after = c.position_ms(at(t0, 200));
        assert!(before - after <= 30, "{before} -> {after}");
    }

    #[test]
    fn seeks_snap_immediately() {
        let t0 = Instant::now();
        let mut c = PlayClock::new(t0);
        c.observe(10_000, true, t0);
        c.observe(60_000, true, at(t0, 200));
        assert_eq!(c.position_ms(at(t0, 200)), 60_000);
        c.observe(5_000, true, at(t0, 400));
        assert_eq!(c.position_ms(at(t0, 400)), 5_000);
    }

    #[test]
    fn paused_clock_does_not_move() {
        let t0 = Instant::now();
        let mut c = PlayClock::new(t0);
        c.observe(10_000, false, t0);
        assert_eq!(c.position_ms(at(t0, 5_000)), 10_000);
    }

    #[test]
    fn extrapolation_is_capped_when_readings_stop() {
        let t0 = Instant::now();
        let mut c = PlayClock::new(t0);
        c.observe(10_000, true, t0);
        assert_eq!(c.position_ms(at(t0, 10_000)), 10_600);
    }
}
