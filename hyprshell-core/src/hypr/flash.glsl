#version 300 es
// Anti-flash: darkens the whole screen by up to three quarters, by how bright
// it is on average. Hyprland runs this over every finished frame.
precision highp float;

in vec2 v_texcoord;
uniform sampler2D tex;
out vec4 fragColor;

const int SIDE = 10;

void main() {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < SIDE * SIDE; i++) {
        sum += texture(tex, (vec2(i % SIDE, i / SIDE) + 0.5) / float(SIDE)).rgb;
    }
    float bright = dot(sum / float(SIDE * SIDE), vec3(0.2126, 0.7152, 0.0722));
    vec4 color = texture(tex, v_texcoord);
    fragColor = vec4(color.rgb * (1.0 - 0.75 * bright), color.a);
}
