#version 330 core
out vec4 frag;
in vec2 uv;
in vec3 rgb;
uniform sampler2D tex;
void main() {
    vec3 c = rgb;
    float alpha = 1.;
    if (uv.x < -5.5) {
        alpha = 1. - smoothstep(.18, 1., uv.x + 7.) * .98;
    } else if (uv.x < -2.) {
        vec2 d = uv + vec2(4., 0.);
        float radius = length(d);
        float angle = atan(d.x, -d.y);
        float index = (angle / 2.04 + 1.) * 25.;
        float nearest = clamp(round(index), 0., 50.);
        float major = 1. - step(.5, mod(nearest, 5.));
        float tick = max(abs(index - nearest) * .071 - .010,
                         abs(radius - (.85 - major * .032)) - .034 - major * .032);
        float aa = max(fwidth(radius), .006);
        float shape = 1. - smoothstep(-aa * .5, aa * .5, tick);
        float charge = rgb.r * 50.;
        float lit = step(nearest, charge) * step(.01, charge);
        float tip = step(abs(nearest - charge), .5) * lit;
        vec3 red = mix(vec3(.39, .042, .05), vec3(1., .104, .095), lit);
        c = vec3(.024, .012, .052) + red * .41 * exp(-max(tick, 0.) * 37.);
        c = mix(c, mix(red, vec3(1.), tip), shape);
        alpha = (1. - smoothstep(.78, 1., radius)) * (1. - smoothstep(.44, .60, d.y)) * .88;
        alpha = max(alpha, shape);
    } else
        alpha = uv.x < 0. ? .88 : texture(tex, uv).r;
    frag = vec4(c, alpha);
}
