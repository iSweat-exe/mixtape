//! File de lecture : ordre visible, ordre de lecture (aléatoire ou non), répétition.

use crate::TrackRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    /// Reprend au début après la dernière piste.
    All,
    /// Rejoue la piste en cours à la fin (« Suivant » passe quand même à la suivante).
    One,
}

impl RepeatMode {
    /// Mode suivant, dans l'ordre du bouton de la barre de lecture.
    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

/// File de lecture.
///
/// `tracks` est l'ordre affiché, que l'utilisateur réordonne. `order` est l'ordre
/// de lecture : identique sans aléatoire, mélangé avec. La piste en cours garde sa
/// place quand on active ou désactive l'aléatoire.
#[derive(Debug, Clone, Default)]
pub struct Queue {
    tracks: Vec<TrackRef>,
    /// Pour chaque piste (ordre affiché) : ajoutée « à la file » par l'utilisateur,
    /// donc lue avant la suite de la playlist ou de l'album en cours.
    added: Vec<bool>,
    order: Vec<usize>,
    /// Position dans `order`.
    pos: Option<usize>,
    shuffle: bool,
    repeat: RepeatMode,
    rng: u64,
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

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    /// Ajoute à la fin de la file.
    pub fn push(&mut self, track: TrackRef) {
        self.tracks.push(track);
        self.added.push(false);
        let index = self.tracks.len() - 1;
        if self.shuffle {
            // Place aléatoire parmi les pistes encore à jouer.
            let start = self.pos.map_or(0, |p| p + 1);
            let span = self.order.len() - start + 1;
            let at = start + (self.next_random() % span as u64) as usize;
            self.order.insert(at, index);
        } else {
            self.order.push(index);
        }
    }

    pub fn extend(&mut self, tracks: impl IntoIterator<Item = TrackRef>) {
        for t in tracks {
            self.push(t);
        }
    }

    /// Lit une collection (playlist, album…) : ses pistes sont insérées juste
    /// après la piste en cours et la lecture passe à `tracks[first]`. Avec
    /// l'aléatoire, les autres suivent dans un ordre mélangé ; sinon dans
    /// l'ordre, celles d'avant `first` restant derrière (« Précédent »).
    pub fn play_next_collection(
        &mut self,
        tracks: Vec<TrackRef>,
        first: usize,
    ) -> Option<&TrackRef> {
        let n = tracks.len();
        if n == 0 {
            return None;
        }
        let first = first.min(n - 1);
        let at = self.current_index().map_or(0, |i| i + 1);
        for (k, t) in tracks.into_iter().enumerate() {
            self.tracks.insert(at + k, t);
            self.added.insert(at + k, false);
        }
        for i in &mut self.order {
            if *i >= at {
                *i += n;
            }
        }
        let order_at = self.pos.map_or(0, |p| p + 1);
        let new: Vec<usize> = if self.shuffle {
            let mut rest: Vec<usize> = (at..at + n).filter(|&i| i != at + first).collect();
            for i in (1..rest.len()).rev() {
                let j = (self.next_random() % (i as u64 + 1)) as usize;
                rest.swap(i, j);
            }
            std::iter::once(at + first).chain(rest).collect()
        } else {
            (at..at + n).collect()
        };
        let skip = if self.shuffle { 0 } else { first };
        self.order.splice(order_at..order_at, new);
        self.pos = Some(order_at + skip);
        self.current()
    }

    /// Insère juste après la piste en cours (« Lire ensuite »).
    pub fn insert_next(&mut self, track: TrackRef) {
        let at = self.current_index().map_or(0, |i| i + 1);
        self.tracks.insert(at, track);
        self.added.insert(at, false);
        for i in &mut self.order {
            if *i >= at {
                *i += 1;
            }
        }
        let order_at = self.pos.map_or(0, |p| p + 1);
        self.order.insert(order_at, at);
    }

    /// « Ajouter à la file » : après la piste en cours et après les pistes déjà
    /// ajoutées, donc avant la suite de la playlist, dans l'ordre des ajouts.
    pub fn add_to_queue(&mut self, track: TrackRef) {
        let mut at = self.current_index().map_or(0, |i| i + 1);
        while self.added.get(at) == Some(&true) {
            at += 1;
        }
        self.tracks.insert(at, track);
        self.added.insert(at, true);
        for i in &mut self.order {
            if *i >= at {
                *i += 1;
            }
        }
        let mut order_at = self.pos.map_or(0, |p| p + 1);
        while order_at < self.order.len() && self.added[self.order[order_at]] {
            order_at += 1;
        }
        self.order.insert(order_at, at);
    }

    /// Vrai si la piste `index` (ordre affiché) a été ajoutée à la file.
    pub fn is_added(&self, index: usize) -> bool {
        self.added.get(index).copied().unwrap_or(false)
    }

    /// Retire tout ce qui reste à lire ; garde la piste en cours et l'historique.
    pub fn clear_upcoming(&mut self) {
        let upcoming: Vec<usize> = self.upcoming().collect();
        let mut sorted = upcoming;
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        for i in sorted {
            self.remove(i);
        }
    }

    /// Piste en cours.
    pub fn current(&self) -> Option<&TrackRef> {
        self.current_index().map(|i| &self.tracks[i])
    }

    /// Index de la piste en cours dans l'ordre affiché.
    pub fn current_index(&self) -> Option<usize> {
        self.pos.and_then(|p| self.order.get(p).copied())
    }

    /// Pistes à venir, dans l'ordre de lecture (index dans l'ordre affiché).
    pub fn upcoming(&self) -> impl Iterator<Item = usize> + '_ {
        let start = self.pos.map_or(0, |p| p + 1);
        self.order[start.min(self.order.len())..].iter().copied()
    }

    /// Lit la piste `index` (ordre affiché).
    pub fn jump_to(&mut self, index: usize) -> Option<&TrackRef> {
        let p = self.order.iter().position(|&i| i == index)?;
        self.pos = Some(p);
        self.tracks.get(index)
    }

    /// « Suivant » demandé par l'utilisateur : passe à la piste suivante même en
    /// répétition d'une piste ; en fin de file, reprend au début si une répétition
    /// est active (comme les lecteurs habituels).
    pub fn advance(&mut self) -> Option<&TrackRef> {
        if self.order.is_empty() {
            return None;
        }
        let next = self.pos.map_or(0, |p| p + 1);
        if next < self.order.len() {
            self.pos = Some(next);
        } else if self.repeat != RepeatMode::Off {
            self.pos = Some(0);
        } else {
            return None;
        }
        self.current()
    }

    /// Fin naturelle de la piste : comme `advance`, mais rejoue la même piste en
    /// répétition d'une piste.
    pub fn advance_auto(&mut self) -> Option<&TrackRef> {
        if self.repeat == RepeatMode::One && self.pos.is_some() {
            return self.current();
        }
        self.advance()
    }

    /// Piste précédente, sans dépasser le début (sauf en répétition de la file).
    pub fn back(&mut self) -> Option<&TrackRef> {
        let p = self.pos?;
        if p > 0 {
            self.pos = Some(p - 1);
        } else if self.repeat == RepeatMode::All && !self.order.is_empty() {
            self.pos = Some(self.order.len() - 1);
        } else {
            return None;
        }
        self.current()
    }

    /// Déplace une piste dans l'ordre affiché. La piste en cours reste la même.
    pub fn move_track(&mut self, from: usize, to: usize) {
        if from >= self.tracks.len() || to >= self.tracks.len() || from == to {
            return;
        }
        let track = self.tracks.remove(from);
        self.tracks.insert(to, track);
        let flag = self.added.remove(from);
        self.added.insert(to, flag);
        let remap = |i: usize| {
            if i == from {
                to
            } else if from < to && i > from && i <= to {
                i - 1
            } else if to < from && i >= to && i < from {
                i + 1
            } else {
                i
            }
        };
        for i in &mut self.order {
            *i = remap(*i);
        }
        if !self.shuffle {
            // Sans aléatoire, l'ordre de lecture suit l'ordre affiché.
            let current = self.current_index();
            self.order = (0..self.tracks.len()).collect();
            self.pos = current;
        }
    }

    /// Retire une piste. Si c'était la piste en cours, la tête passe à la suivante
    /// (renvoie `true` pour que l'appelant relance la lecture).
    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.tracks.len() {
            return false;
        }
        let was_current = self.current_index() == Some(index);
        self.tracks.remove(index);
        self.added.remove(index);
        let p = self.order.iter().position(|&i| i == index);
        if let Some(p) = p {
            self.order.remove(p);
            if let Some(pos) = self.pos {
                if p < pos {
                    self.pos = Some(pos - 1);
                } else if p == pos && pos >= self.order.len() {
                    self.pos = None;
                }
            }
        }
        for i in &mut self.order {
            if *i > index {
                *i -= 1;
            }
        }
        was_current
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.added.clear();
        self.order.clear();
        self.pos = None;
    }

    /// Active ou désactive l'aléatoire. `seed` initialise le mélange (l'heure, par
    /// exemple) : ce crate n'a pas de source de hasard.
    pub fn set_shuffle(&mut self, shuffle: bool, seed: u64) {
        self.shuffle = shuffle;
        let current = self.current_index();
        if shuffle {
            self.rng = seed | 1;
            let mut rest: Vec<usize> = (0..self.tracks.len())
                .filter(|&i| Some(i) != current)
                .collect();
            // Fisher-Yates.
            for i in (1..rest.len()).rev() {
                let j = (self.next_random() % (i as u64 + 1)) as usize;
                rest.swap(i, j);
            }
            self.order = current.into_iter().chain(rest).collect();
            self.pos = current.map(|_| 0);
        } else {
            self.order = (0..self.tracks.len()).collect();
            self.pos = current;
        }
    }

    /// xorshift64 : suffisant pour mélanger une file.
    fn next_random(&mut self) -> u64 {
        if self.rng == 0 {
            self.rng = 0x9E37_79B9_7F4A_7C15;
        }
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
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

    fn ids(q: &Queue) -> Vec<String> {
        q.tracks().iter().map(|t| t.id.clone()).collect()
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

    #[test]
    fn repeat_modes() {
        let mut q = queue(2);
        q.set_repeat(RepeatMode::All);
        q.jump_to(1);
        assert_eq!(q.advance().unwrap().id, "0", "reprend au début");
        assert_eq!(q.back().unwrap().id, "1", "et revient à la fin");

        q.set_repeat(RepeatMode::One);
        assert_eq!(
            q.advance_auto().unwrap().id,
            "1",
            "fin de piste : on la rejoue"
        );
        assert_eq!(
            q.advance().unwrap().id,
            "0",
            "Suivant passe quand même, en bouclant"
        );
        q.set_repeat(RepeatMode::Off);
        q.jump_to(1);
        assert!(q.advance().is_none(), "sans répétition, la file s'arrête");
        assert_eq!(RepeatMode::Off.cycle().cycle().cycle(), RepeatMode::Off);
    }

    fn play_order(q: &Queue) -> Vec<String> {
        let mut out: Vec<String> = q.current().map(|t| t.id.clone()).into_iter().collect();
        out.extend(q.upcoming().map(|i| q.tracks()[i].id.clone()));
        out
    }

    fn collection(n: usize) -> Vec<TrackRef> {
        (0..n)
            .map(|i| TrackRef::new(ProviderId::YtMusic, format!("p{i}")))
            .collect()
    }

    #[test]
    fn collection_plays_in_order_without_shuffle() {
        let mut q = Queue::new();
        assert_eq!(q.play_next_collection(collection(4), 1).unwrap().id, "p1");
        assert_eq!(play_order(&q), ["p1", "p2", "p3"]);
        assert_eq!(
            q.back().unwrap().id,
            "p0",
            "celles d'avant restent derrière"
        );
    }

    #[test]
    fn collection_is_shuffled_when_shuffle_is_on() {
        let mut q = queue(2);
        q.jump_to(0);
        q.set_shuffle(true, 7);
        let start = q
            .play_next_collection(collection(30), 4)
            .unwrap()
            .id
            .clone();
        assert_eq!(start, "p4", "la piste choisie d'abord");
        let order = play_order(&q);
        let playlist: Vec<&String> = order.iter().filter(|id| id.starts_with('p')).collect();
        assert_eq!(playlist.len(), 30, "chaque piste une fois");
        let sorted: Vec<String> = (0..30).map(|i| format!("p{i}")).collect();
        assert_ne!(
            playlist.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            sorted.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            "mélangées"
        );
        // Les 30 pistes passent avant le reste de l'ancienne file.
        assert!(order[..30].iter().all(|id| id.starts_with('p')));
    }

    #[test]
    fn shuffle_keeps_current_and_visits_all() {
        let mut q = queue(20);
        q.jump_to(7);
        q.set_shuffle(true, 42);
        assert_eq!(q.current_index(), Some(7));
        let mut seen: Vec<usize> = q.upcoming().collect();
        assert_eq!(seen.len(), 19);
        assert_ne!(
            seen,
            (0..20).filter(|&i| i != 7).collect::<Vec<_>>(),
            "mélangé"
        );
        seen.sort_unstable();
        assert_eq!(
            seen,
            (0..20).filter(|&i| i != 7).collect::<Vec<_>>(),
            "chaque piste une fois"
        );

        q.set_shuffle(false, 0);
        assert_eq!(q.current_index(), Some(7));
        assert_eq!(
            q.upcoming().collect::<Vec<_>>(),
            (8..20).collect::<Vec<_>>()
        );
    }

    #[test]
    fn move_track_keeps_current() {
        let mut q = queue(4);
        q.jump_to(1);
        q.move_track(1, 3);
        assert_eq!(ids(&q), ["0", "2", "3", "1"]);
        assert_eq!(q.current().unwrap().id, "1");
        assert!(
            q.upcoming().next().is_none(),
            "elle est maintenant la dernière"
        );

        q.move_track(3, 0);
        assert_eq!(ids(&q), ["1", "0", "2", "3"]);
        assert_eq!(q.upcoming().collect::<Vec<_>>(), [1, 2, 3]);
        q.move_track(9, 0); // hors limites : ignoré
        assert_eq!(q.len(), 4);
    }

    #[test]
    fn remove_and_insert_next() {
        let mut q = queue(4);
        q.jump_to(1);
        assert!(!q.remove(3));
        assert!(q.remove(1), "piste en cours retirée");
        assert_eq!(ids(&q), ["0", "2"]);
        assert_eq!(q.current().unwrap().id, "2", "la tête passe à la suivante");

        q.insert_next(TrackRef::new(ProviderId::Spotify, "x"));
        assert_eq!(ids(&q), ["0", "2", "x"]);
        assert_eq!(q.advance().unwrap().id, "x");

        q.clear();
        assert!(q.is_empty() && q.current().is_none());
    }

    #[test]
    fn added_tracks_play_before_the_rest_in_order() {
        let t = |id: &str| TrackRef::new(ProviderId::Local, id);
        let mut q = Queue::new();
        q.extend([t("a"), t("b"), t("c")]);
        q.advance(); // a
        q.add_to_queue(t("x"));
        q.add_to_queue(t("y"));
        let ids: Vec<&str> = q.upcoming().map(|i| q.tracks()[i].id.as_str()).collect();
        assert_eq!(ids, ["x", "y", "b", "c"]);
        assert!(q.is_added(1) && q.is_added(2) && !q.is_added(3));
        // Déplacer garde le marqueur avec la piste.
        q.move_track(2, 4);
        assert_eq!(q.tracks()[4].id, "y");
        assert!(q.is_added(4) && !q.is_added(2));
        q.clear_upcoming();
        assert_eq!(q.len(), 1);
        assert_eq!(q.current().unwrap().id, "a");
    }
}
