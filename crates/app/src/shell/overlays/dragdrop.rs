//! Glisser-déposer (maquette « Glisser-déposer ») :
//!
//! - pistes d'une playlist ou de la file glissées sur une playlist de la barre
//!   latérale : la cible valide s'éclaire et dit ce qui va se passer, la cible
//!   refusée (lecture seule) explique pourquoi ;
//! - fichier déposé sur la fenêtre : un voile « Déposez ici pour importer »
//!   apparaît pendant le survol ; une liste `.m3u` devient une playlist locale,
//!   un export Spotify part à l'import, des fichiers audio vont dans la file.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use mixtape_core::{ProviderId, TrackRef};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

use crate::shell::{AppShell, Screen};

/// Pistes en cours de glissement (lignes de playlist sélectionnées).
#[derive(Debug, Clone)]
pub struct DraggedTracks {
    /// Partagées : chaque ligne sélectionnée porte la même charge sans la copier.
    pub tracks: std::sync::Arc<[TrackRef]>,
    pub label: SharedString,
}

/// État du glissement, lu par le rendu.
#[derive(Debug, Default)]
pub struct DragState {
    /// Dernier mouvement d'un fichier au-dessus de la fenêtre.
    pub file_over: Option<Instant>,
    /// Nombre de pistes glissées (pour « Relâcher pour ajouter N titres »).
    pub count: usize,
}

/// Piste d'une ligne de liste `.m3u` : lien Spotify ou YouTube (Music).
fn track_from_line(line: &str) -> Option<TrackRef> {
    if let Some(id) = mixtape_provider_spotify::public::track_id(line) {
        return Some(TrackRef::new(ProviderId::Spotify, id));
    }
    let l = line.trim();
    if l.contains("youtube.com/watch") || l.contains("music.youtube.com/watch") {
        let id = l.split("v=").nth(1)?.split(['&', '#']).next()?.to_owned();
        return (!id.is_empty()).then(|| TrackRef::new(ProviderId::YtMusic, id));
    }
    if let Some(rest) = l.strip_prefix("https://youtu.be/") {
        let id = rest.split(['?', '&', '#']).next()?.to_owned();
        return (!id.is_empty()).then(|| TrackRef::new(ProviderId::YtMusic, id));
    }
    None
}

/// Lit une liste `.m3u` : pistes de services d'un côté, fichiers locaux de l'autre.
/// Les lignes `#EXTINF:durée,Artiste - Titre` donnent les métadonnées.
pub fn parse_m3u(
    text: &str,
    base: &std::path::Path,
) -> (Vec<TrackRef>, Vec<PathBuf>) {
    let mut tracks = Vec::new();
    let mut files = Vec::new();
    let mut info: Option<(Option<u32>, Option<String>, Option<String>)> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let (dur, name) = rest.split_once(',').unwrap_or((rest, ""));
            let secs = dur.trim().parse::<i64>().ok().filter(|s| *s > 0).map(|s| s as u32 * 1000);
            let (artist, title) = match name.split_once(" - ") {
                Some((a, t)) => (Some(a.trim().to_owned()), Some(t.trim().to_owned())),
                None => (None, Some(name.trim().to_owned()).filter(|n| !n.is_empty())),
            };
            info = Some((secs, artist, title));
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if let Some(mut t) = track_from_line(line) {
            if let Some((d, a, ti)) = info.take() {
                t.duration_ms = d;
                t.artist = a;
                t.title = ti;
            }
            tracks.push(t);
        } else {
            let p = PathBuf::from(line);
            files.push(if p.is_absolute() { p } else { base.join(p) });
            info = None;
        }
    }
    (tracks, files)
}

impl AppShell {
    /// Une liste `.m3u` déposée : playlist locale pour les liens, file pour les fichiers.
    pub(in crate::shell) fn import_m3u(
        &mut self,
        paths: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let mut local = Vec::new();
        for path in paths {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let base = path.parent().map(PathBuf::from).unwrap_or_default();
            let (tracks, files) = parse_m3u(&text, &base);
            local.extend(files);
            if tracks.is_empty() {
                continue;
            }
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| t!("import-untitled"));
            if let Some(service) = self.sharing.service_handle() {
                let items: Vec<(TrackRef, Option<String>)> =
                    tracks.into_iter().map(|t| (t, None)).collect();
                match service.node().create_imported(&name, "m3u", &items) {
                    Ok(id) => {
                        self.refresh_sharing();
                        self.navigate(Screen::Shared(id), cx);
                    }
                    Err(e) => self.playback_error = Some(e.to_string()),
                }
            }
        }
        if !local.is_empty() {
            self.add_paths(local, cx);
        }
    }

    /// Voile de dépôt de fichier, pendant le survol.
    pub(in crate::shell) fn drop_overlay(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let at = self.drag.file_over?;
        if at.elapsed() > Duration::from_millis(500) || !cx.has_active_drag() {
            return None;
        }
        let c = cx.theme().colors.clone();
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(c.surface.alpha(0.72))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(40.0))
                        .py(px(32.0))
                        .rounded(px(18.0))
                        .border_2()
                        .border_dashed()
                        .border_color(c.accent.hsla())
                        .bg(c.surface_raised.alpha(0.9))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::BOLD)
                                .child(t!("drop-title")),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!("drop-body")),
                        ),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    // Pas de « use super::* » : il importerait l'attribut  de GPUI.
    use super::parse_m3u;
    use mixtape_core::ProviderId;

    #[test]
    fn reads_m3u_links_and_files() {
        let text = "#EXTM3U\n#EXTINF:192,Clair - Septembre\nhttps://open.spotify.com/track/69kOkLUCkxIZYexIgSG8rq\nhttps://music.youtube.com/watch?v=abc123&list=x\nchanson.mp3\n";
        let (tracks, files) = parse_m3u(text, std::path::Path::new("/musique"));
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].provider, ProviderId::Spotify);
        assert_eq!(tracks[0].title.as_deref(), Some("Septembre"));
        assert_eq!(tracks[0].duration_ms, Some(192_000));
        assert_eq!(tracks[1].id, "abc123");
        assert_eq!(files, [std::path::Path::new("/musique").join("chanson.mp3")]);
    }
}
