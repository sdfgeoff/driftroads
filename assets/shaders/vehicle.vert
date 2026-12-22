#version 330 core
layout(location = 0) in vec3 pos;
layout(location = 1) in vec3 color;
uniform mat4 matrix;
layout(location = 2) in vec2 attrib;
out vec2 uv;
out vec3 world;
out vec3 rgb;
layout(location = 3) in vec3 normal;
layout(location = 4) in vec2 st;
layout(location = 5) in vec3 emission;
layout(location = 6) in vec3 controls;
layout(location = 7) in vec4 tangent;
out vec3 normalWS;
out vec4 tangentWS;
out vec2 tc;
out vec3 glow;
flat out vec2 material;
uniform mat4 pose[9];

void main() {
    rgb = color;
    uv = attrib;
    world = pos;

    mat4 model = pose[int(controls.x)];
    world = (model * vec4(pos, 1.)).xyz;
    normalWS = mat3(model) * normal;
    tangentWS = vec4(mat3(model) * tangent.xyz, tangent.w);
    glow = emission;
    tc = st;
    material = controls.yz;
    gl_Position = matrix * vec4(world, 1.);
}
