# OpenGL 3.3 renderer

## Changing the scene

1. Run `DRIFTROADS_SKY=polar cargo run --release` to try the alternate sky. Omit the environment variable to use each course's own choice. A course can set `"sky": "polar"` alongside `name` in [tracks.json](../tracks.json). The default is `sunset`.
2. Add colour presets in [skies.json](../skies.json). All entries are RGB triples except `sun`, which is a nonzero world-space direction. The horizon colour also controls distance fog. Rebuild after editing embedded assets.
3. Edit [sky.glsl](sky.glsl) to change the sky function itself. The [camera](sky.frag) and [vehicle reflections](vehicle.frag) use it. [Buildings and track geometry](../../src/render/course.rs) and the [showroom](studio.frag) are separate.

## Frame structure

[Programs](../../src/render/program.rs) links each vertex and fragment pair once and caches active uniforms. The loader expands three shared GLSL snippets from embedded text before compilation. Register new snippets there. The files use GLSL 330.

| Vertex layout | Fragment programs |
| --- | --- |
| [Stream](stream.vert) | [Sky](sky.frag), [studio](studio.frag), [world](world.frag), [flat geometry](flat.frag), [trail](trail.frag), [post-processing](post.frag), [HUD](hud.frag) |
| [Vehicle](vehicle.vert) | [Shaded car](vehicle.frag), [simplified car in reflections](probe.frag) |

Each viewport uses only its current render. Bloom uses mip levels of the current image. Trail geometry records past vehicle positions in the simulation. There is no prior-frame colour, depth, temporal filtering or denoising.

## Clustered forward lighting

1. [Vehicle loading](../../src/render/vehicle.rs) reads glTF `KHR_lights_punctual` spotlights. Their local −Z axis defines emission. The same hinge transform moves the lens and its light. Press H to toggle all headlights. The underbody lights follow the car's local down direction.
2. [Light binning](../../src/render/cluster.rs) divides each view into 16 × 9 tiles and 16 logarithmic depth slices. The CPU tests a light's range against each candidate cell and conservatively rejects cells outside its cone. This works on OpenGL 3.3 without compute shaders.
3. A packed R32UI texture on unit 7 stores an offset and count per cluster followed by light indices. Unit 8 holds three RGBA32F texels per light for position and range, direction and outer cosine, then RGB intensity and inner cosine.
4. [Fragment lighting](cluster.glsl) locates the cell from viewport-relative pixel coordinates and camera depth. It evaluates only that list, with cone falloff and range-limited inverse-square attenuation. World surfaces, vehicle materials and the studio floor apply their own responses. Lights are unshadowed, so beams can pass through intervening objects.

## Reflections

[The race probe](../../src/render/probe.rs) captures six 128 × 128 faces at the local car each frame. It includes the road, city, nearby unfinished rivals within 60 metres and their trails. The local car is excluded. Geometry uses simplified colours during capture, so reflected light pools and recursive reflections are omitted.

All vehicles in that viewport share this cubemap. Rougher surfaces sample coarser mip levels. Alpha leaves room for the distant procedural sky, and Schlick Fresnel increases reflectance at grazing angles. Sharing the local probe approximates reflections on distant rivals. The showroom instead uses analytic softboxes and a mirrored render of the car for the floor.
