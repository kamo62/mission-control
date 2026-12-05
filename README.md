# Mission Control

Mission Control replays one day of an Earth-observation mission offline. It takes the observed Sentinel-1A orbit for 2 January 2024, computes when a spacecraft would be in range of Hartebeesthoek in South Africa, and follows a simulated image through capture, onboard storage and downlink. Change the capture time, starting battery or minimum antenna elevation to see why the image did or did not reach the ground.

The orbital positions and Sun vectors come from published data. The spacecraft power and radio settings, the capture event and the ground-station schedule are illustrative. The source code is MIT licensed. [Data sources and terms](docs/data.md) apply to the bundled inputs.

## Run offline

From the repository root with Rust and Cargo installed:

```sh
cargo build --locked --offline
cargo run --locked --offline
cargo run --locked --offline -- --capture 23:59
cargo run --locked --offline -- --battery-wh 0
cargo run --locked --offline -- --min-elevation 60
cargo run --locked --offline -- --csv > timeline.csv
```

The default run finds three windows above a ten-degree mask. The first is approximately 03:31:25 to 03:40:35 UTC and sends all 12,000,000 bytes. A 23:59 UTC capture misses all three windows and keeps the image onboard. An empty initial battery prevents the default midnight capture. A 60-degree minimum elevation leaves the image onboard even though it was captured at midnight.

The CSV contains 17,280 five-second intervals. Elevation and geometry flags describe the midpoint. Battery and storage are the end-of-interval values. The end of the last interval is 24:00:00 UTC. [Model and units](docs/model.md)

## Verify

```sh
cargo test --locked --offline
python3 scripts/check_replay.py target/debug/mission-control
```

The Rust tests include the hand-calculated five-second downlink, the reserve case, geometric landmarks and the full replay. The independent Python checker recomputes the three contact windows using local east, north and up coordinates at the original ten-second samples. It also checks image conservation and battery limits against the CLI timeline. Python is only needed for the independent check and for rebuilding the dataset from its original source.

## Roadmap

1. Give the mission operator a command timeline for capture, downlink and power states. Add a checked-in orbit date that passes through Earth's shadow and test a target that must wait for power as well as for contact.
2. Add several observation targets, a finite storage budget and competing ground contacts, then compare two candidate schedules against the same orbit and power assumptions.
3. Build the browser workbench on the trace. Let the operator move a command, replay both plans from the same state and point to the first event that changes what arrives on the ground.
4. Add an orbit propagation mode for manoeuvre planning and compare it with independent reference cases. A later launch-to-orbit model would have separate data for weather, Earth orientation and vehicle parameters.
