// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use serde_json::json;

const PACKAGE: &str = r#"{"contract":"slavia-hive/1","scene":"bee-tree","anya_x":2100,"donna_x":1720,"facing":1,"follows":true,"tell":true}"#;

#[test]
fn game_contract_matches_loader() {
    let manifest: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../contracts/slavia/v1/manifest.json"
    ))
    .unwrap();
    assert_eq!(
        manifest,
        json!({
            "profile":"chronicles-of-slavia", "version":1, "packageFormat":FORMAT,
            "sourceProfileVersion":"1.0.0", "scene":SCENE, "maxX":MAX_X,
        })
    );
}

#[test]
fn reject_ambiguous_or_unplayable_packages() {
    for (key, bad) in [
        ("scene", json!("bridge")),
        ("contract", json!("slavia-hive/2")),
        ("anya_x", json!(5201)),
        ("donna_x", json!(-1)),
        ("donna_x", json!(1720.1)),
        ("facing", json!(0)),
        ("facing", json!(-2)),
        ("tell", json!(1)),
        ("follows", json!("true")),
        ("heard", json!(true)),
    ] {
        let mut val: serde_json::Value = serde_json::from_str(PACKAGE).unwrap();
        val[key] = bad;
        assert!(run(val.to_string().as_bytes()).is_err(), "{key}");
    }
    for invalid in [
        "{}",
        r#"["slavia-hive/1","bee-tree",2100,1720,1,true,true]"#,
        &PACKAGE.replace(r#""tell":true"#, r#""tell":true,"tell":false"#),
    ] {
        assert!(run(invalid.as_bytes()).is_err());
    }
}

#[test]
fn sight_is_directional_and_sound_does_not_require_sight() -> Result<()> {
    let mut package = Package::load(PACKAGE.as_bytes())?;
    for (offset, facing, expected) in [
        (485, 1, Range::Distant),
        (484, 1, Range::Earshot),
        (304, 1, Range::Earshot),
        (303, 1, Range::Nearby),
        (124, -1, Range::Earshot),
        (123, -1, Range::Nearby),
    ] {
        package.donna_x = package.anya_x - offset;
        package.facing = facing;
        assert_eq!(package.range(), expected);
        package.donna_x = package.anya_x + offset;
        package.facing = -facing;
        assert_eq!(package.range(), expected);
    }
    Ok(())
}

#[test]
fn evidence_survives_a_report_and_restoration_without_becoming_sight() -> Result<()> {
    let (rows, bytes) = run(PACKAGE.as_bytes())?;
    assert_eq!(
        rows.lines().skip(1).collect::<Vec<_>>(),
        [
            "earshot|action|own|heard|0|1|0|0",
            "earshot|inspect|own|heard|0|1|0|0",
            "earshot|rejoin|own|heard|0|1|0|0",
            "earshot|tell|own|told|1|1|0|1",
            "earshot|resume|own|told|1|1|0|1",
        ]
    );
    let (trace, priors): Save = serde_json::from_slice(&bytes)?;
    let store = BeliefStore::rebuild(&trace, &priors);
    let subject = Subject {
        kind: "bees_following".into(),
        about: Some("anya".into()),
    };
    let donna = Perspective(vec!["donna".into()]);
    let attributed = Perspective(vec!["donna".into(), "anya".into()]);
    assert_eq!(store.belief(&trace, &donna, &subject).unwrap().source, None);
    assert_eq!(
        store
            .belief(&trace, &attributed, &subject)
            .unwrap()
            .value_milli,
        YES
    );
    let ground = |id| {
        trace
            .events
            .iter()
            .find(|e| e.trope == id && e.tick > 0)
            .unwrap()
    };
    assert_eq!(ground(BUZZ).caused_by, [ground(GREET).id]);
    assert_eq!(ground(FOLLOW).caused_by, [ground(GREET).id]);
    Ok(())
}

#[test]
fn no_flight_and_no_report_are_distinct_but_sound_the_same() -> Result<()> {
    let (quiet, flight) = run(PACKAGE
        .replace(r#""tell":true"#, r#""tell":false"#)
        .as_bytes())?;
    let (still, stationary) = run(PACKAGE
        .replace(r#""follows":true"#, r#""follows":false"#)
        .as_bytes())?;
    assert_ne!(flight, stationary);
    assert_eq!(quiet, still);
    assert!(quiet.ends_with("earshot|resume|own|heard|0|1|0|0\n"));
    Ok(())
}

#[test]
fn distance_controls_access_to_evidence() -> Result<()> {
    let (distant, _) = run(PACKAGE.replace("1720", "1450").as_bytes())?;
    assert!(distant.contains("distant|rejoin|own|none|0|0|0|0"));
    assert!(distant.ends_with("distant|resume|own|told|1|0|0|1\n"));
    let near = PACKAGE.replace("1720", "2035");
    let (nearby, _) = run(near.as_bytes())?;
    assert_eq!(nearby.lines().count(), 3);
    assert!(nearby.ends_with("nearby|inspect|own|saw|1|0|1|0\n"));
    let (stayed, _) = run(near
        .replace(r#""follows":true"#, r#""follows":false"#)
        .as_bytes())?;
    assert!(stayed.ends_with("nearby|inspect|own|saw|0|0|1|0\n"));
    Ok(())
}
