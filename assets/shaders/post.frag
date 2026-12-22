#version 330 core
out vec4 frag;
uniform vec4 screen;
uniform float rush;
uniform int studio;
uniform sampler2D tex;
void main() {
    vec2 p = (gl_FragCoord.xy - screen.xy) / screen.zw;
    vec3 c;
    vec2 d = p - .5;
    vec2 offset = d * dot(d, d) * rush * .044;
    c = texture(tex, p).rgb;
    for (int i = 1; i <= 4; i++)
        c += texture(tex, p - offset * (float(i) / 4.)).rgb;
    c *= .2;
    vec3 bloom = vec3(0.);
    for (int i = 0; i < 8; i++) {
        float a = float(i) * .785398;
        vec2 u = vec2(cos(a), sin(a)) / screen.zw;
        bloom += max(vec3(0.), textureLod(tex, p + u * 4., 2.).rgb - .32);
        bloom += max(vec3(0.), textureLod(tex, p + u * 13., 4.).rgb - .15) * .62;
    }
    if (studio == 1)
        c = (c + bloom * .033) * (1.035 - .38 * dot(d, d));
    else
        c = (c + bloom * .067) * (1.08 - .59 * dot(d, d));
    frag = vec4(c, 1.);
}
