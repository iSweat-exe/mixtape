//! Atelier des composants (`mixtape --atelier`) : chaque composant dans tous ses
//! états, sur le thème et dans la langue choisis. Outil de développement, en
//! français, comme l'artboard « Atelier des composants » de la maquette.

use mixtape_core::ProviderId;
use mixtape_theme::{Color, Theme, ThemeChoice};
use mixtape_ui::chrome::TitleBar;
use mixtape_ui::components::*;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::Pseudo;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use crate::demo;

pub struct Atelier {
    pub(crate) gallery: crate::atelier_gallery::GalleryState,
    seek: f32,
    volume: f32,
    switches: [bool; 3],
    _subscriptions: Vec<Subscription>,
}

impl Atelier {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            let appearance = mixtape_ui::theme::appearance_of(window.appearance());
            mixtape_ui::theme::set_appearance(appearance, cx);
        });
        let mut subscriptions = vec![appearance];
        subscriptions.extend(mixtape_ui::observe_design(cx));
        Self {
            gallery: crate::atelier_gallery::GalleryState::new(window, cx),
            seek: 0.45,
            volume: 0.7,
            switches: [true, false, true],
            _subscriptions: subscriptions,
        }
    }
}

pub(crate) fn section(theme: &Theme, title: &str, note: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .pb(px(28.0))
        .border_b_1()
        .border_color(theme.colors.text_primary.alpha(0.07))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.colors.text_secondary.hsla())
                        .child(note.to_owned()),
                ),
        )
}

fn caption(theme: &Theme, text: &str) -> Div {
    div()
        .text_size(px(11.0))
        .text_color(theme.colors.text_secondary.hsla())
        .child(text.to_owned())
}

fn row() -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(12.0))
}

fn labelled(theme: &Theme, label: &str, el: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(el)
        .child(caption(theme, label))
}

impl Atelier {
    fn controls(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let manager = mixtape_ui::theme::manager(cx);
        let choice = manager.choice().clone();
        let themes: Vec<(String, String)> = manager
            .registry()
            .list()
            .map(|t| (t.id.to_owned(), t.name.to_owned()))
            .collect();
        let current = mixtape_i18n::current();
        let pseudo = current.pseudo() != Pseudo::Off;
        let pick = |selected: bool| {
            if selected {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            }
        };

        let mut theme_row = row().child(
            Button::new("t-system")
                .label("Suivre le système")
                .size(ButtonSize::Small)
                .variant(pick(choice == ThemeChoice::default()))
                .on_click(|_, _, cx| mixtape_ui::theme::set_choice(ThemeChoice::default(), cx)),
        );
        for (id, name) in themes {
            theme_row = theme_row.child(
                Button::new(SharedString::from(format!("t-{id}")))
                    .label(name)
                    .size(ButtonSize::Small)
                    .variant(pick(choice == ThemeChoice::Fixed(id.clone())))
                    .on_click(move |_, _, cx| {
                        mixtape_ui::theme::set_choice(ThemeChoice::Fixed(id.clone()), cx)
                    }),
            );
        }
        let mut lang_row = row();
        for lang in mixtape_i18n::available_languages() {
            let selected = current.languages().first() == Some(&lang);
            lang_row = lang_row.child(
                Button::new(SharedString::from(format!("l-{lang}")))
                    .label(mixtape_i18n::language_name(&lang))
                    .size(ButtonSize::Small)
                    .variant(pick(selected))
                    .on_click(move |_, _, cx| {
                        mixtape_ui::i18n::set_languages(std::slice::from_ref(&lang), cx)
                    }),
            );
        }
        lang_row = lang_row.child(
            Button::new("pseudo")
                .label("Pseudo-localisation")
                .size(ButtonSize::Small)
                .variant(if pseudo {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                })
                .on_click(move |_, _, cx| {
                    mixtape_ui::i18n::set_pseudo(
                        if pseudo {
                            Pseudo::Off
                        } else {
                            Pseudo::Elongated
                        },
                        cx,
                    )
                }),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(div().text_size(px(28.0)).font_weight(FontWeight::BOLD).child("Atelier des composants"))
            .child(caption(theme, "Chaque composant du crate ui, dans tous ses états. Thème et langue s’appliquent à chaud."))
            .child(theme_row)
            .child(lang_row)
    }

    fn colors(theme: &Theme) -> impl IntoElement {
        let c = &theme.colors;
        let list = [
            ("surface", c.surface),
            ("surface_raised", c.surface_raised),
            ("text_primary", c.text_primary),
            ("text_secondary", c.text_secondary),
            ("accent", c.accent),
            ("on_accent", c.on_accent),
            ("border", c.border),
            ("focus_ring", c.focus_ring),
            ("success", c.success),
            ("warning", c.warning),
            ("danger", c.danger),
            ("info", c.info),
            ("now_playing", c.now_playing),
        ];
        section(theme, "Couleurs", "jetons [colors] du thème courant").child(row().children(
            list.into_iter().map(|(name, color)| {
                div()
                    .w(px(120.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .h(px(40.0))
                            .rounded(px(theme.shape.radius_sm))
                            .bg(color.hsla())
                            .border_1()
                            .border_color(c.text_primary.alpha(0.08)),
                    )
                    .child(div().text_size(px(12.0)).child(name))
                    .child(
                        div()
                            .font_family(theme.typography.font_mono.clone())
                            .text_size(px(11.0))
                            .text_color(c.text_secondary.hsla())
                            .child(color.to_string()),
                    )
            }),
        ))
    }

    fn typography(theme: &Theme) -> impl IntoElement {
        let t = &theme.typography;
        section(theme, "Typographie", "Inter et JetBrains Mono").child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(t.size_xl))
                        .font_weight(FontWeight::BOLD)
                        .child("size_xl 28 · Bonsoir, iSweat"),
                )
                .child(
                    div()
                        .text_size(px(t.size_lg))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("size_lg 18 · Ajouté par vos amis"),
                )
                .child(
                    div()
                        .text_size(px(t.size_md))
                        .child("size_md 14 · Lumière de verre — Les Quais Bleus"),
                )
                .child(
                    div()
                        .text_size(px(t.size_sm))
                        .text_color(theme.colors.text_secondary.hsla())
                        .child("size_sm 12 · 38 pistes · avec Inès, Malo, Jade"),
                )
                .child(
                    div()
                        .font_family(t.font_mono.clone())
                        .text_size(px(12.0))
                        .child("mono 12 · 3:44 · 1 234,5 · #F0A23B"),
                ),
        )
    }

    fn icons(theme: &Theme) -> impl IntoElement {
        section(
            theme,
            "Icônes",
            "grille 24 px, trait 1,8, teintes par la couleur du texte",
        )
        .child(row().children(IconName::ALL.iter().map(|icon| {
            div()
                .w(px(84.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .bg(theme.colors.text_primary.alpha(0.03))
                .child(Icon::new(*icon).size(px(20.0)))
                .child(caption(theme, &format!("{icon:?}")))
        })))
    }

    fn buttons(theme: &Theme) -> impl IntoElement {
        let states = [
            (ForcedState::Rest, "Repos"),
            (ForcedState::Hover, "Survol"),
            (ForcedState::Pressed, "Pressé"),
            (ForcedState::Focus, "Focus"),
            (ForcedState::Disabled, "Désactivé"),
            (ForcedState::Loading, "Chargement"),
        ];
        let variants = [
            (ButtonVariant::Primary, "Principal"),
            (ButtonVariant::Secondary, "Secondaire"),
            (ButtonVariant::Ghost, "Discret"),
            (ButtonVariant::Danger, "Danger"),
        ];
        let mut matrix = div().flex().flex_col().gap(px(12.0));
        for (vi, (variant, vname)) in variants.into_iter().enumerate() {
            let mut r = row().child(div().w(px(90.0)).child(caption(theme, vname)));
            for (si, (state, _)) in states.into_iter().enumerate() {
                r = r.child(
                    Button::new(("bm", vi * 10 + si))
                        .label("Enregistrer")
                        .icon(IconName::Check)
                        .variant(variant)
                        .forced(state),
                );
            }
            matrix = matrix.child(r);
        }
        let mut header = row().child(div().w(px(90.0)));
        for (_, name) in states {
            header = header.child(div().w(px(130.0)).child(caption(theme, name)));
        }
        section(theme, "Bouton", "4 variantes × 6 états · 32 / 40 / 48 px · rayon 6 / 8 / 10")
            .child(header)
            .child(matrix)
            .child(
                row()
                    .child(Button::new("bs").label("Petit").size(ButtonSize::Small))
                    .child(Button::new("bmd").label("Moyen"))
                    .child(Button::new("bl").label("Grand").size(ButtonSize::Large))
                    .child(Button::new("bi-end").label("Suivant").icon(IconName::Next).icon_position(IconPosition::End).variant(ButtonVariant::Secondary))
                    .child(Button::new("bi-only").icon(IconName::Plus).variant(ButtonVariant::Secondary))
                    .child(div().w(px(260.0)).child(Button::new("bfull").label("Pleine largeur").full_width().variant(ButtonVariant::Secondary))),
            )
            .child(caption(theme, "Survolez, cliquez et utilisez Tab puis Entrée sur la dernière ligne : ce sont de vrais boutons."))
    }

    fn icon_buttons(theme: &Theme) -> impl IntoElement {
        section(
            theme,
            "Bouton icône",
            "36 / 40 / 44 px, info-bulle obligatoire",
        )
        .child(
            row()
                .child(labelled(
                    theme,
                    "Repos",
                    IconButton::new("ib1", IconName::Shuffle, "Aléatoire"),
                ))
                .child(labelled(
                    theme,
                    "Activé",
                    IconButton::new("ib2", IconName::Repeat, "Répéter").active(true),
                ))
                .child(labelled(
                    theme,
                    "40 px",
                    IconButton::new("ib3", IconName::Next, "Suivante")
                        .size(px(40.0), px(20.0))
                        .color(theme.colors.text_primary.hsla()),
                ))
                .child(labelled(
                    theme,
                    "Rond",
                    IconButton::new("ib4", IconName::Heart, "J’aime").round(),
                )),
        )
    }

    fn sliders(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        section(
            theme,
            "Curseur",
            "piste 4 px → 6 px au survol · poignée 12 → 16 px · flèches ±5 %, Maj ±15 %",
        )
        .child(labelled(
            theme,
            &format!("Lecture, tampon 70 % · {:.0} %", self.seek * 100.0),
            div().w(px(420.0)).child(
                Slider::new("lab-seek", self.seek)
                    .buffered(0.7)
                    .emphasized(true)
                    .on_change(cx.listener(|this, v: &f32, _, cx| {
                        this.seek = *v;
                        cx.notify();
                    })),
            ),
        ))
        .child(labelled(
            theme,
            &format!("Volume · {:.0} %", self.volume * 100.0),
            div()
                .w(px(160.0))
                .child(Slider::new("lab-vol", self.volume).on_change(cx.listener(
                    |this, v: &f32, _, cx| {
                        this.volume = *v;
                        cx.notify();
                    },
                ))),
        ))
    }

    fn switches(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let sizes = [
            (SwitchSize::Small, "S"),
            (SwitchSize::Medium, "M"),
            (SwitchSize::Large, "L"),
        ];
        let mut r = row().gap(px(32.0));
        for (i, (size, name)) in sizes.into_iter().enumerate() {
            r = r.child(
                div().w(px(260.0)).child(
                    Switch::new(("sw", i), self.switches[i])
                        .size(size)
                        .label(format!("Taille {name}"))
                        .description("La ligne entière est cliquable")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.switches[i] = !this.switches[i];
                            cx.notify();
                        })),
                ),
            );
        }
        section(
            theme,
            "Interrupteur",
            "S / M / L · contour en position désactivée pour 3:1",
        )
        .child(r)
        .child(
            div().w(px(260.0)).child(
                Switch::new("sw-off", false)
                    .label("Désactivé")
                    .disabled(true),
            ),
        )
    }

    fn badges(theme: &Theme) -> impl IntoElement {
        let tones = [
            (Tone::Neutral, "Neutre"),
            (Tone::Accent, "Accent"),
            (Tone::Success, "Succès"),
            (Tone::Warning, "Alerte"),
            (Tone::Danger, "Danger"),
            (Tone::Info, "Info"),
        ];
        let sizes = [BadgeSize::Small, BadgeSize::Medium, BadgeSize::Large];
        let mut col = div().flex().flex_col().gap(px(10.0));
        for size in sizes {
            col = col.child(
                row().children(
                    tones
                        .iter()
                        .map(|(tone, name)| Badge::new(*name).tone(*tone).size(size)),
                ),
            );
        }
        section(
            theme,
            "Badge",
            "6 tons × 3 tailles · le texte reste lisible sur les deux thèmes",
        )
        .child(col)
        .child(
            row()
                .child(
                    Badge::new("3 pairs en ligne · à jour")
                        .tone(Tone::Success)
                        .dot(),
                )
                .child(Badge::new("Éditeur").icon(IconName::Star))
                .child(Badge::new("Hors ligne").tone(Tone::Warning).dot()),
        )
    }

    fn people(theme: &Theme) -> impl IntoElement {
        let friends = demo::friends();
        let many: Vec<Peer> = friends
            .iter()
            .cloned()
            .chain(friends.iter().cloned())
            .collect();
        section(
            theme,
            "Avatar et pile de présence",
            "chevauchement 30 % · pastille en ligne / hors ligne",
        )
        .child(
            row()
                .gap(px(24.0))
                .children(
                    friends
                        .iter()
                        .cloned()
                        .map(|p| Avatar::new(p).size(AvatarSize::Large)),
                )
                .child(labelled(
                    theme,
                    "2 amis",
                    PresenceStack::new(friends[..2].to_vec()),
                ))
                .child(labelled(
                    theme,
                    "8 amis, 3 visibles",
                    PresenceStack::new(many).size(AvatarSize::Medium),
                )),
        )
    }

    fn track_rows(theme: &Theme) -> impl IntoElement {
        let states = [
            (TrackState::Rest, "Repos"),
            (TrackState::Hover, "Survol"),
            (TrackState::Selected, "Sélectionné"),
            (TrackState::Playing, "Lecture"),
            (TrackState::Unavailable, "Indisponible"),
        ];
        let tracks = demo::tracks();
        let friends = demo::friends();
        let mut col = div().flex().flex_col().gap(px(4.0)).max_w(px(820.0));
        for (i, (state, name)) in states.into_iter().enumerate() {
            let t = &tracks[i % tracks.len()];
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(div().w(px(90.0)).child(caption(theme, name)))
                    .child(
                        div().flex_1().min_w_0().child(
                            TrackRow::new(("tr", i), i, t.title, t.artist)
                                .provider(t.provider)
                                .duration_ms(t.duration_ms)
                                .cover(t.monogram, t.color)
                                .peers(friends[..(i % 4)].to_vec())
                                .state(state),
                        ),
                    ),
            );
        }
        col = col.child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(div().w(px(90.0)).child(caption(theme, "Titre très long")))
                .child(div().flex_1().min_w_0().child(
                    TrackRow::new("tr-long", 41, "Un titre de chanson beaucoup trop long pour tenir sur une seule ligne, même en grand écran", "Orchestre philharmonique de la Côte d’Opale et ses invités")
                        .provider(ProviderId::SoundCloud)
                        .duration_ms(3_723_000)
                        .cover("OP", Color::rgb(0xC9, 0xA2, 0x7E)),
                )),
        );
        section(
            theme,
            "Ligne de titre",
            "56 px · colonnes 28 · 40 · 1fr · auto · 56 · égaliseur sur la piste en cours",
        )
        .child(col)
    }

    fn feedback(theme: &Theme) -> impl IntoElement {
        section(theme, "Bandeau, toast et état vide", "tons sémantiques")
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .max_w(px(640.0))
                    .child(
                        Banner::new(Tone::Info, "Synchronisation en cours")
                            .description("3 modifications de Malo arrivent depuis un relais."),
                    )
                    .child(
                        Banner::new(Tone::Warning, "Spotify n’est pas connecté")
                            .description("Les pistes Spotify passeront par YouTube Music.")
                            .action(Button::new("bn-act").label("Connecter")),
                    )
                    .child(Banner::new(Tone::Danger, "Lecture impossible").description(
                        "YouTube a changé ses protections. Une mise à jour est nécessaire.",
                    )),
            )
            .child(
                row()
                    .items_start()
                    .child(
                        Toast::new(Tone::Success, "Ajouté à la playlist")
                            .body("Léa l’a aussi dans sa bibliothèque.")
                            .remaining(0.6),
                    )
                    .child(
                        Toast::new(Tone::Danger, "Invitation expirée")
                            .body("Demandez un nouveau lien à Inès.")
                            .remaining(0.2),
                    ),
            )
            .child(
                row()
                    .items_start()
                    .child(
                        EmptyState::new(IconName::Queue, "File d’attente vide")
                            .body("Lancez une playlist ou ajoutez des titres depuis la recherche.")
                            .action(
                                Button::new("es-act")
                                    .label("Rechercher")
                                    .icon(IconName::Search),
                            ),
                    )
                    .child(
                        EmptyState::new(IconName::Warning, "Aucun pair en ligne")
                            .tone(Tone::Warning)
                            .body("Vos modifications seront envoyées dès qu’un ami se connecte."),
                    ),
            )
    }

    fn misc(theme: &Theme) -> impl IntoElement {
        section(
            theme,
            "Logo, pochettes et égaliseur",
            "l’égaliseur est la seule boucle autorisée",
        )
        .child(
            row()
                .gap(px(24.0))
                .child(Logo::new().wordmark("mixtape"))
                .child(Logo::new().size(44.0))
                .child(Cover::new("RD", Color::rgb(0xF0, 0xA2, 0x3B)).size(px(52.0)))
                .child(
                    Cover::new("SI", Color::rgb(0xE7, 0x7B, 0x6B))
                        .size(px(120.0))
                        .radius(px(12.0)),
                )
                .child(labelled(theme, "Égaliseur", Equalizer::new("lab-eq"))),
        )
    }
}

impl Render for Atelier {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        mixtape_ui::keyboard_navigation(div())
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme.colors.surface.hsla())
            .text_color(theme.colors.text_primary.hsla())
            .font_family(theme.typography.font_ui.clone())
            .text_size(px(theme.typography.size_md))
            .child(Ambient::new())
            .child(TitleBar::new())
            .child(
                div()
                    .id("atelier")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(32.0))
                    .pb(px(48.0))
                    .flex()
                    .flex_col()
                    .gap(px(28.0))
                    .child(self.controls(&theme, cx))
                    .child(Self::colors(&theme))
                    .child(Self::typography(&theme))
                    .child(Self::icons(&theme))
                    .child(Self::buttons(&theme))
                    .child(Self::icon_buttons(&theme))
                    .child(self.sliders(&theme, cx))
                    .child(self.switches(&theme, cx))
                    .child(Self::badges(&theme))
                    .child(Self::people(&theme))
                    .child(Self::track_rows(&theme))
                    .child(Self::feedback(&theme))
                    .child(Self::misc(&theme))
                    .child(self.menus_gallery(&theme, cx))
                    .child(self.dialogs_gallery(&theme, cx))
                    .child(self.full_player_preview(&theme, cx)),
            )
    }
}
