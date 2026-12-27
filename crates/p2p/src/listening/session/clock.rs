//! The offset between this device's clock and the host's, from the pings.

use std::collections::VecDeque;

use super::state::ListenState;

/// Clock samples kept (the best recent RTT is retained).
const CLOCK_SAMPLES: usize = 8;

impl ListenState {
    /// Records a clock sample; the offset kept is that of the smallest RTT among the last
    /// ones (so it follows a slow drift).
    pub(super) fn add_sample(
        &mut self,
        offset: i64,
        rtt: u64,
    ) -> bool {
        if self.samples.len() >= CLOCK_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back((offset, rtt));
        let best = best_sample(&self.samples);
        let changed = best != self.clock;
        self.clock = best;
        changed
    }
}

/// The sample with the smallest RTT: the most reliable.
fn best_sample(samples: &VecDeque<(i64, u64)>) -> Option<(i64, u64)> {
    samples.iter().min_by_key(|(_, r)| *r).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_follows_the_best_recent_sample() {
        let mut w: VecDeque<(i64, u64)> = Default::default();
        assert_eq!(best_sample(&w), None);
        w.extend([(30, 80), (12, 20), (40, 90)]);
        assert_eq!(best_sample(&w), Some((12, 20)));
        // The best sample leaves the window: we follow the next ones.
        w.pop_front();
        w.pop_front();
        w.push_back((15, 35));
        assert_eq!(best_sample(&w), Some((15, 35)));
    }
}
