// CPU-built offset/count pairs and packed light indices. All coordinates
// are relative to this viewport, including in the four-player layout.
uniform usampler2D lightIndices;
uniform sampler2D lightData;
uniform vec4 grid;
uniform float sliceScale;
uniform sampler2DShadow shadowAtlas;
uniform bool hasShadows;
uniform int sunIndex;
uniform mat4 shadowMatrix[36];

// Tile coordinates match render/shadows.rs. Keep comparison filtering inside
// each tile, fading the local sun region back to daylight at its boundary.
float visibility(int i, vec3 position) {
    if (!hasShadows) return 1.;
    float size = 2.;
    if (i >= 4) {
        size = texelFetch(lightData, ivec2(4, i-4), 0).x / 256.;
        if (size == 0.) return 1.;
    }
    vec4 clip = shadowMatrix[i] * vec4(position, 1.);
    if (clip.w <= 0.) return 1.;
    vec3 p = clip.xyz / clip.w * .5 + .5;
    if (any(lessThan(p, vec3(0.))) || any(greaterThan(p, vec3(1.)))) return 1.;
    vec2 origin = i < 4 ? vec2(i * 2, 4) : vec2((i-4)%8, (i-4)/8);
    vec2 uv = (origin + clamp(p.xy * size, .003, size-.003)) / vec2(8.,6.);
    float lit = texture(shadowAtlas, vec3(uv, p.z - (i < 4 ? .00008 : .000012)));
    vec2 edge = abs(p.xy - .5);
    return mix(lit, 1., smoothstep(.42, .5, max(edge.x,edge.y)));
}

// Low beam in the car's frame. A broad foreground fan, a far hot spot
// and a stepped cutoff that rises toward the shoulder.
float lowBeam(vec3 ray, vec3 axis, vec3 up) {
    vec3 right = normalize(cross(up, axis));
    vec2 q = vec2(dot(ray,right), dot(ray,cross(axis,right))) / max(.001,dot(ray,axis));
    float cutoff = .012 + .035 * smoothstep(.01,.12,q.x);
    float core = exp(-dot(q*q,vec2(82.,470.)));
    float fan = exp(-dot(q*q,vec2(9.,34.)));
    return (.48 * fan + 2.7 * core) * (1. - smoothstep(cutoff-.008,cutoff+.008,q.y));
}
int word(int i) {
    int stride = textureSize(lightIndices, 0).x;
    return int(texelFetch(lightIndices, ivec2(i % stride, i / stride), 0).r);
}
vec3 localLighting(vec3 position, vec3 normal, vec3 V, float depth, float roughness) {
    ivec2 tile = ivec2(
        clamp(floor((gl_FragCoord.xy - screen.xy) / screen.zw * grid.xy), vec2(0.), grid.xy - 1.));
    int slice = int(clamp(floor(log(max(depth / grid.w, 1.)) * sliceScale), 0., grid.z - 1.));
    int header = 2 * ((slice * int(grid.y) + tile.y) * int(grid.x) + tile.x);
    int start = word(header), count = word(header + 1);
    vec3 sum = vec3(0.);
    for (int i = 0; i < count; i++) {
        int id = word(start + i);
        vec4 source = texelFetch(lightData, ivec2(0, id), 0);
        vec3 delta = source.xyz - position;
        float d2 = dot(delta, delta);
        float f = d2 / (source.w * source.w);
        if (f >= 1.)
            continue;
        vec3 L = delta * inversesqrt(max(d2, .0001));
        vec4 cone = texelFetch(lightData, ivec2(1, id), 0);
        vec4 power = texelFetch(lightData, ivec2(2, id), 0);
        float beam = cone.w < 0. ? 1. : smoothstep(cone.w, power.w, dot(-L, cone.xyz));
        if (beam <= 0.) continue;
        vec4 basis = texelFetch(lightData, ivec2(3, id), 0);
        if (basis.w > .5) beam *= lowBeam(-L, cone.xyz, basis.xyz);
        beam *= visibility(4 + id, position);
        float fade = 1. - f * f;
        float nl = max(dot(normal, L), 0.);
        float spec = pow(max(dot(reflect(-L, normal), V), 0.), mix(100., 8., roughness));
        sum += power.rgb * (beam * fade * fade * nl * (1. + spec * 2.) / max(0.25, d2));
    }
    return sum;
}
