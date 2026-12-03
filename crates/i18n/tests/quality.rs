//! Qualité des fichiers de traduction livrés : syntaxe, parité des clés et des
//! variables avec l'anglais, typographie française.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::ast::{
    CallArguments, Entry, Expression, InlineExpression, Pattern, PatternElement,
};
use fluent_syntax::parser;
use mixtape_i18n::embedded_sources;

/// Pour chaque message (et attribut `message.attr`), les variables utilisées.
type Signature = BTreeMap<String, BTreeSet<String>>;

fn signature(
    lang: &str,
    source: &str,
) -> (Signature, Vec<String>) {
    let resource = match parser::parse(source) {
        Ok(r) => r,
        Err((_, errors)) => panic!("{lang} : erreurs de syntaxe Fluent : {errors:?}"),
    };
    let mut sig = Signature::new();
    let mut texts = Vec::new();
    for entry in &resource.body {
        match entry {
            Entry::Message(m) => {
                if let Some(value) = &m.value {
                    let vars = sig.entry(m.id.name.to_owned()).or_default();
                    walk_pattern(value, vars, &mut texts);
                }
                for attr in &m.attributes {
                    let key = format!("{}.{}", m.id.name, attr.id.name);
                    walk_pattern(&attr.value, sig.entry(key).or_default(), &mut texts);
                }
            }
            Entry::Junk { content } => panic!("{lang} : entrée illisible : {content:?}"),
            _ => {}
        }
    }
    (sig, texts)
}

fn walk_pattern(
    p: &Pattern<&str>,
    vars: &mut BTreeSet<String>,
    texts: &mut Vec<String>,
) {
    for element in &p.elements {
        match element {
            PatternElement::TextElement { value } => texts.push((*value).to_owned()),
            PatternElement::Placeable { expression } => walk_expression(expression, vars, texts),
        }
    }
}

fn walk_expression(
    e: &Expression<&str>,
    vars: &mut BTreeSet<String>,
    texts: &mut Vec<String>,
) {
    match e {
        Expression::Select { selector, variants } => {
            walk_inline(selector, vars, texts);
            for v in variants {
                walk_pattern(&v.value, vars, texts);
            }
        }
        Expression::Inline(inline) => walk_inline(inline, vars, texts),
    }
}

fn walk_inline(
    e: &InlineExpression<&str>,
    vars: &mut BTreeSet<String>,
    texts: &mut Vec<String>,
) {
    let mut walk_args = |args: &CallArguments<&str>, vars: &mut BTreeSet<String>| {
        for a in &args.positional {
            walk_inline(a, vars, texts);
        }
        for a in &args.named {
            walk_inline(&a.value, vars, texts);
        }
    };
    match e {
        InlineExpression::VariableReference { id } => {
            vars.insert(id.name.to_owned());
        }
        InlineExpression::FunctionReference { arguments, .. } => walk_args(arguments, vars),
        InlineExpression::TermReference { arguments: Some(arguments), .. } => {
            walk_args(arguments, vars);
        }
        InlineExpression::Placeable { expression } => walk_expression(expression, vars, texts),
        _ => {}
    }
}

fn reference() -> Signature {
    let (_, en) = embedded_sources().iter().find(|(l, _)| *l == "en").expect("en livré");
    signature("en", en).0
}

#[test]
fn all_languages_match_english_keys_and_variables() {
    let reference = reference();
    assert!(!reference.is_empty());
    for (lang, source) in embedded_sources() {
        let (sig, _) = signature(lang, source);
        let missing: Vec<_> = reference.keys().filter(|k| !sig.contains_key(*k)).collect();
        let extra: Vec<_> = sig.keys().filter(|k| !reference.contains_key(*k)).collect();
        assert!(missing.is_empty(), "{lang} : clés manquantes {missing:?}");
        assert!(extra.is_empty(), "{lang} : clés absentes de l'anglais {extra:?}");
        for (key, vars) in &reference {
            assert_eq!(&sig[key], vars, "{lang} : variables différentes pour {key}");
        }
    }
}

#[test]
fn french_typography() {
    for (lang, source) in embedded_sources().iter().filter(|(l, _)| l.starts_with("fr")) {
        let (_, texts) = signature(lang, source);
        for text in texts {
            let chars: Vec<char> = text.chars().collect();
            for (i, c) in chars.iter().enumerate() {
                let before = i.checked_sub(1).map(|j| chars[j]);
                let after = chars.get(i + 1);
                let bad = match c {
                    ':' | ';' | '!' | '?' | '»' => before == Some(' '),
                    '«' => after == Some(&' '),
                    '"' => true,
                    _ => false,
                };
                assert!(
                    !bad,
                    "{lang} : {text:?} — espace insécable (U+00A0) attendue autour de « {c} », \
                     et guillemets « » au lieu de \""
                );
            }
        }
    }
}
