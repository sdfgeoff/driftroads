#version 330 core
out vec4 frag;
in vec2 uv;
in vec3 rgb;

void main() {
    if (uv.y >= 2.) {
        vec2 offset = uv - vec2(0., 3.);
        float heat = max(0., 1. - dot(offset, offset));
        frag = vec4(rgb, heat * heat * heat);
        return;
    }
    vec3 c;
    float alpha;
    float edge = abs(uv.x);
    float t = uv.y;
    alpha = pow(max(0., 1. - t), 1.85) * exp(-edge * edge * 3.4);
    c = rgb * .74 + vec3(.37) * max(rgb.r, max(rgb.g, rgb.b)) * exp(-edge * edge * 24. - t * 10.);
    frag = vec4(c, alpha);
}
