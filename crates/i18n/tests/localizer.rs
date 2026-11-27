//! Comportement du localiseur : pluriels, négociation, repli, pseudo-localisation.

use mixtape_i18n::*;

fn lang(s: &str) -> LanguageIdentifier {
    s.parse().unwrap()
}

fn tracks(l: &Localizer, count: i64) -> String {
    let mut args = FluentArgs::new();
    args.set("count", count);
    l.format("playlist-tracks", Some(&args))
}

#[test]
fn plurals_follow_each_language() {
    let fr = Localizer::new(&[lang("fr-FR")], Pseudo::Off);
    assert_eq!(tracks(&fr, 0), "0 piste", "en français, 0 est au singulier");
    assert_eq!(tracks(&fr, 1), "1 piste");
    assert_eq!(tracks(&fr, 2), "2 pistes");

    let en = Localizer::new(&[lang("en")], Pseudo::Off);
    assert_eq!(tracks(&en, 0), "0 tracks", "en anglais, 0 est au pluriel");
    assert_eq!(tracks(&en, 1), "1 track");
}

#[test]
fn negotiation_and_fallback_chain() {
    let ids = |l: &Localizer| {
        l.languages()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };

    // fr-CA n'est pas livré : on retient fr-FR, puis l'anglais.
    assert_eq!(
        ids(&Localizer::new(&[lang("fr-CA")], Pseudo::Off)),
        ["fr-FR", "en"]
    );
    assert_eq!(
        ids(&Localizer::new(&[lang("fr")], Pseudo::Off)),
        ["fr-FR", "en"]
    );
    assert_eq!(ids(&Localizer::new(&[lang("de-DE")], Pseudo::Off)), ["en"]);
    assert_eq!(ids(&Localizer::new(&[], Pseudo::Off)), ["en"]);
    assert_eq!(
        ids(&Localizer::new(
            &[lang("de"), lang("en-GB"), lang("fr")],
            Pseudo::Off
        )),
        ["en", "fr-FR"],
        "l'ordre de préférence de l'utilisateur est respecté"
    );
}

#[test]
fn missing_key_falls_back_to_english_never_raw_key() {
    let sources = [
        ("en", "hello = Hello\nonly-en = Only in English\n"),
        ("fr-FR", "hello = Bonjour\n"),
    ];
    let l = Localizer::from_sources(&sources, &[lang("fr-FR")], Pseudo::Off).unwrap();
    assert_eq!(l.format("hello", None), "Bonjour");
    assert_eq!(l.format("only-en", None), "Only in English");
    assert!(l.has("only-en"));
    assert!(!l.has("absent"));
    assert_eq!(
        l.format("absent", None),
        "absent",
        "dernier recours : la clé"
    );
}

#[test]
fn invalid_sources_are_reported() {
    let bad = [("en", "ceci n'est = pas { valide\n")];
    assert!(matches!(
        Localizer::from_sources(&bad, &[], Pseudo::Off),
        Err(I18nError::Resource { .. })
    ));
    let bad_lang = [("pas une langue!", "a = b\n")];
    assert!(matches!(
        Localizer::from_sources(&bad_lang, &[], Pseudo::Off),
        Err(I18nError::InvalidLanguage(_))
    ));
}

#[test]
fn variables_are_substituted() {
    let fr = Localizer::new(&[lang("fr-FR")], Pseudo::Off);
    let mut args = FluentArgs::new();
    args.set("friend", "Alex");
    args.set("playlist", "Été 2026");
    assert_eq!(
        fr.format("share-invite", Some(&args)),
        "Alex vous a invité à «\u{a0}Été 2026\u{a0}»"
    );
}

#[test]
fn pseudo_localization_changes_text_but_not_variables() {
    let pseudo = Localizer::new(&[lang("en")], Pseudo::Elongated);
    let text = tracks(&pseudo, 3);
    assert_ne!(text, "3 tracks");
    assert!(
        text.starts_with('3'),
        "les variables ne sont pas transformées : {text}"
    );
    assert!(
        text.chars().count() > "3 tracks".chars().count(),
        "texte allongé : {text}"
    );
}

#[test]
fn language_names_and_list() {
    assert_eq!(language_name(&lang("fr-FR")), "Français");
    assert_eq!(language_name(&lang("en")), "English");
    let available: Vec<_> = available_languages()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(available, ["en", "fr-FR"]);
}

/// Seul test qui touche l'état global, pour éviter les interférences entre tests parallèles.
#[test]
fn global_state_and_macro() {
    set_languages(&[lang("fr-FR")]);
    assert_eq!(t!("playlist-tracks", count = 1), "1 piste");
    assert_eq!(t!("language-name"), "Français");

    set_pseudo(Pseudo::Elongated);
    assert_eq!(
        current().languages()[0],
        lang("fr-FR"),
        "la langue est conservée"
    );
    assert_ne!(t!("language-name"), "Français");

    set_pseudo(Pseudo::Off);
    set_languages(&[lang("en")]);
    assert_eq!(
        t!("share-invite", friend = "Sam", playlist = "Mix"),
        "Sam invited you to “Mix”"
    );
}
