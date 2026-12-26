#include "../Kit/Light.metal"

/// The scratches of a brush that went from left to right.
static float brushed(float2 position) {
    float fine = hash(float2(floor(position.y * 1.7), floor(position.x / 210)));
    float wide = noise(float2(position.x / 95, position.y * 0.62)) * 0.6 + noise(float2(position.x / 28, position.y * 1.3)) * 0.4;
    return fine * 0.45 + wide * 0.55 - 0.5;
}

/// Dark titanium from edge to edge, with the light of a horizon that lies at `horizon`.
[[ stitchable ]] half4 titanium(float2 position, float4 box, half4 ground, half4 amber, float horizon) {
    float2 at = (position - box.xy) / box.zw;
    float grainy = brushed(position);
    float wide = exp(-pow((at.x - 0.30) / 0.42, 2.0));
    half3 color = ground.rgb * half(0.72 + 0.75 * wide * (1 - 0.35 * at.y) + 0.34 * grainy);
    color += half3(0.55, 0.60, 0.68) * half(max(grainy, 0.0) * 0.055 * wide);
    // the metal takes up the light, in streaks along the brush
    float away = fabs(at.y - horizon);
    color += amber.rgb * half(exp(-away / 0.075) * (0.10 + 0.17 * max(grainy + 0.25, 0.0)));
    return half4(color, 1);
}

/// "Titanyum Ufuk": the voice runs along the horizon.
[[ stitchable ]] half4 horizon(float2 position, float4 box, float line, float time, float level, half4 amber) {
    float2 at = float2((position.x - box.x) / box.z * 2 - 1, (position.y - box.y - line) / box.z * 2);
    float open = pow(max(1 - at.x * at.x, 0.0), 1.6);
    float swing = 0.012 + 0.17 * level;
    float wave = open * swing * (sin(at.x * 11 - time * 7) * 0.62 + sin(at.x * 23 + time * 11) * 0.26 + sin(at.x * 5.2 + time * 3.4) * 0.45);
    half3 color = half3(0);
    // the same wave again and again, each later and weaker, as if it lay deeper in the metal
    for (int index = 0; index < 4; index++) {
        float own = float(index);
        float away = at.y - wave * (1 - own * 0.27) * (index % 2 == 0 ? 1.0 : -1.0);
        float width = 0.0036 + 0.0014 * own;
        float strength = (1 - own * 0.24);
        color += mix(half3(1, 0.93, 0.76), amber.rgb, half(0.25 + 0.25 * own)) * half(strength * (beam(away, width) * 0.95 + exp(-fabs(away) / 0.030) * 0.26 + exp(-fabs(away) / 0.16) * 0.09) * smoothstep(1.02, 0.80, fabs(at.x)));
    }
    // the point where the sun is about to rise
    color += half3(1, 0.86, 0.60) * half(exp(-length(at * float2(1.0, 3.4)) / 0.16) * (0.34 + 0.5 * level));
    color *= half(veil(position, box, 40));
    float strength = clamp(float(max(max(color.r, color.g), color.b)), 0.0, 1.0);
    return half4(min(color, half3(1)), half(strength * 0.8));
}

/// A disc turned on a lathe: its light stands in wedges and does not turn with it.
[[ stitchable ]] half4 turnedDisc(float2 position, float4 box, float press) {
    float2 at = (position - box.xy - box.zw * 0.5) / (box.z * 0.5) * float2(1, -1);
    float distance = length(at) / 0.93;
    float pixel = 2.4 / box.z;
    float dark = shadow(at / 0.93, 1.0, 0.5) * 0.7;
    if (distance > 1 + pixel) { return half4(0, 0, 0, half(dark * smoothstep(1.075, 1.0, distance * 0.93 + 0.02))); }
    float2 outward = at / max(length(at), 1e-3);
    float angle = atan2(at.y, at.x);
    float groove = hash(float2(floor(distance * 62), 3)) - 0.5;
    float wedge = 0.62 * pow(fabs(cos(angle - 2.15)), 7.0) + 0.38 * pow(fabs(cos(angle - 0.55)), 12.0);
    float value = 0.105 + 0.36 * wedge + 0.045 * groove;
    float rim = smoothstep(0.90, 0.955, distance);
    value = mix(value, 0.24 + 0.55 * clamp(dot(outward, normalize(float2(-0.5, 0.85))), 0.0, 1.0), rim * 0.85);
    value *= 1 - 0.18 * press;
    half3 color = half3(0.93, 0.965, 1.02) * half(value);
    return half4(color + half(grain(position) / 160), 1) * half(smoothstep(1 + pixel, 1 - pixel, distance));
}
