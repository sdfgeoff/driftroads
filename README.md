# Driftroads 3D

Native arcade hover racing with Rust, glow, glam and SDL2. Requires Cargo, SDL2 development libraries and OpenGL 3.3 core. Run `cargo run --release`.

1. Choose Single player or Split screen, pick a map, then choose paint for each player. There is one chassis with four finishes. Click a row or use arrows and Enter. Right-click or Escape goes back. Controls opens a separate key guide.
2. Player 1 uses A/D to steer, W to boost, S to brake and Space to jump.
3. Player 2 uses Left/Right to steer, Up to boost, Down to brake and Right Shift to jump.
4. V toggles the brief boost camera shake. P pauses, R restarts and Escape returns to the menu or quits from there.

Cars automatically accelerate to cruising speed. Gold stripes mark the launch area. A cyan JUMP cue predicts a reachable landing at your present velocity. Aim before takeoff. Steering in flight rotates your car and sets up your landing. Contact with another car can still knock you off course. Missing a gap costs 1.6 seconds plus acceleration from a standstill on the far side. First across the white gate wins.

## Development

Run `cargo test` for simulations. With SDL's offscreen driver available, run `SDL_VIDEODRIVER=offscreen cargo run --release -- --split` to render a preview into `target/preview.ppm`. Other previews use `--menu`, `--solo` and `--gap`.

Course data lives in TRACKS in src/race.rs. Each node sets a lateral offset in units of 10 metres, spaced 128 metres apart. Width is the road half-width in metres. Each gap is a pair of longitudinal distances in metres, including the start and excluding the end. Keep launch and landing zones straight with enough space for acceleration after a reset.

## Speed and jump timing

1. Tap to make small steering corrections. Hold to reach full steering lock. The straight-line cruise speed is 216 km/h. Tap W or Up on the road to spend one of four charges for 1.15 seconds of boost. Release and tap again after the burst ends. Braking cancels the burst and raises the rear wing.
2. Jump during the final eight metres before a gap and land safely to earn 1.15 seconds of overdrive, reaching up to 317 km/h. The gold NOW cue marks this window when the estimated landing is safe.
3. M toggles sound. The engine and effects follow player 1. Audio is optional if no device is available.

The bundled Chakra Petch Bold Italic font is distributed under the SIL Open Font License in assets/OFL.txt. For a deterministic 20-second render, run the release binary with `--reel` from the project root. It writes 960x540 bottom-up RGB24 frames at 30 fps to stdout and mono 48 kHz float samples to target/motor.f32.

## Instruments and trails

Each view has a DreamRider-style gauge. The red sweep spans 0–360 km/h. The digits show horizontal speed, so a vertical drop cannot raise the reading. Four yellow blocks show boost charge. While on the road above 126 km/h without boost, charge returns at 0.16 cells per second. Follow the direction of a bend closely to recover 0.63 cells per second. Respawning preserves your remaining charge. The digit font in assets/Segment14.ttf comes from DreamRider's Data/Textures/NormalFont.ttf.

Engine ribbons respond to speed, acceleration, braking and overdrive. Inspired by Swoop, the white wingtip streaks respond to sideways velocity in the car's coordinate system and banking. A turn loads one wing more than the other. Each point remembers the conditions when emitted. Rival exhaust lasts up to 1.35 seconds, with the team colour returning behind the gold boost flare.


## Vehicle rendering

The renderer loads the embedded [Fastback GLB](assets/fastback.glb) with base colour, tangent normals, ambient occlusion, roughness and metalness. It drives the two doors, two lamps, steering, wing and gauge needles independently. The shader uses GGX highlights, Schlick Fresnel reflectance and a live cubemap. Each viewport captures the track, buildings, opponent and trails around its local car. Both cars in that viewport share a 128-pixel-per-face capture.

1. Choose Inspect on the car screen. Drag to orbit, scroll to zoom, or use the arrows and minus/equals. Press 1 or 2 for individual doors, O for both and H for lights. C cycles through cabin, stereo and exterior. The stereo and climate controls are decorative.
2. In a race, C switches between the chase camera and cockpit. H toggles the headlights. The camera and lights are shared in split screen.
3. See [asset build instructions](art/README.md) for the editable Blender master and runtime export. For studio renders run `blender -b art/Fastback.blend -P art/studio.py -- match bow front inside radio`. The outputs go to `target/studio/`.
4. Additional preview flags include `--map`, `--cars`, `--controls`, `--garage`, `--front`, `--interior`, `--console` and `--driver`. Use `--tour` for a silent 20-second inspection video stream in the same frame format as `--reel`.
