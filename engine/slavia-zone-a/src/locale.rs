// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Player-facing text by stable key (ADR-0011). Engine-neutral like
//! `session`, `save` and `prefs`, so the headless build proves every table
//! is complete and every glyph is in the font before anything is drawn.
//!
//! Two kinds of string, one key space:
//!
//! * **Interface chrome** (menus, captions, the journal's words for a core
//!   fact) is authored in `locales/en-GB.toml`; other languages' tables map
//!   the same keys.
//! * **Content** the SGS authors (beat titles and text, the girls' names)
//!   stays in the SGS, and its key is derived from the id:
//!   `beat.<id>.title`, `beat.<id>.text`, `character.<id>.name`. The source
//!   table gets those entries from the spec at load; every other table must
//!   hold them explicitly.
//!
//! The rules core never sees a table (ADR-0002: L2 is locale-blind). A
//! lookup that fails falls back to the source language and then to the key
//! itself in brackets, so a hole is visible on screen rather than silent;
//! the tests below make sure no shipped language has one.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// A language the build ships. The serde names are BCP 47 tags, as stored
/// in the player's settings file; a tag this build does not know reads as
/// the source language rather than failing the whole settings file (serde
/// wants that catch-all on the last variant, hence the order).
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Lang {
    #[serde(rename = "uk")]
    Uk,
    #[serde(rename = "bg")]
    Bg,
    #[default]
    #[serde(rename = "en-GB", other)]
    EnGb,
}

impl Lang {
    /// Every shipped language, in the order the settings cycle through.
    pub const ALL: [Lang; 3] = [Lang::EnGb, Lang::Uk, Lang::Bg];
    /// The language the keys are authored against.
    pub const SOURCE: Lang = Lang::EnGb;

    pub fn tag(self) -> &'static str {
        match self {
            Lang::EnGb => "en-GB",
            Lang::Uk => "uk",
            Lang::Bg => "bg",
        }
    }

    pub fn next(self) -> Lang {
        let i = Lang::ALL.iter().position(|l| *l == self).unwrap_or(0);
        Lang::ALL[(i + 1) % Lang::ALL.len()]
    }

    fn table(self) -> &'static str {
        match self {
            Lang::EnGb => include_str!("../locales/en-GB.toml"),
            Lang::Uk => include_str!("../locales/uk.toml"),
            Lang::Bg => include_str!("../locales/bg.toml"),
        }
    }

    /// CLDR plural category for a count. English and Bulgarian have one and
    /// other; Ukrainian has one, few and many.
    pub fn plural(self, n: usize) -> Plural {
        match self {
            Lang::Uk => {
                let (m10, m100) = (n % 10, n % 100);
                if m10 == 1 && m100 != 11 {
                    Plural::One
                } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                    Plural::Few
                } else {
                    Plural::Many
                }
            }
            Lang::EnGb | Lang::Bg => {
                if n == 1 {
                    Plural::One
                } else {
                    Plural::Many
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plural {
    One,
    Few,
    Many,
}

impl Plural {
    fn suffix(self) -> &'static str {
        match self {
            Plural::One => "one",
            Plural::Few => "few",
            Plural::Many => "many",
        }
    }
}

/// How far a table can be trusted. The game shows `locale.draft` beside
/// the title while a provisional table is active: a draft is never passed
/// off as a translation.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Source,
    Provisional,
    Reviewed,
}

#[derive(Deserialize)]
struct Meta {
    tag: String,
    name: String,
    status: Status,
}

#[derive(Deserialize)]
struct Table {
    meta: Meta,
    strings: BTreeMap<String, String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LocaleError {
    /// The embedded table does not parse, or its `meta.tag` is not the tag
    /// it was loaded as.
    Malformed(String),
}

impl fmt::Display for LocaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LocaleError::Malformed(why) => write!(f, "locale table is malformed: {why}"),
        }
    }
}

/// One language's strings, with the source language behind it.
#[derive(Clone, Debug)]
pub struct Locale {
    lang: Lang,
    name: String,
    status: Status,
    strings: BTreeMap<String, String>,
    source: BTreeMap<String, String>,
}

fn parse(lang: Lang) -> Result<Table, LocaleError> {
    let table: Table =
        toml::from_str(lang.table()).map_err(|e| LocaleError::Malformed(e.to_string()))?;
    if table.meta.tag != lang.tag() {
        return Err(LocaleError::Malformed(format!(
            "table for {} says it is {}",
            lang.tag(),
            table.meta.tag
        )));
    }
    Ok(table)
}

/// The content keys the SGS implies, with their source-language text.
fn content_from_spec() -> BTreeMap<String, String> {
    let spec = slavia_core::zone_a();
    let mut out = BTreeMap::new();
    for c in &spec.characters {
        out.insert(format!("character.{}.name", c.id), c.name.clone());
    }
    for b in &spec.beats {
        out.insert(format!("beat.{}.title", b.id), b.title.clone());
        if let Some(text) = &b.text {
            out.insert(format!("beat.{}.text", b.id), text.clone());
        }
    }
    if let Some(atlas) = &spec.atlas {
        for r in &atlas.regions {
            out.insert(format!("atlas.region.{}", r.id), r.name.clone());
        }
        for p in &atlas.places {
            out.insert(format!("atlas.{}.name", p.id), p.name.clone());
            out.insert(format!("atlas.{}.note", p.id), p.note.clone());
        }
    }
    out
}

impl Locale {
    pub fn load(lang: Lang) -> Result<Locale, LocaleError> {
        let mut source = parse(Lang::SOURCE)?.strings;
        source.extend(content_from_spec());
        let table = if lang == Lang::SOURCE {
            None
        } else {
            Some(parse(lang)?)
        };
        let (name, status, strings) = match table {
            None => ("English (UK)".to_string(), Status::Source, source.clone()),
            Some(t) => (t.meta.name, t.meta.status, t.strings),
        };
        Ok(Locale {
            lang,
            name,
            status,
            strings,
            source,
        })
    }

    /// The source language, which cannot fail to load unless the build is
    /// broken (the table is compiled in and the tests parse it).
    pub fn source() -> Locale {
        Locale::load(Lang::SOURCE).expect("the en-GB table is compiled in and tested")
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// The language's own name for itself.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// The string for a key: this language, else the source language, else
    /// the key in brackets so the hole is seen.
    pub fn text(&self, key: &str) -> String {
        self.strings
            .get(key)
            .or_else(|| self.source.get(key))
            .cloned()
            .unwrap_or_else(|| format!("[{key}]"))
    }

    /// `text` with `{name}` placeholders filled.
    pub fn fill(&self, key: &str, args: &[(&str, &str)]) -> String {
        fill(&self.text(key), args)
    }

    /// A plural-sensitive string: `key.one`, `key.few` or `key.many` by the
    /// language's rule, with `{n}` filled.
    pub fn count(&self, key: &str, n: usize, args: &[(&str, &str)]) -> String {
        let variant = format!("{key}.{}", self.lang.plural(n).suffix());
        let n = n.to_string();
        let mut all: Vec<(&str, &str)> = vec![("n", &n)];
        all.extend_from_slice(args);
        fill(&self.text(&variant), &all)
    }

    /// Keys the source language has that this table lacks. Empty for every
    /// shipped language, by test.
    pub fn missing(&self) -> Vec<&str> {
        self.source
            .keys()
            .filter(|k| !self.strings.contains_key(*k))
            .map(String::as_str)
            .collect()
    }

    /// Keys this table has that the source language does not: stale entries
    /// nobody would notice otherwise.
    pub fn stale(&self) -> Vec<&str> {
        self.strings
            .keys()
            .filter(|k| !self.source.contains_key(*k))
            .map(String::as_str)
            .collect()
    }

    /// Every string in this table, for checks that walk the text itself.
    pub fn strings(&self) -> impl Iterator<Item = (&str, &str)> {
        self.strings.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// Replaces each `{name}` in `template` with its value. Unknown
/// placeholders are left as they are, so a wrong template is visible.
pub fn fill(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shipped_table_parses_and_names_itself() {
        for lang in Lang::ALL {
            let l = Locale::load(lang).unwrap_or_else(|e| panic!("{}: {e}", lang.tag()));
            assert_eq!(l.lang(), lang);
            assert!(!l.name().is_empty());
        }
        assert_eq!(Locale::source().status(), Status::Source);
    }

    #[test]
    fn every_shipped_table_covers_the_source_key_set_exactly() {
        for lang in Lang::ALL {
            let l = Locale::load(lang).unwrap();
            assert!(
                l.missing().is_empty(),
                "{} lacks: {:?}",
                lang.tag(),
                l.missing()
            );
            assert!(
                l.stale().is_empty(),
                "{} has keys the source does not: {:?}",
                lang.tag(),
                l.stale()
            );
        }
    }

    #[test]
    fn content_keys_come_from_the_sgs_and_the_source_reads_the_sgs_text() {
        let l = Locale::source();
        assert_eq!(l.text("beat.shrine.text"), "Two lands, one heart.");
        assert_eq!(l.text("character.anya.name"), "Anya");
        assert_eq!(l.text("beat.overlook.title"), "Overlook");
        let uk = Locale::load(Lang::Uk).unwrap();
        assert_eq!(uk.text("beat.shrine.text"), "Дві землі, одне серце.");
    }

    #[test]
    fn every_place_on_the_atlas_has_its_words_in_every_language() {
        let spec = slavia_core::zone_a();
        let atlas = spec.atlas.expect("zone A has an atlas");
        assert_eq!(
            Locale::source().text("atlas.painted-cloister.name"),
            "The painted cloister"
        );
        for lang in Lang::ALL {
            let l = Locale::load(lang).unwrap();
            let mut keys: Vec<String> = atlas
                .regions
                .iter()
                .map(|r| format!("atlas.region.{}", r.id))
                .collect();
            for p in &atlas.places {
                keys.push(format!("atlas.{}.name", p.id));
                keys.push(format!("atlas.{}.note", p.id));
            }
            for key in keys {
                assert!(
                    !l.text(&key).starts_with('['),
                    "{} has no {key}",
                    lang.tag()
                );
            }
        }
        let uk = Locale::load(Lang::Uk).unwrap();
        assert_eq!(uk.text("atlas.border-path.name"), "Прикордонна стежка");
    }

    #[test]
    fn every_animal_in_the_sgs_has_its_words_in_every_language() {
        let spec = slavia_core::zone_a();
        for lang in Lang::ALL {
            let l = Locale::load(lang).unwrap();
            for a in &spec.animals {
                for part in [
                    "name",
                    "neutral",
                    "stirred",
                    "settled",
                    "disrupted",
                    "unanswering",
                ] {
                    let key = format!("animal.{}.{part}", a.id);
                    assert!(
                        !l.text(&key).starts_with('['),
                        "{} has no {key}",
                        lang.tag()
                    );
                }
                for response in ["stirred", "settled", "unmoved", "unnatural", "disrupted"] {
                    let key = format!("journal.answered.{}.{response}", a.id);
                    assert!(
                        !l.text(&key).starts_with('['),
                        "{} has no {key}",
                        lang.tag()
                    );
                }
            }
        }
    }

    #[test]
    fn a_missing_key_is_visible_not_silent() {
        let l = Locale::source();
        assert_eq!(l.text("no.such.key"), "[no.such.key]");
    }

    #[test]
    fn placeholders_fill_and_unknown_ones_stay_visible() {
        assert_eq!(
            fill("{who}, at {where}", &[("who", "Anya"), ("where", "Shrine")]),
            "Anya, at Shrine"
        );
        assert_eq!(
            fill("{who} and {what}", &[("who", "Anya")]),
            "Anya and {what}"
        );
    }

    #[test]
    fn plural_rules_follow_cldr() {
        use Plural::*;
        assert_eq!(Lang::EnGb.plural(1), One);
        assert_eq!(Lang::EnGb.plural(2), Many);
        assert_eq!(Lang::Bg.plural(1), One);
        assert_eq!(Lang::Bg.plural(5), Many);
        assert_eq!(Lang::Uk.plural(1), One);
        assert_eq!(Lang::Uk.plural(21), One);
        assert_eq!(Lang::Uk.plural(11), Many);
        assert_eq!(Lang::Uk.plural(2), Few);
        assert_eq!(Lang::Uk.plural(4), Few);
        assert_eq!(Lang::Uk.plural(12), Many);
        assert_eq!(Lang::Uk.plural(22), Few);
        assert_eq!(Lang::Uk.plural(5), Many);
        let uk = Locale::load(Lang::Uk).unwrap();
        assert_eq!(
            uk.count("journal.again", 3, &[("line", "Сорока притихла.")]),
            "Сорока притихла. (знову; вже 3 рази)"
        );
        assert_eq!(
            Locale::source().count("journal.again", 2, &[("line", "x")]),
            "x (again; 2 times now)"
        );
    }

    #[test]
    fn an_unknown_language_tag_in_the_settings_reads_as_the_source() {
        #[derive(Deserialize)]
        struct S {
            language: Lang,
        }
        let s: S = toml::from_str("language = \"be\"\n").unwrap();
        assert_eq!(s.language, Lang::EnGb);
        let s: S = toml::from_str("language = \"bg\"\n").unwrap();
        assert_eq!(s.language, Lang::Bg);
    }

    #[test]
    fn languages_cycle_through_every_shipped_one() {
        let mut seen = vec![Lang::SOURCE];
        let mut l = Lang::SOURCE.next();
        while l != Lang::SOURCE {
            seen.push(l);
            l = l.next();
        }
        assert_eq!(seen, Lang::ALL.to_vec());
    }

    /// PT Serif must draw every character every table uses, in both weights.
    /// Found by parsing the font, not assumed from "has Cyrillic".
    #[test]
    fn the_font_has_a_glyph_for_every_character_in_every_table() {
        let fonts = [
            (
                "Regular",
                include_bytes!("../assets/fonts/PT-Serif/PT_Serif-Regular.ttf").as_slice(),
            ),
            (
                "Bold",
                include_bytes!("../assets/fonts/PT-Serif/PT_Serif-Bold.ttf").as_slice(),
            ),
        ];
        for (weight, data) in fonts {
            let face = ttf_parser::Face::parse(data, 0).expect("PT Serif parses");
            for lang in Lang::ALL {
                let l = Locale::load(lang).unwrap();
                let mut missing = std::collections::BTreeSet::new();
                for (_, s) in l.strings() {
                    for ch in s.chars().filter(|c| !c.is_whitespace()) {
                        if face.glyph_index(ch).is_none() {
                            missing.insert(ch);
                        }
                    }
                }
                assert!(
                    missing.is_empty(),
                    "PT Serif {weight} lacks {missing:?} used by {}",
                    lang.tag()
                );
            }
        }
    }
}
