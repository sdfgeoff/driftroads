# 06 Fastback Tuner

[Three-view reference](../concepts/06-fastback-tuner.png) · [Editable master](Fastback.blend) · [Runtime model](../assets/fastback.glb)

## Inspect

1. Open `Fastback.blend` in Blender 5.2. The current high-resolution master uses editable materials without baked texture maps. Use Material Preview or Rendered shading. The file includes a basic studio and an editable assembly grouped by component.
2. Scrub the 30 fps timeline from frame 1 to 121. Frame 1 is the closed rest pose. The doors, lights and wing deploy by frame 31, stay open through frame 75, and return by frame 113. The steering wheel and instrument pointers have demonstration motions.
3. For a separate lighting rig and higher-resolution views, see `studio.py`. The procedural build does not require the studio script.
4. The game file is a self-contained glTF binary from the previous shape pass. The wing and trail sockets still use the previous hinge position. It has 60,602 triangles, one static assembly and eight independently animated rigid pivots. The Rust renderer can drive those pivots directly from game state. The master uses 219,437 mesh triangles plus lettering, finer surface sampling, dashboard digits and additional small details. The runtime draws its own speed readout.

## Compare silhouettes

To rebuild the high-resolution model and render the three matching views without generating texture maps or exporting a game asset, run these commands from the repository root. Save manual edits separately before regenerating the master.

```sh
blender -b --factory-startup --python-exit-code 1 -P art/fastback.py -- master
blender -b art/Fastback.blend --python-exit-code 1 -P art/studio.py -- ref-rear ref-side ref-front
```

The three PNGs appear under `target/studio/`. The front view raises the headlamps while the doors stay closed.

For the runtime model, run `bash art/compare.sh` from the project root with ImageMagick installed. The output in `target/fastback-comparison.jpg` stacks concept 06 above three game renders. Each view uses a fixed perspective lens with a shifted centre and uniform pixel scale. The views were fitted independently using the lamp centres, panel joints, mirrors and extremities. The painted views differ slightly in perspective. Keep the cameras fixed between model revisions.

| Capture | Azimuth from rear | Elevation | Image size |
| --- | ---: | ---: | ---: |
| `--match-rear` | 38.87° | 1.65° | 1774 × 580 |
| `--match-side` | 88.54° | 0.30° | 973 × 307 |
| `--match-front` | 154.06° | 2.18° | 801 × 307 |

## Optional textured builds

The generator uses Blender 5.2's Python environment with NumPy, Pillow and SciPy. Run from the repository root. Save any manual edits separately before rebuilding because the commands regenerate both deliverables from the parametric source. The runtime is a lower-resolution evaluation of those same surface definitions. It does not automatically inherit hand edits in the Blender file.

```sh
blender -b --factory-startup --python-exit-code 1 -P art/fastback.py -- maps
blender -b --factory-startup --python-exit-code 1 -P art/fastback.py -- game maps
python3 art/verify.py
```

1. Add `show` to render rear, front, open door, profile, cockpit and low views under `target/vehicle/`. Add `quick` to reduce render resolution and samples.
2. Omit `maps` for geometry checks. A game build without maps writes `target/vehicle/preview.glb`. The optional `cached` switch reuses local ambient occlusion data and is only appropriate when geometry and UV layout are unchanged.
3. The runtime export runs `tangents.py` to synthesize a perpendicular tangent at any vertex where a collapsed UV derivative leaves a zero vector. All other tangent directions and signs are preserved.
4. `verify.py` reads the game file using Python's standard library. It checks packed maps, factors, indices, vertex attributes, pivots and animated rotations.

## Vehicle lighting

The Fastback and prototype exporters both run [headlights.py](headlights.py) on fresh GLBs. Each primitive with a material name beginning with `Headlight` gets a child spot at the forward edge of its bounds. Lens mesh rotations must be baked into the vertices before export. The spot shares its parent hinge and aims one degree down at full deployment. Each car has 4,800 cd of peak intensity split between its two or four emitters.

## Cockpit

`cockpit.py` builds the dashboard, binnacle, centre stack, transmission tunnel, column and wheel. The curved brow and separate instrument recess draw on [Porsche’s 992 instrument layout](https://newsroom.porsche.com/en/2019/products/porsche-911-rev-counter-analogue-eight-generations-992-timeless-machine-valencia-16966.html). The audio and climate modules use a mix of preset keys, rotary dials and inset displays inspired by [this NSX cockpit](https://www.luxsport.com/galleria_images/203/203_p19_l.jpg) and [Porsche Classic audio controls](https://newsroom.porsche.com/en_US/products/porsche-classic-communication-management-infotainment-systems-classic-cars-22327.html). All labels and fittings are generated geometry. The radio and climate controls are decorative. The game drives the steering wheel, speedometer and boost gauge. The runtime lettering is oriented for the game's forward-facing camera.

## Materials

`maps.py` unwraps each build separately. When requested, the master uses a 3072 × 3072 atlas and the game uses 2048 × 2048. After unwrapping, `seams.py` projects stitch paths onto the upholstery and writes them into albedo, roughness and normal relief. Both builds omit stitch geometry. Preview PNGs and bake caches are disposable. Albedo carries surface detail in sRGB and multiplies each finish's base colour. The linear normal map uses tangent-space relief for clearcoat, carbon weave, brushed metal and textured upholstery. The linear ORM map stores Cycles-baked ambient occlusion in red, roughness in green and metallic response in blue. The latter two multiply the material's scalar factors. Glass uses transparent material settings. Lamps, telltales and the neon graphics use emissive materials so their intensity and colour can be controlled independently.

## Pivot conventions

Metres in glTF use +Y up and +Z towards the nose. Blender coordinates map as (x, −z, y) from the source. Nodes have local origins at the actual hinges. Angles below are rotations about glTF axes from the closed pose.

| Node | Axis | Demonstration angle |
| --- | --- | --- |
| Door.L / Door.R | Y | +62° / −62° |
| Lamp.L / Lamp.R | X | −28° |
| Wing | X | +19° |
| Steering | Z | −28° through +28° |
| Needle.L / Needle.R | Z | −114° |

The lamp lids follow the hood profile. The projector normals are angled down 29° in the parked pose, leaving a 1° downward beam after deployment. The verification script measures that angle from the exported lens normals and animation quaternions.


The exporter also places two red tail spots at the mean positions of the left and right `Tail` lens vertices and a downward underbody spot. Tail geometry must have baked transforms at the scene root. The GLB uses standard `KHR_lights_punctual` colour, intensity, range and cone values. Light `extras` specify the role and shadow resolution, for example `{"role":"tail","shadowResolution":0}`. Valid resolutions are 0 (off), 64, 128 and 256. The shipped cars use 256 for `headlamp`, 0 for both `tail` and `underglow`. Underglow reaches 2 metres. The game multiplies tail intensity by 7.5 under braking and tints underglow by player colour. A `generic` spot has no special behaviour.
