# Slavia bee tree

This headless scene runs one greeting. It uses the Zone A cast and Slavia's
natural animal response in a private copy of the world. It makes no changes
to the shipped zone, browser build or Bevy workspace.

## Run

Check out `Chronicles-of-Slavia` and `Enaction-Engine` as siblings. Use a
current stable Rust toolchain. From the root of Chronicles of Slavia, run

```sh
manifest=tools/slavia-hive/Cargo.toml
cargo test --locked --manifest-path "$manifest"
cat > /tmp/hive.json <<'JSON'
{"contract":"slavia-hive/1","scene":"bee-tree","anya_x":2100,"donna_x":1720,"facing":1,"follows":true,"tell":true}
JSON
cargo run --locked --manifest-path "$manifest" -- \
  --package /tmp/hive.json --observations /tmp/hive.psv --trace /tmp/hive.trace.json
```

The package should normally come from the modding studio. The example
allows testing the runtime alone. See [the versioned profile](../../contracts/slavia/v1/manifest.json).
All seven keys are required. Both positions are integers from 0 to 5200.
Donna faces left (−1) or right (1). Anya greets the swarm at her position.
`follows` specifies the swarm's response after being stirred. The buzz
happens either way. `tell` allows Anya to report a flight she witnessed.

## What Donna can know

In this single open lane, Donna sees movement within 124 units in either
direction, or within 304 in front. Otherwise she hears the buzz within 485.
Each limit is exclusive. At Anya's example position, try Donna at 1450
(distant), 1720 (earshot) or 2035 (nearby).

The pipe-separated observations follow the scene through inspection.
A direct witness needs no report, so the nearby case ends there. Otherwise
the girls reunite, have an opportunity to talk and resume from a save.
Neither reunion nor inspection changes either girl's beliefs.

- `knows_following` means a positive account is available to Donna.
  Her own sight and a report from Anya remain separate in the trace.
- `retained_noise` preserves a sound-only observation after later dialogue.
- `visited_hive` records Donna's own position in [1850, 2500).
  `heard_about_hive` only records a report. The reunion adds no visit.

The optional `--trace` file contains the complete Enaction JSON pair
`[trace, priors]` for developer tools. It includes hidden world facts.
A value of zero means unknown, 1000 means observed true and −1000 means
observed false. Anya's report is held on the path `["donna", "anya"]`.
Recovery uses the original priors so the current world cannot leak into
the girls' memories.
