// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! The World Book — the four pillars, verbatim from `docs/design/
//! 01-world-principle.md` line 5: "It is memory, medicine, folklore, and
//! moral choice." — and, under "Memory", each girl's journal: what she
//! knows, folded from the saved chronicle's event log and witnesses
//! (`slavia_core::journal`). The panel reads; it never writes.

use super::{body, card, heading};
use crate::menu::fonts::MenuFont;
use crate::save::SaveData;
use bevy::prelude::*;
use slavia_core::{Fact, Journal, Response};

pub fn build(p: &mut ChildSpawnerCommands, font: &MenuFont, save: Option<&SaveData>) {
    heading(p, font, "The World Book");
    body(
        p,
        font,
        "Slavia is memory, medicine, folklore and moral choice.",
    );
    card(
        p,
        font,
        "Memory",
        "Places retain repeated care, violence, neglect and repair.",
    );
    card(
        p,
        font,
        "Medicine",
        "Remedies are material, ethical and diagnostic - not generic potions.",
    );
    card(
        p,
        font,
        "Folklore",
        "Signs and creatures act according to situated traditions and local nature.",
    );
    card(
        p,
        font,
        "Moral Choice",
        "Decisions leave marks in relationships, landscapes and later possibilities.",
    );
    heading(p, font, "Journal");
    let Some(save) = save else {
        body(
            p,
            font,
            "No chronicle yet; nothing has been lived to remember.",
        );
        return;
    };
    let journal = Journal::fold(&save.events, &save.observations);
    for c in &slavia_core::zone_a().characters {
        card(p, font, &c.name, &journal_lines(&journal, &c.id));
    }
}

/// One girl's page: what she knows as lines, then what she has only heard of.
fn journal_lines(journal: &Journal, who: &str) -> String {
    let mut known: Vec<String> = Vec::new();
    let mut heard: Vec<String> = Vec::new();
    for e in journal.entries_for(who) {
        let line = match e.count {
            1 => capitalise(describe(&e.fact)),
            n => format!("{} (again; {n} times now)", capitalise(describe(&e.fact))),
        };
        if e.view[who].complete() {
            known.push(line);
        } else {
            heard.push(line);
        }
    }
    let mut out = if known.is_empty() {
        "Knows nothing yet.".to_string()
    } else {
        known.join("\n")
    };
    if !heard.is_empty() {
        out.push_str("\nHeard something, and could ask: ");
        out.push_str(&heard.join("; "));
    }
    out
}

fn capitalise(line: String) -> String {
    let mut chars = line.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => line,
    }
}

/// The renderer's words for a core fact — a skin over `Fact`, kept here so
/// the core never carries prose.
fn describe(fact: &Fact) -> String {
    match fact {
        Fact::AnimalAnswered { animal, response } => {
            let what = match animal.as_str() {
                "bees" => "the bees",
                "grove-birds" => "the grove birds",
                "sheepdog" => "the sheepdog",
                "magpie" => "the magpie",
                other => other,
            };
            match response {
                Response::Stirred => format!("{what} stirred and quickened."),
                Response::Settled if animal == "sheepdog" => {
                    format!("{what} settled and slept.")
                }
                Response::Settled => format!("{what} settled and quietened."),
                Response::Unmoved => format!("{what} did not feel the gift."),
                Response::Unnatural(_) => {
                    format!("{what} did not answer. It did not even turn its head.")
                }
                Response::Disrupted => format!("{what} stopped answering."),
            }
        }
        Fact::CrossingSettled => "The crossing was steadied.".to_string(),
        Fact::Crossed => "The crossing was crossed.".to_string(),
        Fact::RiftAwake => "The Rift awoke.".to_string(),
    }
}
