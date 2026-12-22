#version 330 core
out vec4 frag;
in vec3 rgb;
void main() { frag = vec4(rgb, 1.); }
