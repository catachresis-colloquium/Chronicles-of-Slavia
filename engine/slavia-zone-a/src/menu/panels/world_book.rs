// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The World Book — the four pillars, verbatim from `docs/design/
//! 01-world-principle.md` line 5: "It is memory, medicine, folklore, and
//! moral choice." — and, under "Memory", each girl's journal: what she
//! knows, folded from the saved chronicle's event log and witnesses
//! (`slavia_core::journal`). The panel reads; it never writes.

use super::{body, card, heading};
use crate::locale::Locale;
use crate::menu::fonts::MenuFont;
use crate::save::SaveData;
use bevy::prelude::*;
use slavia_core::{Fact, Journal, Response};

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, loc: &Locale, save: Option<&SaveData>) {
    heading(p, font, &loc.text("nav.world-book.title"));
    body(p, font, &loc.text("shell.motto"));
    for which in ["memory", "medicine", "folklore", "moral-choice"] {
        card(
            p,
            font,
            &loc.text(&format!("pillar.{which}.title")),
            &loc.text(&format!("pillar.{which}.desc")),
        );
    }
    heading(p, font, &loc.text("journal.heading"));
    let Some(save) = save else {
        body(p, font, &loc.text("journal.none"));
        return;
    };
    let journal = Journal::fold(&save.events, &save.observations);
    for c in &slavia_core::zone_a().characters {
        card(
            p,
            font,
            &loc.text(&format!("character.{}.name", c.id)),
            &journal_lines(&journal, &c.id, loc),
        );
    }
}

/// One girl's page: what she knows as lines, then what she has only heard of.
fn journal_lines(journal: &Journal, who: &str, loc: &Locale) -> String {
    let mut known: Vec<String> = Vec::new();
    let mut heard: Vec<String> = Vec::new();
    for e in journal.entries_for(who) {
        let line = match e.count {
            1 => describe(&e.fact, loc),
            n => loc.count(
                "journal.again",
                n as usize,
                &[("line", &describe(&e.fact, loc))],
            ),
        };
        if e.view[who].complete() {
            known.push(line);
        } else {
            heard.push(line);
        }
    }
    let mut out = if known.is_empty() {
        loc.text("journal.knows-nothing")
    } else {
        known.join("\n")
    };
    if !heard.is_empty() {
        out.push('\n');
        out.push_str(&loc.text("journal.heard"));
        out.push_str(&heard.join("; "));
    }
    out
}

/// The renderer's words for a core fact — a skin over `Fact`, kept out of
/// the core so it never carries prose. One key per animal and response,
/// so every language can agree number and gender its own way.
fn describe(fact: &Fact, loc: &Locale) -> String {
    match fact {
        Fact::AnimalAnswered { animal, response } => {
            let how = match response {
                Response::Stirred => "stirred",
                Response::Settled => "settled",
                Response::Unmoved => "unmoved",
                Response::Unnatural(_) => "unnatural",
                Response::Disrupted => "disrupted",
            };
            loc.text(&format!("journal.answered.{animal}.{how}"))
        }
        Fact::CrossingSettled => loc.text("journal.fact.crossing-settled"),
        Fact::Crossed => loc.text("journal.fact.crossed"),
        Fact::RiftAwake => loc.text("journal.fact.rift-awake"),
    }
}
