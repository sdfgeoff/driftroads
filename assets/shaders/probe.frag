#version 330 core
out vec4 frag;
#include "surface.glsl"
void main() {
    vec4 color;
    vec3 base, emit;
    int kind;
    surface(color, base, emit, kind);
    frag = vec4(pow(base + emit, vec3(1. / 2.2)), 1.);
}
