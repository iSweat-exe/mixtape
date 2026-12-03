//! Courbes, interpolation d'une valeur dans le temps et calcul d'échelonnage.
//!
//! Tout est pur (sans GPUI) donc testable : `tween` et `rise` (voir `widgets`)
//! les branchent sur l'interface.

use std::time::{Duration, Instant};

/// Décélération marquée : démarrage vif, arrivée douce.
pub fn out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Décélération plus longue encore, pour les entrées d'écran.
pub fn out_quint(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(5)
}

/// Dépasse 1 puis revient : le « rebond » du badge de réussite.
pub fn out_back(t: f32) -> f32 {
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + C3 * t.powi(3) + C1 * t.powi(2)
}

/// Rebond discret (pic autour de 1,04) : pour les petits éléments qui « se posent »,
/// là où `out_back` (pic à 1,1) serait trop démonstratif.
pub fn out_back_soft(t: f32) -> f32 {
    const C1: f32 = 0.9;
    const C3: f32 = C1 + 1.0;
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + C3 * t.powi(3) + C1 * t.powi(2)
}

/// Avancement (0 à 1) d'un élément qui n'entre qu'après `delay_ms`, dans une
/// animation de `delay_ms + duration_ms` au total, vue à l'instant normalisé `t`.
pub fn staggered(
    t: f32,
    delay_ms: f32,
    duration_ms: f32,
) -> f32 {
    let total = delay_ms + duration_ms;
    if duration_ms <= 0.0 || total <= 0.0 {
        return 1.0;
    }
    ((t.clamp(0.0, 1.0) * total - delay_ms) / duration_ms).clamp(0.0, 1.0)
}

/// Décalage horizontal d'une secousse, amorti, en pixels (`t` de 0 à 1).
pub fn shake(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (t * std::f32::consts::PI * 6.0).sin() * (1.0 - t) * 7.0
}

/// Lissage exponentiel : rapproche `current` de `target`, indépendamment de la
/// cadence d'affichage (`rate` en 1/s : plus c'est grand, plus c'est vif).
pub fn approach(
    current: f32,
    target: f32,
    dt: f32,
    rate: f32,
) -> f32 {
    let k = 1.0 - (-rate * dt.max(0.0)).exp();
    current + (target - current) * k
}

/// Valeur qui glisse vers sa cible. Une nouvelle cible repart de la valeur
/// affichée à cet instant : pas de saut si on change d'avis en route.
#[derive(Debug, Clone, Copy)]
pub struct Tween {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
}

impl Tween {
    pub fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: Instant::now(),
            duration: Duration::ZERO,
        }
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn progress(
        &self,
        now: Instant,
    ) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }
        (now.saturating_duration_since(self.start).as_secs_f32() / self.duration.as_secs_f32())
            .clamp(0.0, 1.0)
    }

    pub fn value(
        &self,
        now: Instant,
    ) -> f32 {
        self.from + (self.to - self.from) * out_cubic(self.progress(now))
    }

    pub fn is_animating(
        &self,
        now: Instant,
    ) -> bool {
        self.progress(now) < 1.0
    }

    /// Nouvelle cible, atteinte en `duration` (nulle : on y est tout de suite).
    pub fn retarget(
        &mut self,
        to: f32,
        now: Instant,
        duration: Duration,
    ) {
        if (to - self.to).abs() < f32::EPSILON {
            return;
        }
        self.from = self.value(now);
        self.to = to;
        self.start = now;
        self.duration = duration;
    }
}

/// Ressort : une valeur qui rejoint sa cible en gardant sa vitesse. Interrompu en
/// route (nouvelle cible), il repart de la position **et de la vitesse** du moment :
/// pas de saccade, contrairement à une courbe à durée fixe qui redémarre à zéro.
///
/// `response` est la période naturelle (en secondes : plus elle est petite, plus
/// c'est vif) ; `damping` vaut 1 pour arriver sans rebond, moins pour rebondir
/// (0,6 à 0,8 : rebond léger).
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
    last: Instant,
}

impl Spring {
    pub fn new(value: f32) -> Self {
        Self { value, velocity: 0.0, target: value, last: Instant::now() }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    /// Arrivé et immobile : plus besoin de demander d'images.
    pub fn settled(&self) -> bool {
        (self.value - self.target).abs() < 1e-3 && self.velocity.abs() < 1e-2
    }

    pub fn set_target(
        &mut self,
        target: f32,
    ) {
        self.target = target;
    }

    /// Fait avancer le ressort jusqu'à `now`. Indépendant de la cadence : le temps
    /// écoulé est découpé en pas fins (et plafonné, pour un retour après une pause).
    pub fn advance(
        &mut self,
        now: Instant,
        response: f32,
        damping: f32,
    ) {
        let dt = now.saturating_duration_since(self.last).as_secs_f32().min(0.05);
        self.last = now;
        if self.settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return;
        }
        let omega = std::f32::consts::TAU / response.max(0.01);
        let steps = ((dt * 240.0).ceil() as usize).clamp(1, 16);
        let h = dt / steps as f32;
        for _ in 0..steps {
            let accel =
                omega * omega * (self.target - self.value) - 2.0 * damping * omega * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }
        if self.settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(
        a: f32,
        b: f32,
    ) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn easings_start_at_zero_and_end_at_one() {
        for f in [out_cubic, out_quint, out_back] {
            assert!(close(f(0.0), 0.0), "début");
            assert!(close(f(1.0), 1.0), "fin");
        }
    }

    #[test]
    fn easings_ignore_out_of_range_input() {
        for f in [out_cubic, out_quint, out_back] {
            assert!(close(f(-5.0), f(0.0)));
            assert!(close(f(7.0), f(1.0)));
        }
    }

    #[test]
    fn decelerating_easings_never_fall_behind_linear() {
        for step in 1..20 {
            let t = step as f32 / 20.0;
            assert!(out_cubic(t) >= t && out_quint(t) >= out_cubic(t), "t = {t}");
        }
    }

    #[test]
    fn out_back_overshoots_then_settles() {
        let peak = (0..=100).map(|i| out_back(i as f32 / 100.0)).fold(0.0_f32, f32::max);
        assert!(peak > 1.05 && peak < 1.2, "pic : {peak}");
    }

    #[test]
    fn stagger_waits_for_its_turn() {
        // Retard 100 ms, durée 300 ms, total 400 ms.
        assert!(close(staggered(0.0, 100.0, 300.0), 0.0));
        assert!(close(staggered(0.25, 100.0, 300.0), 0.0), "pile à la fin du retard");
        assert!(close(staggered(0.625, 100.0, 300.0), 0.5), "à mi-chemin");
        assert!(close(staggered(1.0, 100.0, 300.0), 1.0));
    }

    #[test]
    fn stagger_without_duration_is_instant() {
        assert!(close(staggered(0.0, 50.0, 0.0), 1.0));
        assert!(close(staggered(0.0, 0.0, 0.0), 1.0));
    }

    #[test]
    fn later_elements_enter_later() {
        let at = |delay: f32| staggered(0.5, delay, 300.0);
        assert!(at(0.0) > at(50.0) && at(50.0) > at(100.0));
    }

    #[test]
    fn shake_dies_out() {
        assert!(close(shake(0.0), 0.0));
        assert!(close(shake(1.0), 0.0));
        let peak = (0..=100).map(|i| shake(i as f32 / 100.0).abs()).fold(0.0_f32, f32::max);
        assert!(peak > 3.0 && peak <= 7.0, "amplitude : {peak}");
        assert!(shake(0.9).abs() < shake(0.1).abs() + 1.0);
    }

    #[test]
    fn approach_converges_without_overshooting() {
        let mut value = 0.0;
        for _ in 0..600 {
            let next = approach(value, 1.0, 1.0 / 60.0, 12.0);
            assert!(next >= value && next <= 1.0);
            value = next;
        }
        assert!(close(value, 1.0));
    }

    #[test]
    fn approach_does_not_depend_on_frame_rate() {
        let run = |fps: f32| {
            let mut v = 0.0;
            for _ in 0..(fps * 0.25) as usize {
                v = approach(v, 1.0, 1.0 / fps, 12.0);
            }
            v
        };
        assert!((run(40.0) - run(120.0)).abs() < 0.001);
    }

    #[test]
    fn approach_with_no_time_does_not_move() {
        assert!(close(approach(0.3, 1.0, 0.0, 12.0), 0.3));
        assert!(close(approach(0.3, 1.0, -1.0, 12.0), 0.3));
    }

    #[test]
    fn tween_starts_at_rest() {
        let t = Tween::new(0.4);
        let now = Instant::now();
        assert!(close(t.value(now), 0.4));
        assert!(!t.is_animating(now));
    }

    #[test]
    fn tween_moves_to_its_target() {
        let start = Instant::now();
        let mut t = Tween::new(0.0);
        t.retarget(1.0, start, Duration::from_millis(100));
        assert!(t.is_animating(start));
        assert!(close(t.value(start), 0.0));
        let mid = t.value(start + Duration::from_millis(50));
        assert!(mid > 0.5 && mid < 1.0, "décélération : {mid}");
        let end = start + Duration::from_millis(100);
        assert!(close(t.value(end), 1.0));
        assert!(!t.is_animating(end));
    }

    #[test]
    fn tween_changing_its_mind_does_not_jump() {
        let start = Instant::now();
        let mut t = Tween::new(0.0);
        t.retarget(1.0, start, Duration::from_millis(100));
        let later = start + Duration::from_millis(40);
        let before = t.value(later);
        t.retarget(0.0, later, Duration::from_millis(100));
        assert!(close(t.value(later), before), "repart de la valeur affichée");
        assert!(close(t.target(), 0.0));
    }

    #[test]
    fn tween_ignores_an_unchanged_target() {
        let start = Instant::now();
        let mut t = Tween::new(0.0);
        t.retarget(1.0, start, Duration::from_millis(100));
        let later = start + Duration::from_millis(60);
        let before = t.value(later);
        t.retarget(1.0, later, Duration::from_millis(100));
        assert!(close(t.value(later), before), "ne redémarre pas");
    }

    #[test]
    fn tween_with_zero_duration_jumps() {
        let now = Instant::now();
        let mut t = Tween::new(0.0);
        t.retarget(1.0, now, Duration::ZERO);
        assert!(close(t.value(now), 1.0));
        assert!(!t.is_animating(now));
    }

    fn run(
        spring: &mut Spring,
        seconds: f32,
        fps: f32,
        response: f32,
        damping: f32,
    ) -> f32 {
        let mut now = Instant::now();
        spring.last = now;
        let mut peak = spring.value();
        for _ in 0..(seconds * fps) as usize {
            now += Duration::from_secs_f32(1.0 / fps);
            spring.advance(now, response, damping);
            peak = peak.max(spring.value());
        }
        peak
    }

    #[test]
    fn critically_damped_spring_arrives_without_overshoot() {
        let mut s = Spring::new(0.0);
        s.set_target(1.0);
        let peak = run(&mut s, 1.5, 60.0, 0.25, 1.0);
        assert!(peak <= 1.0 + 1e-3, "pic : {peak}");
        assert!(s.settled() && close(s.value(), 1.0));
    }

    #[test]
    fn underdamped_spring_overshoots_a_little_then_settles() {
        let mut s = Spring::new(0.0);
        s.set_target(1.0);
        let peak = run(&mut s, 2.0, 60.0, 0.3, 0.6);
        assert!(peak > 1.02 && peak < 1.15, "pic : {peak}");
        assert!(s.settled());
    }

    #[test]
    fn spring_keeps_its_velocity_when_interrupted() {
        let mut s = Spring::new(0.0);
        s.set_target(1.0);
        run(&mut s, 0.08, 60.0, 0.25, 1.0);
        let (value, velocity) = (s.value(), s.velocity());
        assert!(velocity > 0.5, "il est en route : {velocity}");
        s.set_target(0.0);
        assert!(close(s.value(), value) && close(s.velocity(), velocity), "ni saut ni arrêt net");
    }

    #[test]
    fn spring_does_not_depend_on_frame_rate() {
        let at = |fps: f32| {
            let mut s = Spring::new(0.0);
            s.set_target(1.0);
            run(&mut s, 0.2, fps, 0.3, 0.8);
            s.value()
        };
        assert!((at(40.0) - at(144.0)).abs() < 0.02);
    }

    #[test]
    fn a_settled_spring_stays_put() {
        let mut s = Spring::new(0.5);
        run(&mut s, 0.5, 60.0, 0.25, 1.0);
        assert!(s.settled() && close(s.value(), 0.5));
    }

    #[test]
    fn soft_back_overshoots_less_than_back() {
        let peak =
            |f: fn(f32) -> f32| (0..=100).map(|i| f(i as f32 / 100.0)).fold(0.0_f32, f32::max);
        let soft = peak(out_back_soft);
        assert!(soft > 1.01 && soft < peak(out_back), "pic : {soft}");
        assert!(close(out_back_soft(0.0), 0.0) && close(out_back_soft(1.0), 1.0));
    }
}
