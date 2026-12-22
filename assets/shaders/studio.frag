#version 330 core
out vec4 frag;
uniform vec4 screen;
uniform vec3 eye;
uniform mat4 inverseCamera;
uniform vec3 centre;
uniform mat4 view;
#include "cluster.glsl"
uniform sampler2D tex;

void main() {
    vec2 p = (gl_FragCoord.xy - screen.xy) / screen.zw;
    vec3 c;

    vec4 ray = inverseCamera * vec4(p * 2. - 1., .9, 1.);
    vec3 dir = normalize(ray.xyz / ray.w - eye);
    vec2 floorPos = eye.xz - centre.xz + dir.xz * (eye.y / max(-dir.y, .0001));
    float dist = length(floorPos * vec2(.84, .45));
    float pool = exp(-dist * dist * .088);
    float shadow = exp(-dist * dist * .75);
    float rim = exp(-abs(dir.y + .025) * 5.);
    float light = exp(-length((p - vec2(.72, .61)) * vec2(2., 2.6)));
    c = vec3(.022, .029, .063) + vec3(.15, .2, .31) * rim + vec3(.28, .39, .55) * light;
    vec3 deck = vec3(.053, .069, .12) + vec3(.22, .26, .33) * pool - vec3(.24, .265, .29) * shadow;
    deck += vec3(.0, .16, .22) * exp(-abs(dist - 1.) * 5.);

    if (dir.y < -.01) {
        vec3 hit = eye + dir * (eye.y / -dir.y);
        float depth = -(view * vec4(hit, 1.)).z;
        vec3 light = localLighting(hit, vec3(0., 1., 0.), -dir, depth, .6);
        deck += .46 * light / (light + vec3(12.));
    }
    float grain = fract(sin(dot(floor(floorPos * 160.), vec2(12.9, 78.2))) * 43758.54);
    deck += grain * .016;
    c = mix(c, deck, smoothstep(.015, .27, -dir.y));
    c += textureLod(tex, p, 3.3).rgb * .32;
    frag = vec4(c, 1.);
}
