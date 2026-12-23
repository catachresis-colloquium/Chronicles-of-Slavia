// SPDX-License-Identifier: AGPL-3.0-or-later
//! One greeting at the bee tree. Slavia owns the senses and dialogue.
//! Enaction owns attribution, evidence and recovery of the belief state.

use crate::Result;
use enaction_trace::{
    BeliefStore, Domain, Mass, Perspective, Prior, Revision, Subject, Trace, TraceEvent, Trope,
    TropeId,
};
use serde::Deserialize;
use slavia_core::{zone_a, Animal, Nature, Response, World};
use std::fmt::Write;

const FORMAT: &str = "slavia-hive/1";
const SCENE: &str = "bee-tree";
const MAX_X: u16 = 5200;
const HEADER: &str =
    "case|step|anya|donna|knows_following|retained_noise|visited_hive|heard_about_hive\n";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    contract: String,
    scene: String,
    anya_x: u16,
    donna_x: u16,
    facing: i8,
    follows: bool,
    tell: bool,
}

#[derive(PartialEq, Eq, Debug)]
enum Range {
    Nearby,
    Earshot,
    Distant,
}

impl Package {
    fn load(bytes: &[u8]) -> Result<Self> {
        // Serde structs also accept positional arrays by default.
        if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
            return Err("package must be a JSON object".into());
        }
        let package: Package = serde_json::from_slice(bytes)?;
        if package.contract != FORMAT || package.scene != SCENE {
            return Err("expected slavia-hive/1 bee-tree package".into());
        }
        if package.anya_x > MAX_X || package.donna_x > MAX_X || !matches!(package.facing, -1 | 1) {
            return Err("positions must be in 0..=5200 and Donna must face -1 or 1".into());
        }
        Ok(package)
    }

    // One unobstructed lane. Very close movement catches Donna's eye
    // even behind her. Seeing takes precedence over sound-only evidence.
    fn range(&self) -> Range {
        let distance = self.anya_x.abs_diff(self.donna_x);
        let ahead = (self.anya_x > self.donna_x) == (self.facing == 1);
        if distance < 124 || (distance < 304 && ahead) {
            Range::Nearby
        } else if distance < 485 {
            Range::Earshot
        } else {
            Range::Distant
        }
    }
}

// Keep the original spec and the packaged game untouched. Private to this
// scene, the swarm answers the same attunement as other natural animals.
fn greet() -> Result<()> {
    let mut spec = zone_a();
    spec.animals.push(Animal {
        id: "bees".into(),
        species: "bee".into(),
        nature: Nature::Natural,
        location: Some(SCENE.into()),
    });
    let mut world = World::new(spec);
    if !world.switch_to("anya") || world.spec().character("donna").is_none() {
        return Err("missing character in Zone A".into());
    }
    if world.approach("bees") != Some(Response::Stirred) {
        return Err("Anya did not stir the bees".into());
    }
    Ok(())
}

const FOLLOW: TropeId = TropeId(1);
const BUZZ: TropeId = TropeId(2);
const GREET: TropeId = TropeId(3);
const REJOIN: TropeId = TropeId(4);
const REPORT: TropeId = TropeId(5);
const YES: i32 = 1000;

fn ground() -> Trace {
    let tropes = [
        (FOLLOW, "bees_following", "anya", Domain::Mechanical),
        (BUZZ, "buzz_louder", "bee_tree", Domain::Mechanical),
        (GREET, "anya_greets", "bees", Domain::BehaviouralSelection),
        (REJOIN, "girls_reunite", "bee_tree", Domain::Mechanical),
        (
            REPORT,
            "anya_reports_following_to",
            "donna",
            Domain::SocialRelational,
        ),
    ]
    .into_iter()
    .map(|(id, kind, about, domain)| Trope {
        id,
        kind: kind.into(),
        about: Some(about.into()),
        domain,
        bearer: "world".into(),
        holders: vec![],
    })
    .collect();
    Trace {
        tropes,
        events: vec![],
    }
}

fn happen(
    trace: &mut Trace,
    tick: u64,
    trope: TropeId,
    value_milli: i32,
    caused_by: Vec<u64>,
) -> u64 {
    let id = trace.events.last().map_or(1, |e| e.id + 1);
    trace.events.push(TraceEvent {
        id,
        tick,
        trope,
        value_milli,
        caused_by,
        revision: Revision::Assert,
        confidence: None,
    });
    id
}

fn unknown(trace: &mut Trace, store: &mut BeliefStore, id: TropeId) -> Result<Subject> {
    happen(trace, 0, id, 0, vec![]);
    let t = trace
        .tropes
        .iter()
        .find(|t| t.id == id)
        .ok_or("missing ground trope")?;
    let subject = Subject {
        kind: t.kind.clone(),
        about: t.about.clone(),
    };
    store.register_baseline(trace, subject.clone(), id)?;
    Ok(subject)
}

type Save = (Trace, Vec<(Subject, Prior)>);

pub fn run(bytes: &[u8]) -> Result<(String, Vec<u8>)> {
    let package = Package::load(bytes)?;
    let range = package.range();
    let case = match range {
        Range::Nearby => "nearby",
        Range::Earshot => "earshot",
        Range::Distant => "distant",
    };
    let visited = (1850..2500).contains(&package.donna_x);
    let anya = Perspective(vec!["anya".into()]);
    let donna = Perspective(vec!["donna".into()]);
    let attributed = Perspective(vec!["donna".into(), "anya".into()]);
    let mut trace = ground();
    let mut store = BeliefStore::new();
    let following = unknown(&mut trace, &mut store, FOLLOW)?;
    let buzzing = unknown(&mut trace, &mut store, BUZZ)?;

    let mut rows = HEADER.to_owned();
    // Inspection has read-only access. A line of dialogue becomes available
    // to Donna without promoting Anya's observation to Donna's own sight.
    let mut row = |step: &str, store: &BeliefStore, trace: &Trace| -> Result<()> {
        let value = |who, what| {
            store
                .belief(trace, who, what)
                .map(|v| v.value_milli)
                .ok_or("missing perspective")
        };
        let own = if value(&anya, &following)? != 0 {
            "own"
        } else {
            "none"
        };
        let sight = value(&donna, &following)?;
        let noise = value(&donna, &buzzing)? == YES;
        let told = value(&attributed, &following)? == YES;
        let channel = if sight != 0 {
            "saw"
        } else if told {
            "told"
        } else if noise {
            "heard"
        } else {
            "none"
        };
        writeln!(
            rows,
            "{case}|{step}|{own}|{channel}|{}|{}|{}|{}",
            u8::from(sight == YES || told),
            u8::from(noise),
            u8::from(visited),
            u8::from(told)
        )?;
        Ok(())
    };

    greet()?;
    let hello = happen(&mut trace, 1, GREET, YES, vec![]);
    // Stirring is audible even if the swarm stays behind. Zero is unknown,
    // whereas -1000 records that the bees did not follow.
    let result = if package.follows { YES } else { -YES };
    let flight = happen(&mut trace, 2, FOLLOW, result, vec![hello]);
    let noise = happen(&mut trace, 2, BUZZ, YES, vec![hello]);
    let direct = Mass::new(9000).unwrap();
    let seen = store.assert_belief(
        &mut trace,
        &anya,
        &following,
        3,
        result,
        direct,
        vec![flight],
    )?;
    match range {
        Range::Nearby => {
            store.assert_belief(
                &mut trace,
                &donna,
                &following,
                3,
                result,
                direct,
                vec![flight],
            )?;
        }
        Range::Earshot => {
            store.assert_belief(&mut trace, &donna, &buzzing, 3, YES, direct, vec![noise])?;
        }
        Range::Distant => {}
    }
    row("action", &store, &trace)?;
    row("inspect", &store, &trace)?;
    if range != Range::Nearby {
        let together = happen(&mut trace, 4, REJOIN, YES, vec![]);
        row("rejoin", &store, &trace)?;
        if package.tell && result == YES {
            let report = happen(&mut trace, 5, REPORT, YES, vec![seen, together]);
            store.assert_belief(
                &mut trace,
                &attributed,
                &following,
                6,
                YES,
                Mass::new(7000).unwrap(),
                vec![report],
            )?;
        }
        row("tell", &store, &trace)?;
    }
    trace
        .validate()
        .map_err(|e| format!("invalid scene trace {e:?}"))?;
    trace
        .validate_belief_contract()
        .map_err(|e| format!("invalid attribution {e:?}"))?;
    let priors: Vec<_> = store.baseline().map(|(s, p)| (s.clone(), *p)).collect();
    let save = serde_json::to_vec(&(&trace, &priors))?;
    let (saved, baseline): Save = serde_json::from_slice(&save)?;
    let restored = BeliefStore::rebuild(&saved, &baseline);
    if restored != store {
        return Err("perspective changed during recovery".into());
    }
    if range != Range::Nearby {
        row("resume", &restored, &saved)?;
    }
    Ok((rows, save))
}

#[cfg(test)]
mod tests;
