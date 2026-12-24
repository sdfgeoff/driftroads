# Building a course

Each entry in [tracks.json](tracks.json) describes one point-to-point course. Edit an entry and run `cargo run --release` to rebuild the embedded data. This example climbs 18 metres, passes through a portal and exits a full loop 42 metres to the right.

```json
{
  "name": "ASCENT",
  "width": 12,
  "assets": [
    {"Scenery": "Skyline"},
    {"Straight": 150},
    {"Bezier": {"control": [0,0,60], "handle": [0,18,120], "end": [0,18,180]}},
    {"Scenery": "Portal"},
    {"Straight": 50},
    {"Loop": {"radius": 49, "shift": 42}},
    {"Straight": 180}
  ]
}
```

Set the optional `sky` field alongside `width` to a name from [skies.json](skies.json), such as `polar`. Courses without this field use `sunset`. See the [renderer guide](shaders/README.md) for sky authoring.

## Connecting pieces

The list starts at the origin facing +Z. Each road piece begins at the previous exit and inherits its orientation. Coordinates are local metres in the order right, up, forward. Width is the distance from the centre to either edge. The game measures progress along the centreline, including gaps, so two sections can share a world position and have different race distances.

1. `{"Straight": 150}` adds 150 metres along the current heading.
2. `Bezier` is a cubic starting at local zero. Its first control point must lie on positive Z for a smooth join. The exit points along `end - handle`. The road carries its up direction around the curve. Keep the tangent nonzero and avoid bends tighter than the half-width.
3. `{"Turn": {"degrees": 90, "radius": 86}}` turns right in the local road plane. Negative angles turn left. Both turn and loop radii must exceed the half-width. Optional `rise` adds a signed elevation change in metres. Optional `bank` gives the peak inward tilt in degrees. Both grade and tilt ease back to zero at each end. For a climbing spiral use `{"Turn": {"degrees": -360, "radius": 75, "rise": 38, "bank": 32}}`.
4. `Loop` makes a vertical 360° turn. The signed lateral shift must exceed the full road width in magnitude to separate entry and exit.
5. `{"Gap": 20}` advances 20 metres without a road surface. Allow straight sections on both sides for takeoff, landing and acceleration after a respawn.

## Placing objects

Objects leave the next road connection unchanged. Split a straight into two pieces to place an object partway along it.

1. `{"Barrier": -4}` places a collidable obstacle four metres left of centre.
2. `{"Slalom": {"offset": -4, "count": 5, "spacing": 56, "ahead": 12}}` places five barriers on alternating sides, starting 12 metres ahead. The optional `ahead` defaults to zero. The barriers follow upcoming pieces, including banked turns. Keep the sequence on solid road.
3. `{"Scenery": "Skyline"}` generates the city for the entire course. Use it once. Portal, Halo and Beacon attach to the current connection.
4. `{"Place": {"prop": "Beacon", "offset": [-15,-1,0], "roll": 12}}` moves a local prop and rotates it around the forward axis in degrees. Offset and roll default to zero.
5. `{"Pendulum": {"period": 3.6, "phase": 0.25}}` hangs a 2.45 m radius wrecking ball from a gantry. The ball swings across the road and rises near the edges.
6. `{"Rotor": {"offset": -4, "period": 2.4, "phase": 0}}` mounts a three-bladed rotor 4 m left of centre. Its 10.3 m blades sweep toward the centreline at road height. The period is the time between blade passes. Phase 0 puts one blade straight down and 0.5 centres the opening.
7. `{"BoostStrip": {"offset": -4, "ahead": 52}}` starts a 6 m wide, 20 m long boost strip four metres left of centre and 52 metres ahead. Omit `ahead` to start here. Leave at least one metre to the road edge and keep the strip clear of gaps. A grounded car entering with its centre over the strip gets one free boost. Its timer runs independently of manual overdrive. Overlapping the two raises boost speed by 20%.

Both moving hazards use a period in seconds (minimum 1.5) and a phase in cycles. For the pendulum, phase 0 crosses centre moving right and 0.25 starts at the right extreme. Use a straight with a half-width of at least 10 m. Allow room for the vehicle to recover and accelerate before a gap. Hitting either hazard triggers the normal barrier explosion.

Run `cargo test` after editing. The simulations check AI races and four-car finishes. Several regression tests use specific sections of the shipped courses, so review those fixtures if you change their layouts.

## Pacing

1. Pick a speed for each section. The Fastback cruises at 60 m/s, reaches 76 m/s under throttle and 98 m/s in overdrive. Barricade spaces slalom gates 52–56 metres apart, about 0.68–0.74 seconds under throttle or 0.53–0.57 seconds in overdrive. Longer turns separate the groups.
2. On a straight, level jump, subtract gap length divided by forward speed from the roughly 0.8-second flight time to estimate the takeoff window. Afterburn uses 30–34 metre gaps. Its centreline windows at cruise are 0.2–0.3 seconds. Boost widens the window, but carries you farther into the next turn.
3. Keep enough road visible on approach to pick a line. A takeoff window measures the time a jump can succeed, not the time the player has to notice the obstacle. Test approaches from both sides, especially around crests. The automated timing tests cover straight centreline runs.
