// Shared by the camera and the distant reflection layer.
uniform vec3 zenith, horizon, sun, halo, lower, upper;
vec3 skyColor(vec3 dir) {
    vec3 axis = normalize(sun);
    float r = distance(dir, axis);
    float y = dir.y - axis.y;
    vec3 c = mix(zenith, horizon, exp(-abs(dir.y) * 4.4));
    c += halo * exp(-r * 8.);
    if (r < .137 && (y > 0. || fract((y - .018) * 70.) > .29))
        c = mix(lower, upper, smoothstep(-.135, .135, y));
    if (dir.y < -.15)
        c *= .24;
    if (dir.y > .08 && r > .14 &&
        fract(sin(dot(floor(dir * 480.), vec3(12.9898, 78.233, 45.32))) * 43758.54) > .998)
        c += .45;
    return c;
}
