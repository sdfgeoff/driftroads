#version 330 core
layout(location = 0) in vec3 pos;
layout(location = 1) in vec3 color;
uniform mat4 matrix;
layout(location = 2) in vec2 attrib;
out vec2 uv;
out vec3 world;
out vec3 rgb;
void main() {
    rgb = color;
    world = pos;
    uv = attrib;
    gl_Position = matrix * vec4(pos, 1.);
}
