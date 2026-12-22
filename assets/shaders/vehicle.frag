#version 330 core
out vec4 frag;
uniform vec4 screen;
#include "surface.glsl"
#include "sky.glsl"
#include "cluster.glsl"
uniform int cabin, studio;
uniform samplerCube probe;
uniform bool dynamicProbe;
uniform vec3 eye;
vec3 softboxes(vec3 r, float rough) {
    float blur = .018 + rough * .24;
    float overhead = smoothstep(.42 - blur, .42 + blur, r.y) * (.42 + .48 * r.y);
    float strip = 1. - smoothstep(.028, .029 + blur, abs(r.y - .31 + .11 * r.x));
    float edge = 1. - smoothstep(.015, .02 + blur, abs(r.y - .62 - .28 * r.z));
    float lower = exp(-abs(r.y + .2) * 9.);
    float rim = smoothstep(.63, .96, -r.x);
    return vec3(.067, .079, .16) + vec3(.66, .77, 1.1) * overhead +
           (vec3(2.35, 2.6, 3.2) * strip + vec3(1.2, 1.35, 1.65) * edge) * (1. - rough * .68) +
           vec3(.05, .18, .42) * lower + rim * vec3(.25, .14, .22);
}
vec3 fresnel(vec3 f0, float cosine) { return f0 + (1. - f0) * pow(1. - clamp(cosine, 0., 1.), 5.); }
vec3 direct(vec3 n, vec3 v, vec3 l, vec3 base, vec3 f0, float rough, float metal) {
    vec3 h = normalize(l + v);
    float nl = max(dot(n, l), 0.);
    float nv = max(dot(n, v), .001);
    float nh = max(dot(n, h), 0.);
    float a = rough * rough;
    float d = nh * nh * (a * a - 1.) + 1.;
    float D = a * a / (3.14159 * d * d);
    float k = (rough + 1.) * (rough + 1.) * .125;
    float vis = .25 / ((nl * (1. - k) + k) * (nv * (1. - k) + k));
    vec3 F = fresnel(f0, dot(h, v));
    return nl * ((1. - F) * (1. - metal) * base / 3.14159 + F * D * vis);
}

void main() {
    vec4 color;
    vec3 base, emit;
    int kind;
    surface(color, base, emit, kind);
    float alpha = 1.;
    vec3 n = normalize(normalWS);
    vec3 v = normalize(eye - world);
    vec3 tn = texture(normalMap, tc).xyz * 2. - 1.;
    if (abs(tangentWS.w) > .5) {
        vec3 t = normalize(tangentWS.xyz - n * dot(n, tangentWS.xyz));
        n = normalize(mat3(t, cross(n, t) * tangentWS.w, n) * tn);
    }
    if (dot(n, v) < 0.)
        n = -n;
    bool glass = kind == 6;
    vec3 orm = texture(surfaceMap, tc).rgb;
    float ao = texture(aoMap, tc).r;
    float rough = clamp(uv.x * orm.g, .075, 1.);
    float metal = uv.y * orm.b;
    vec3 f0 = mix(vec3(.04), base, metal);
    vec3 r = reflect(-v, n);

    vec3 env;
    if (studio == 1)
        env = softboxes(r, rough);
    else {
        vec4 reflected = dynamicProbe ? textureLod(probe, r, rough * 5.) : vec4(0.);
        vec3 distant = mix(skyColor(r), horizon, rough * .55);
        env = distant * (1. - .87 * reflected.a) + reflected.rgb * (.65 + 3.5 * reflected.rgb);
    }
    vec3 F = fresnel(f0, dot(n, v));
    vec3 linear =
        (base * (.24 + .44 * max(n.y, 0.)) * (1. - metal) + env * F * (1. - rough * .63)) * ao;
    linear +=
        vec3(2., 1.48, 1.7) * direct(n, v, normalize(vec3(.52, .78, .24)), base, f0, rough, metal);
    linear +=
        vec3(.44, .92, 1.8) * direct(n, v, normalize(vec3(-.8, .45, -.3)), base, f0, rough, metal);
    if (studio == 0) {
        linear += visibility(sunIndex,world) * vec3(2.6,1.8,1.4) *
                  direct(n,v,normalize(sun),base,f0,rough,metal);
    }
    if (kind == 1) {
        float stripe = exp(-abs(r.y - .42 - .13 * r.x) * 27.);
        linear += env * fresnel(vec3(.04), dot(n, v)) * .42 + stripe * vec3(.27, .35, .55);
    }
    if (glass) {
        alpha = cabin == 1 ? .06 : min(.96, material.y * color.a + .64 * F.r);
        linear += env * F * .6;
    }

    if (studio == 0) {
        vec3 incident = localLighting(world, n, v, 1. / gl_FragCoord.w, rough);
        linear += incident / (12. + incident) * (.08 + base * .85);
    }
    linear += emit;
    frag = vec4(pow(linear / (1. + linear), vec3(1. / 2.2)), alpha);
}
