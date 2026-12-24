#version 330 core
out vec4 frag;
in vec2 uv;
in vec3 rgb;
uniform vec4 screen;
in vec3 world;
uniform vec3 eye, horizon, sun;
#include "cluster.glsl"
void main() {
    vec2 p = (gl_FragCoord.xy - screen.xy) / screen.zw;
    vec3 c = rgb;
    if (uv.x > 1.5) {
        // Five forward chevrons with a hot core, amber falloff and side rails.
        float x = abs(uv.x - 2.5) * 2.;
        float phase = uv.y * 5. + .45 * x;
        float d = abs(fract(phase - .2) - .5);
        float aa = clamp(fwidth(phase) * .55, .005, .24);
        float arrow = (1. - smoothstep(.15-aa, .15+aa, d))
            * (1. - smoothstep(.76, .84, x)) * step(.025, uv.y) * step(uv.y, .97);
        float rail = smoothstep(.87, .91, x) * (1. - smoothstep(.96, 1., x));
        vec3 amber = vec3(1., .32, .015);
        c = vec3(.23,.055,.055) + amber * .58 * exp(-5. * d);
        c = mix(c, vec3(1., .89, .37), arrow) + rail * amber;
    } else if (uv.x > 0.5 && rgb.r < .2) {
        float grain = fract(sin(dot(floor(world.xz * vec2(7, 60)), vec2(74.1, 43.7))) * 417.4);
        float gloss = exp(-abs(p.x - .57) * 12.) * (.4 + .6 * grain);
        c += vec3(.33, .063, .086) * gloss + vec3(.01, .02, .048) * grain;
    } else if (world.y > 1. && rgb.r < .15) {
        c += vec3(.08, .02, .12) * exp(-abs(world.y) * .055);
    }
    vec3 n = normalize(cross(dFdx(world), dFdy(world)));
    vec3 v = normalize(eye - world);
    if (dot(n, v) < 0.)
        n = -n;
    float depth = 1. / gl_FragCoord.w;
    vec3 light = localLighting(world, n, v, depth, .52);
    float daylight = visibility(sunIndex, world) * max(dot(n,normalize(sun)),0.);
    c += daylight * vec3(.13,.084,.062) * (.35 + rgb);
    // Keep the hazard stripes legible even at the centre of a beam.
    float response = uv.x > .5 ? .35 : .15;
    c += sqrt(light / (light + vec3(8.))) * (response + rgb * .78);
    frag = vec4(mix(c, horizon, smoothstep(30., 265., depth)), 1.);
}
