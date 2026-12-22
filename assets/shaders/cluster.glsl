// CPU-built offset/count pairs and packed light indices. All coordinates
// are relative to this viewport, including in the four-player layout.
uniform usampler2D lightIndices;
uniform sampler2D lightData;
uniform vec4 grid;
uniform float sliceScale;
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
        float fade = 1. - f * f;
        float nl = max(dot(normal, L), 0.);
        float spec = pow(max(dot(reflect(-L, normal), V), 0.), mix(100., 8., roughness));
        sum += power.rgb * (beam * fade * fade * nl * (1. + spec * 2.) / max(0.25, d2));
    }
    return sum;
}
