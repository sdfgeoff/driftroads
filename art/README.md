# Driftroads vehicles

Each Blender file contains an editable vehicle, packed textures and a studio. The four siblings share the Fastback cockpit, door mechanisms, instruments and switchgear. The lamp carriers on Crossfire and Sundowner use the Fastback hinge design. The roof and spoilers are fixed on all four siblings.

| Master | Main triangles | Reflection triangles | Distinctive parts |
| --- | ---: | ---: | --- |
| [Fastback](Fastback.blend) | 39,285 | 6,646 | Active wing and pop-ups |
| [Longbow](Longbow.blend) | 49,589 | 7,092 | Induction vents, six rear claws, copper vanes |
| [Crossfire](Crossfire.blend) | 50,522 | 6,977 | Box wing, strakes, packed checker mask |
| [Revenant](Revenant.blend) | 42,051 | 7,090 | Crescent quarters, rear light pipes, four central outlets |
| [Sundowner](Sundowner.blend) | 50,982 | 7,658 | Hoop spoiler, wraparound lamp, oval exhausts |

Use the [approved sheets](../concepts/README.md) for styling. Construction references include the [Mustang tail panel](https://classiccardb.com/uploads/postfotos/1969-ford-mustang-mach-1-53568-miles-candyapple-red-fastback-351-cubic-inch-v8-m-5.jpg), [F40 wing supports](https://topclassiccarsforsale.com/uploads/photoalbum/1992-ferrari-f40-redred-usa-spec-only-193-miles-collector-showroom-kept-7.jpg), [XJ220 intake](https://img.cdn.dragon2000.net/C2587/U2429/IMG_70021-large.jpg) and [NSX tail and spoiler](https://upload.wikimedia.org/wikipedia/commons/b/bf/1991_Acura_NSX%2C_rear_right_%28Huntington%29.jpg).

## 06 Fastback Tuner

[Concept sheet](../concepts/06-fastback-tuner.png) · [Blender master](Fastback.blend) · [Shipped GLB](../assets/fastback.glb)

## Edit the car

Open `Fastback.blend` in Blender 5.2. The file contains the high-resolution model, textures, lights and cameras. It works with script execution disabled. Edit the meshes directly and save the file.

1. In the Outliner, expand **Fastback** for Exterior, Interior and Moving parts. The studio and cameras are separate. Press Numpad 0 to leave camera view. Use the Overlays button to show editing guides.
2. Use Material Preview or Rendered shading. In the Shader Editor, **Thread colour** controls stitching on the upholstery materials. **Weave scale** and **Carbon tint** control the Carbon finish. A packed 6144 × 6144 mask places the dash stitches, and a repeating 512 × 512 twill texture drives the carbon colour and relief. Preserve the UVs when adjusting those surfaces.
3. Scrub to a marker and press F12. The camera and lighting follow the timeline. The doors, lamps and wing open between frames 1 and 31, then close between 75 and 113. After the side view the lamps deploy separately.

| Frame | View |
| ---: | --- |
| 1 | Rear three-quarter |
| 31 | Doors open |
| 50 | Cabin |
| 64 | Radio |
| 75 | Front with doors and lamps open |
| 113 | Concept rear |
| 130 | Concept profile |
| 150 | Concept front with lamps raised |

The three reference cameras use the game comparison angles and horizontal framing. The studio renders at 16∶9 with extra vertical space around the car. In the game, `--match-rear`, `--match-side` and `--match-front` capture the current runtime model.

## Rear quarter

Under **Fastback → Exterior**, select **Rear quarter**. The editable half has 660 quads. Mirror creates the other side and Catmull–Clark subdivision smooths both sides at level 2 in the viewport and 3 in renders. The shoulder, belt crease, intake roll, throat and panel return have named vertex groups for selection in Edit Mode.

The intake vanes are a separate mirrored object. Check their ends and the small pink stripe on Bodywork after changing the aperture. Check frame 31 for door clearance and frames 113 and 130 for the rear and side highlights. The creased edges on the rear quarter control how the shoulder rolls into the bumper.

## Panel and trim details

1. Hide **Bonnet outer** to inspect the inner skin. The edge rolls down along the gaps to the two **Lamp aperture** meshes and the **Nose bridge**. Each **Lamp lid** moves with its lamp. The lens sits inside the opening in the carrier. Check the lower apron against the well floor with the lamp down and the front lip at frame 16. Check the shut lines at frame 1 and the wells at frame 75.
2. Each **Hemmed skin** wraps into its hinge and latch returns. The opening around **Flush release** is part of the door mesh. Check **Side graphics** after reshaping the door.
3. **Drop glass** has rounded corners and a Solidify modifier. The **Belt scraper** moves with the door. The **Division channel** and upper seals stay on the body.
4. Each **Backrest** and **Squab** has a continuous subdivision cage. Preserve the **Sew lines** UVs for the packed **Seat double stitch** texture on **Seat leather** and **Seat suede**.
5. Check **Wing foil** against the pivots at frames 1 and 31. Hide **Tail light cover** to reach the segmented lamps.
6. **Tempered tips** uses a UV gradient for the heat tint. The grooves are recessed into the barrel. The two **Outlet reflection** and two **Inside bounce** area lights belong to the studio. They are linked to the metal tips and should stay out of exports.
7. The steering rim, rocker legends, pedal tread, indicator prisms, radiator fins and headlamp fluting have packed texture maps. The wheel stitching runs around the existing rim UV seam. Preserve the UVs when changing these parts.

### Construction references

The design follows the concept sheet. These photos and sections informed how parts meet.

1. [NSX bonnet and pop-up lamp openings](https://rmsothebys.com/auctions/0120/lots/r0143-1991-acura-nsx/) and [Testarossa intake and quarter glass](https://rmsothebys.com/auctions/lf15/lots/r135-1985-ferrari-testarossa-monospecchio/)
2. [Frameless window seal sections](https://www.jishulink.com/post/1896682) and [door handle details](https://www.topgear.com/car-news/list/top-gears-top-9-door-handles-edition)
3. [NSX seat upholstery](https://collectingcars.com/for-sale/1991-honda-nsx-9) and [centre stack](https://carsandbids.com/auctions/K17dWMv2/1991-acura-nsx)
4. [Wing mounts and end plates](https://motoiq.com/lucy-in-the-sky-with-diamonds-bbis-autosports-pikes-peak-porsche-911-turbo/8/)
5. [Shift boot](https://toprankglobal.jp/stockdetail/97670/1991%20Honda%20NSX), [pedal covers](https://www.rspeed.net/product_p/nc0-5145.htm) and [paddle shape](https://www.4starclassics.com/for-sale/ferrari-360-challenge-stradale-for-sale-2/)
6. [Adjustable brackets](https://orranje.co.uk/product/orranje-g-wing-adjustable-kit), [front lamp lenses](https://titchauto.com/products/1986-ferrari-mondial-3-2) and [mirror bases](https://www.rzcreweurope.com/products/evs-tuning-carbon-gtlm-aero-mirrors-silver-honda-nsx-na1-na2-evs-nsx-gtlm-01s00)

## Moving parts

**Body seals and channels** stays fixed when the doors open. Each door carries its **Moulded door lining** and **Door fittings**. Each **Lamp** carries its **Twin headlamps**. Check frame 16 for partial travel and frame 31 for the fully open pose.

## Runtime export

The Blender file stays editable. The exporter runs in a fresh background process for each level and never saves the scene. Use Blender 5.2 with NumPy and Pillow available in Blender’s Python. From the repository root run

```sh
set -e
car=Longbow
for level in high low; do
    blender -b "art/$car.blend" -Y --python-exit-code 1 -P art/export_car.py -- "$level"
done
stem=$(printf '%s' "$car" | tr '[:upper:]' '[:lower:]')
cp "target/game/$stem.glb" "target/game/$stem-lod.glb" assets/
python3 art/verify.py && cargo test
```

1. **Main** uses the larger mesh. Cycles bakes material colour variation, tangent normals, roughness variation and ambient occlusion at 2048² on the reduced geometry. The exporter transfers shading normals from the body surfaces and draws the instrument and console markings onto a 1024² cutout sheet. The game supplies the speed digits.
2. **Reflection and distance** uses the smaller mesh. Opaque windows hide the omitted interior. It uses material factors without image textures. Reflections always use this mesh. Camera and shadow passes switch at 24 pixels per metre or below.
3. **Editing** depends on object and material names. On the four newer cars, the mesh object custom property `triangles` gives the main and reflection budgets. Zero omits the part. Review the shared budgets and panel exceptions in `export_car.py` after renaming parts. Changes to the console layout may require updating the legend projection. Check the in-game dashboard and trail origins after moving the instruments, exhausts or wing.

## Pivot conventions

Metres in glTF use +Y up and +Z towards the nose. Blender coordinates map as (x, −z, y) from the source. Nodes have local origins at the actual hinges. Angles below are rotations about glTF axes from the closed pose.

| Node | Axis | Demonstration angle |
| --- | --- | --- |
| Door.L / Door.R | Y | +62° / −62° |
| Lamp.L / Lamp.R | X | −28° |
| Wing | X | +19° |
| Steering | Z | −28° through +28° |
| Needle.L / Needle.R | Z | −114° |

The lamp lids follow the hood profile. The projector lights aim down 29° in the parked pose. The verification script checks the deployed 1° downward beam using the light and hinge rotations.

The exporter also places two red tail spots at the mean positions of the left and right `Tail` lens vertices and a downward underbody spot. Tail geometry must have baked transforms at the scene root. The GLB uses standard `KHR_lights_punctual` colour, intensity, range and cone values. Light `extras` specify the role and shadow resolution, for example `{"role":"tail","shadowResolution":0}`. Valid resolutions are 0 (off), 64, 128 and 256. The shipped cars use 256 for `headlamp`, 0 for both `tail` and `underglow`. Underglow reaches 2 metres. The game multiplies tail intensity by 7.5 under braking and tints underglow by player colour. A `generic` spot has no special behaviour.
