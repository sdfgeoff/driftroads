# Driftroads 3D

[Play in a WebGL 2 browser](https://sdfgeoff.github.io/driftroads/).

Native arcade hover racing with Rust, glow, glam and SDL2. Requires Cargo, SDL2 development libraries and OpenGL 3.3 core. Run `cargo run --release`.

Choose single-player against the CPU or two to four local players. Pick a course from the rotating 3D preview. Scroll the list with the mouse wheel, scrollbar, arrow keys or D-pad. Page Up and Page Down move eight places. Home and End jump to the first and last course. All drivers can select their cars and colours together with the controls below or click in their own panel. The last Ready starts the countdown. Changing a choice clears that player's ready state. Escape or right-click goes back.

| Player | Steer / choose car | Throttle / next colour | Brake / previous colour | Jump / ready | Overdrive | Camera | Headlights |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | A / D | W | S | Space | Left Shift | C | H |
| 2 | Left / Right | Up | Down | Right Shift | Right Ctrl | Page Up | Page Down |
| 3 | J / L | I | K | U | O | Y | T |
| 4 | Numpad 4 / 6 | Numpad 8 | Numpad 5 | Numpad 0 | Numpad Enter | Numpad 7 | Numpad 9 |

Open **Controls** and choose a player. Cycle Auto to assign a numbered gamepad or choose keyboard only. Pad numbers follow connection slots. Select a binding and press a key, button or trigger. Escape or pad Back cancels. Used keys swap across players and used buttons swap within that player. Reset all restores all four layouts. Changes save in browser local storage or the native SDL preferences folder.

Single-player races accept either of the first two keyboard layouts.

1. In Auto, SDL gamepads fill seats from the last player backwards. With one pad and two players, player 2 gets the pad. Use the D-pad to select, A to confirm or jump, left stick to steer, right trigger for throttle, X for overdrive, left trigger to brake, Y for camera, RB for headlights and Start to pause. The analog left stick and menu navigation stay fixed when remapping race buttons. The keyboard remains active.
2. Each car has individual handling. Choose Inspect to explore cars with a detailed cabin and working instruments.
3. Press P to pause. Restart is available while paused. Escape returns to the menu. After every car crosses the line the shared results screen offers R for a rematch and N for the next course.
4. Steering changes your heading. Releasing the keys holds that heading. The chase camera turns with the car. In the air you can rotate the body but momentum carries you along the launch trajectory until touchdown.

Cars automatically accelerate to cruising speed. Read the road edges to judge the takeoff point. Aim before takeoff. Contact with another car can still knock you off course. After 1.6 seconds without road contact, including jump time, the car respawns from a standstill. The first across the white gate wins. Each finish time locks at the gate. Cars coast into separate lanes with contact disabled as their trails fade. Results appear 2.85 seconds after the last crossing.

## Courses

Gold chevrons on Volt Switch, Orbital, Vertigo and Breaker give a free burst of your car’s overdrive. Drive through the strip on the ground. Use overdrive before or during the strip boost for a 20% higher top speed while both are active. Gold and cyan bars show the strip and overdrive timers. Braking cancels both. Every driver can use the same strip.

The twelve courses in [tracks.json](assets/tracks.json) combine 3D Bézier curves, turns, loops, straights, gaps, obstacles and scenery. [Track authoring](assets/TRACKS.md) explains how to connect them. Air Mail chains jumps across short platforms. Orbital introduces a full vertical loop. Vertigo combines an overpass, six jumps, a loop and a banked climbing spiral. Swing Shift has seven swinging wrecking balls. Crossflow has nine three-bladed rotors. Steer away from the hub or slip underneath between blade passes. Breaker combines both with a loop and a climbing hairpin. The hover system holds the car to the road even at low speed. Jumping releases it and gravity acts toward the launch plane until landing.

## Speed and jump timing

1. Tap to make small steering corrections. Hold to reach full steering lock. Cars cruise at 216 km/h. Hold throttle to reach the speed shown in the picker. Grip determines how quickly momentum follows the nose. Tap overdrive on the road to spend one of four charges. The multiplier applies to throttle speed and the duration is in seconds. Release and tap again after the burst ends. Braking cancels the burst and slows the car to 86 km/h.
2. You can jump until the tail clears the takeoff edge, and the nose can catch the far lip. At cruising speed you travel about 48 metres in the air. Landing never triggers overdrive.
3. The 120 Hz solver uses equal masses, curved bumpers and straight flanks. A square bumper hit transfers speed. An offset bumper hit can push the two cars apart. Side contact applies torque according to the contact point and closing speed. To try a PIT manoeuvre, overlap the rival’s rear quarter, steer into it briefly, then tap the brake to disengage. Both cars can rotate. Countersteer to catch a slide.
4. M toggles sound. In solo play the rival is audible within 40 metres. Audio is optional if no device is available.

## Instruments and trails

Each view has a DreamRider-style gauge. The red sweep spans 0–360 km/h. The digits show speed along the road surface, even upside down. During a jump the gauge uses the launch plane so falling cannot inflate the reading. Four yellow blocks show boost charge. While on the road above 126 km/h without boost, charge returns at 0.16 cells per second. Follow the direction of a bend closely to recover 0.63 cells per second. Respawning preserves your remaining charge. The digit font in assets/Segment14.ttf comes from DreamRider's Data/Textures/NormalFont.ttf.

Engine ribbons respond to speed, acceleration, braking and overdrive. Inspired by Swoop, the white wingtip streaks respond to sideways velocity in the car's coordinate system and banking. A turn loads one wing more than the other. Each point remembers the conditions when emitted. Every car uses the same exhaust effects in every view. Trails last up to 1.35 seconds. Overdrive leaves a gold streak that fades in place as fresh exhaust returns to the team colour.

## Vehicle rendering

The [renderer guide](assets/shaders/README.md) covers clustered forward lighting, reflections and changing the background. Each map selects a sky in [tracks.json](assets/tracks.json). Try Orbital for the polar sky. Shader sources, tracks and sky presets use `include_str!`. Models and fonts use `include_bytes!`. Rebuild after editing these files.

The renderer loads the embedded [Fastback GLB](assets/fastback.glb) with base colour, tangent normals, ambient occlusion, roughness and metalness. The 37,951-triangle main model has a [6,644-triangle LOD](assets/fastback-lod.glb) for reflections and distant views. The renderer drives the two doors, two lamps, steering, wing and gauge needles independently. The shader uses GGX highlights, Schlick Fresnel reflectance and a live cubemap. Each car captures the track, buildings, nearby rivals and trails once per frame at 128 pixels per face. Every viewport samples the same capture for that car. Settings lets you switch to sky-only reflections and independently disable race shadows for the current session.

1. Choose Inspect on any car selection panel. Drag to orbit, scroll to zoom, or use the arrows and minus/equals. Press 1 or 2 for individual doors, O for both and H for lights. C cycles through cabin, stereo and exterior. The stereo and climate controls are decorative.
2. Each racer independently switches camera and headlights. Engine and effect sounds are mixed in stereo by viewport position. M mutes the entire mix.
3. Motor pitch tracks speed. A second layer uses forward acceleration plus an estimate of the effort needed to maintain speed. Wind builds through stacked boost. Overdrive adds a sustained turbine sound, strips add a descending chirp and takeoff adds a short low thump and a rush of air that grows with speed.
4. Deck rumble fades on takeoff. The mixer delays and filters each car’s exterior sound for a single reflection off the road, approximated as a plane midway between car and listener. The bounce disappears when its contact point is in a gap or beyond the road edge. This does not simulate building echoes or obstruction by scenery.
3. The [artist notes](art/README.md) link all five Blender masters and describe the export process. For a still, try `cargo run --release -- --match-rear --car=Crossfire`.

## Development

1. [Race physics](src/race.rs) runs at 120 Hz. [Track compilation](src/track.rs) supplies a shared centreline and local coordinate frames for the simulation and renderer. [The map turntable](src/render/turntable.rs) draws the same road sections at miniature scale.
2. [The main loop](src/main.rs) handles session transitions. [Controls](src/pads.rs) combine keyboard and SDL controller input. [Screen layout](src/render/screen.rs) assigns viewports and draws the race HUD.
3. Keep the [chassis list](src/race.rs) and [model assets](src/render/vehicle.rs) in the same order. The renderer uses packed PNG textures. [Approved concepts](concepts/README.md) link to the model sources and build notes.
4. Check changes with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `python3 art/verify.py`.

### Offscreen previews

With the SDL offscreen driver available, run `SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy cargo run --release -- --split` from the repository root. [Capture options](src/capture.rs) are separate from the interactive game loop.

| Output | Options |
| --- | --- |
| Menus | `--settings`, `--menu`, `--controls`, `--map`, `--vertigo`, `--orbital`, `--switchback`, `--barriers` |
| Vehicle picker and inspection | `--cars`, `--cars2`, `--cars3`, `--cars4`, `--garage`, `--front`, `--interior`, `--console` |
| Race | `--beam`, `--solo`, `--split`, `--mixed`, `--three`, `--four`, `--gap`, `--obstacle`, `--impact`, `--driver`, `--loop`, `--inverted`, `--climb` |
| Staged finishes | `--waiting`, `--results`, `--finish-reel` (four-player video) |
| Silent video | `--lineup`, `--tour` |
| Video with separate audio | `--reel`, `--edge-reel` (fall and explosion), `--orbit-reel`, `--vertigo-reel`, `--swing-reel`, `--crossflow-reel`, `--breaker-reel`, `--ram-reel` (half speed) |

Stills overwrite `target/preview.ppm`. Add `--lights-off` after a still option to check a scene without headlights. Video modes stream 960×540 bottom-up RGB24 frames at 30 fps to standard output. Race videos also write 48 kHz interleaved stereo float samples to `target/stereo.f32` and a mono mix to `target/motor.f32`. Treat `target/` as disposable build output.

The bundled Chakra Petch Bold Italic font uses the [SIL Open Font License](assets/OFL.txt).


## Performance

Run `cargo run --release -- --benchmark` for 1, 2 and 4 views on First Light with AI driving identical Fastbacks. Compare with `--benchmark --sky-only --no-shadows`. Both modifiers also work for stills. Use `--beam` with and without `--no-shadows` to check the road behind the first barricade.

The benchmark prints the OpenGL device, drawable size, sample count and mean course triangles submitted to the shadow atlas per frame. The triangle count excludes vehicles. It advances two physics steps per rendered frame, discards 30 warmup frames, then times 180 frames including simulation, UI and GPU completion via `glFinish`. It excludes display presentation, audio and input. Frame rate is the reciprocal of mean frame time. It measures this specific opening section, which keeps several detailed cars close together.

For GPU pass timings run `cargo run --release -- --benchmark --passes`. OpenGL elapsed-time queries wrap each pass, with results read after GPU completion. Rows report mean milliseconds per frame, summed over all cars, lights and viewports for each named pass. Reflection timings include all six faces and mip generation. The shadow passes measure depth rendering. Shadow sampling is included in the materials that use it. View setup includes uploads, while CPU light binning is outside the GPU measurement. Queries can perturb scheduling, so compare whole-frame times using a separate run without `--passes`.

### Browser build

Install the Rust target with `rustup target add wasm32-unknown-emscripten` and activate Emscripten 4.0.23. With the SDK environment loaded, run `bash web/build.sh` then `python3 -m http.server --directory target/site 8000`. Open http://localhost:8000 in a WebGL 2 browser. Use a keyboard or gamepad. GitHub Actions publishes the files in `target/site` to Pages on pushes to `main`.

Hitting a barricade destroys the car on impact. After 1.6 seconds it respawns stationary beyond the barricade. Driving off a ledge keeps momentum, steering, engine audio and trails live. As with jumping, steering rotates the car without redirecting it. Catching the road from above within 12 cm of hover height clears the airborne timer. If the restart would leave too little road to reach cruise speed before the 11 m jump window, the car restarts 4 m beyond the gap. Recovery prefers the centre lane and looks for space beside passing traffic. Use `cargo run --release -- --impact` to capture a barrier collision.
