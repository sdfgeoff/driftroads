# OpenGL 3.3 renderer

## Changing the scene

1. Set `"sky": "polar"` alongside `name` in [tracks.json](../tracks.json). Every shipped course selects its own sky. The fallback for new courses is `sunset`.
2. Add colour presets in [skies.json](../skies.json). All entries are RGB triples except `sun`, which is a nonzero world-space direction. The horizon colour also controls distance fog. Rebuild after editing embedded assets.
3. Edit [sky.glsl](sky.glsl) to change the sky function itself. The [camera](sky.frag) and [vehicle reflections](vehicle.frag) use it. [Buildings and track geometry](../../src/render/course.rs) and the [showroom](studio.frag) are separate.

## Frame structure

[Programs](../../src/render/program.rs) links each vertex and fragment pair once and caches active uniforms. The loader expands three shared GLSL snippets from embedded text before compilation. Register new snippets there. The files use GLSL 330.

| Vertex layout | Fragment programs |
| --- | --- |
| [Stream](stream.vert) | [Sky](sky.frag), [studio](studio.frag), [world](world.frag), [flat geometry](flat.frag), [trail](trail.frag), [post-processing](post.frag), [HUD](hud.frag) |
| [Vehicle](vehicle.vert) | [Shaded car](vehicle.frag), [simplified car in reflections](probe.frag) |

Both vertex layouts also link to [depth only](depth.frag) for the shadow atlas.

Each viewport uses only its current render. Bloom uses mip levels of the current image. Trail geometry records past vehicle positions in the simulation. There is no prior-frame colour, depth, temporal filtering or denoising.

## Clustered forward lighting

1. [Vehicle loading](../../src/render/vehicle.rs) reads glTF `KHR_lights_punctual` spotlights. Their local −Z axis defines emission. The same hinge transform moves the lens and its light. Press H to toggle all headlights. The underbody lights follow the car's local down direction.
2. [Light binning](../../src/render/cluster.rs) divides each view into 16 × 9 tiles and 16 logarithmic depth slices. The CPU tests a light's range against each candidate cell and conservatively rejects cells outside its cone. This works on OpenGL 3.3 without compute shaders.
3. A packed R32UI texture on unit 7 stores an offset and count per cluster followed by light indices. Unit 8 holds four RGBA32F texels per light for position and range, direction and outer cosine, RGB intensity and inner cosine, then local up and a headlamp flag.
4. [Fragment lighting](cluster.glsl) locates the cell from viewport-relative pixel coordinates and camera depth. It evaluates only that list, with cone falloff and range-limited inverse-square attenuation. World surfaces, vehicle materials and the studio floor apply their own responses. Low beams use the car’s up vector to orient a wide foreground fan, a narrow hot spot and a stepped cutoff. Two rear lights use the mean positions of the left and right tail lens vertices. Braking intensifies both their emission and the light on the road.

## Race shadows

[The atlas pass](../../src/render/shadows.rs) runs once before drawing the viewports. One 2048 × 1536 depth texture on unit 9 holds four 512 × 512 sun regions and space for 32 spotlights at 256 × 256. Each car has a local sun region facing the map’s sun, so distant drivers keep the same texel density. Sun shadows fade out near the edges of the 88 metre region. Light order in the cluster data matches the spot tiles. Emitters exclude their own car from their shadow pass. Opaque car meshes and course geometry cast shadows. Glass, trails and showroom lights do not. Hardware depth comparisons filter inside each tile. Settings can skip the atlas pass entirely.

## Reflections

[The race probe](../../src/render/probe.rs) captures six 128 × 128 faces per car per frame. It includes the road, city, nearby unfinished rivals within 60 metres and their trails. Each capture excludes its own car. Geometry uses simplified colours during capture, so reflected light pools and recursive reflections are omitted.

All viewports share each vehicle’s cubemap. Rougher surfaces sample coarser mip levels. Alpha leaves room for the distant procedural sky, and Schlick Fresnel increases reflectance at grazing angles. Sky-only mode skips captures and keeps the procedural environment. The showroom instead uses analytic softboxes and a mirrored render of the car for the floor.
