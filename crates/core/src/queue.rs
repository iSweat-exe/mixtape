//! File de lecture.

use crate::TrackRef;

#[derive(Debug, Clone, Default)]
pub struct Queue {
    tracks: Vec<TrackRef>,
    current: Option<usize>,
}

impl Queue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tracks(&self) -> &[TrackRef] {
        &self.tracks
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn push(&mut self, track: TrackRef) {
        self.tracks.push(track);
    }

    pub fn current(&self) -> Option<&TrackRef> {
        self.current.and_then(|i| self.tracks.get(i))
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    /// Place la tête de lecture sur `index`. Renvoie `None` si l'index est hors limites.
    pub fn jump_to(&mut self, index: usize) -> Option<&TrackRef> {
        if index >= self.tracks.len() {
            return None;
        }
        self.current = Some(index);
        self.tracks.get(index)
    }

    /// Avance d'une piste. Sans piste courante, démarre au début.
    pub fn advance(&mut self) -> Option<&TrackRef> {
        let next = self.current.map_or(0, |i| i + 1);
        self.jump_to(next)
    }

    /// Recule d'une piste, sans dépasser le début.
    pub fn back(&mut self) -> Option<&TrackRef> {
        let prev = self.current?.checked_sub(1)?;
        self.jump_to(prev)
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProviderId;

    fn queue(n: usize) -> Queue {
        let mut q = Queue::new();
        for i in 0..n {
            q.push(TrackRef::new(ProviderId::YtMusic, i.to_string()));
        }
        q
    }

    #[test]
    fn advance_and_back() {
        let mut q = queue(2);
        assert!(q.current().is_none());
        assert_eq!(q.advance().unwrap().id, "0");
        assert_eq!(q.advance().unwrap().id, "1");
        assert!(q.advance().is_none());
        assert_eq!(
            q.current_index(),
            Some(1),
            "la tête reste sur la dernière piste"
        );
        assert_eq!(q.back().unwrap().id, "0");
        assert!(q.back().is_none());
    }

    #[test]
    fn empty_queue() {
        let mut q = Queue::new();
        assert!(q.advance().is_none());
        assert!(q.back().is_none());
        assert!(q.jump_to(0).is_none());
    }
}
