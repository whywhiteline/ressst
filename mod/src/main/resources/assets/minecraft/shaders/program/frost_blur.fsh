#version 150

uniform sampler2D DiffuseSampler;
uniform vec2 BlurDir;
uniform float Radius;

in vec2 texCoord;
in vec2 oneTexel;

out vec4 fragColor;

void main() {
    float sigma = max(Radius / 2.0, 0.5);
    vec3 sum = vec3(0.0);
    float total = 0.0;
    int r = int(Radius);
    for (int i = -r; i <= r; i++) {
        float w = exp(-float(i * i) / (2.0 * sigma * sigma));
        sum += texture(DiffuseSampler, texCoord + BlurDir * oneTexel * float(i)).rgb * w;
        total += w;
    }
    fragColor = vec4(sum / total, 1.0);
}
