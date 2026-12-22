in vec3 rgb;
in vec3 world;
in vec2 uv;
in vec3 normalWS;
in vec4 tangentWS;
in vec2 tc;
in vec3 glow;
flat in vec2 material;
uniform sampler2D albedoMap, normalMap, surfaceMap, aoMap, emissiveMap;
uniform vec4 driver;
uniform vec2 signals;
const vec3 team[4] =
    vec3[4](vec3(.03, .92, 1.), vec3(1., .014, .23), vec3(1., .58, .02), vec3(.33, 1., .12));
uniform int finish;
void surface(out vec4 color, out vec3 base, out vec3 emit, out int kind) {
    color = texture(albedoMap, tc);
    if (int(material.x + .5) == 7 && color.a < .35) discard;
    base = color.rgb * rgb;
    emit = glow * texture(emissiveMap, tc).rgb;
    kind = int(material.x + .5);
    if (kind == 8 || kind == 9) {
        float coverage = kind == 9 ? base.r : 1.;
        if (finish == 1)
            base = vec3(.82, .025, .09);
        if (finish == 2)
            base = vec3(.43, .76, .99);
        if (finish == 3)
            base = vec3(.98, .34, .015);
        if (finish != 0) base *= coverage;
    }
    if (kind == 1) {
        // Keep the paint texture and flake pattern across finishes.
        if (finish == 1)
            base = base.bgr * vec3(1., .27, .74);
        if (finish == 2)
            base = base.bbb * vec3(.49, .85, 1.);
        if (finish == 3)
            base = base.bbb * vec3(1., .38, .022);
    }
    if (kind == 2)
        emit *= smoothstep(.55, .95, driver.y);
    if (kind == 3)
        emit *= mix(.42, 1.85, signals.x);
    if (kind == 4)
        emit = mix(team[int(driver.x)], vec3(1., .51, .04), signals.y) * (.57 + driver.z * 3.);
    if (kind >= 10) {
        const int digits[10] = int[10](63, 6, 91, 79, 102, 109, 125, 7, 127, 111);
        int index = kind - 10;
        int digit = (int(driver.w) / (index < 7 ? 100 : index < 14 ? 10 : 1)) % 10;
        bool lit = (digits[digit] & (1 << (index % 7))) != 0;
        emit = lit ? vec3(.16, 2.1, 2.8) : vec3(.0, .015, .025);
    }
}
