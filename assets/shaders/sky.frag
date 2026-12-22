#version 330 core
out vec4 frag;
uniform vec4 screen;
uniform vec3 eye;
uniform mat4 inverseCamera;
#include "sky.glsl"
void main() {
    vec2 p = (gl_FragCoord.xy - screen.xy) / screen.zw;
    vec4 ray = inverseCamera * vec4(p * 2. - 1., .8, 1.);
    frag = vec4(skyColor(normalize(ray.xyz / ray.w - eye)), 1.);
}
