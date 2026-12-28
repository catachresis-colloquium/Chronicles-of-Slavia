// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Authored developer checkpoints: a named spot in the story and the inputs
//! that reach it from the start. ADR-0005 allows replay from the input log
//! for development and forbids it as a player affordance; this is the data
//! shape of such a replay, nothing more. The core validates references; the
//! placing layer (zone-a's `Session`) proves each one actually arrives.

use crate::event::Input;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Checkpoint {
    pub id: String,
    /// The beat the reviewer stands at on arrival.
    pub beat: String,
    /// The core inputs, in order, that put the world in this state.
    #[serde(default)]
    pub inputs: Vec<Input>,
}

/// Every checkpoint names a known beat, every input names known ids, and
/// ids are unique. Whether the inputs are *accepted* in that order is the
/// placing layer's question, answered by replay, not by this check.
pub(crate) fn validate(spec: &crate::spec::Spec) -> Result<(), String> {
    let mut ids = std::collections::BTreeSet::new();
    for c in &spec.checkpoints {
        if c.id.is_empty() || !ids.insert(c.id.as_str()) {
            return Err(format!("empty or duplicate checkpoint id: {}", c.id));
        }
        if spec.beat(&c.beat).is_none() {
            return Err(format!("checkpoint {} names unknown beat {}", c.id, c.beat));
        }
        for input in &c.inputs {
            let ok = match input {
                Input::SwitchTo { id } => spec.character(id).is_some(),
                Input::Approach { animal } => spec.animal(animal).is_some(),
                Input::StabilizeBridge | Input::Cross | Input::AwakenRift => true,
            };
            if !ok {
                return Err(format!(
                    "checkpoint {} has an input naming an unknown id: {input:?}",
                    c.id
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::spec::Spec;

    fn spec(extra: &str) -> Result<Spec, crate::error::SpecError> {
        Spec::from_toml(&format!(
            r#"
[meta]
level = "t"
zone = "T"
name = "t"
[[characters]]
id = "anya"
name = "Anya"
attunement = "raise"
[[animals]]
id = "bees"
species = "bees"
nature = "natural"
[[beats]]
id = "start"
title = "Start"
[[beats]]
id = "end"
title = "End"
{extra}
"#
        ))
    }

    #[test]
    fn a_valid_checkpoint_parses_with_its_inputs() {
        let s = spec(
            r#"
[[checkpoints]]
id = "bees-met"
beat = "end"
inputs = [{ input = "switch-to", id = "anya" }, { input = "approach", animal = "bees" }, { input = "awaken-rift" }]
"#,
        )
        .unwrap();
        assert_eq!(s.checkpoints.len(), 1);
        assert_eq!(s.checkpoints[0].inputs.len(), 3);
    }

    #[test]
    fn unknown_beat_character_animal_and_duplicate_ids_are_refused() {
        for bad in [
            "[[checkpoints]]\nid = \"a\"\nbeat = \"nowhere\"\n",
            "[[checkpoints]]\nid = \"a\"\nbeat = \"end\"\ninputs = [{ input = \"switch-to\", id = \"nobody\" }]\n",
            "[[checkpoints]]\nid = \"a\"\nbeat = \"end\"\ninputs = [{ input = \"approach\", animal = \"wolf\" }]\n",
            "[[checkpoints]]\nid = \"a\"\nbeat = \"end\"\n[[checkpoints]]\nid = \"a\"\nbeat = \"start\"\n",
            "[[checkpoints]]\nid = \"\"\nbeat = \"end\"\n",
        ] {
            assert!(spec(bad).is_err(), "accepted: {bad}");
        }
    }
}
