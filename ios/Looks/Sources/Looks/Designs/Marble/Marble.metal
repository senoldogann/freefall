#include "../Kit/Light.metal"

/// The veins of marble: where two clouds that push each other are equal.
static float vein(float2 at, float seed) {
    float2 push = float2(clouds(at * 1.3 + seed), clouds(at * 1.3 + seed + 5.2));
    float field = clouds(at * 1.1 + push * 1.9 + seed * 2.1);
    return field;
}

static half3 stone(float2 at) {
    float wide = vein(at * 0.85, 1.7), thin = vein(at * 1.9 + 3.3, 4.1);
    half3 color = mix(half3(0.955, 0.945, 0.930), half3(0.905, 0.895, 0.885), half(smoothstep(0.35, 0.75, clouds(at * 1.4 + 2.0))));
    color = mix(color, half3(0.56, 0.56, 0.58), half(beam(wide - 0.50, 0.020) * 0.62 + beam(wide - 0.50, 0.075) * 0.24));
    color = mix(color, half3(0.66, 0.60, 0.52), half(beam(thin - 0.47, 0.009) * 0.50));
    return color;
}

/// How deep the bowl is that was cut into the slab, with a groove around it.
static float carved(float2 at, float level, float time) {
    float distance = length(at);
    float depth = 0.26 * smoothstep(0.86, 0.60, distance);
    depth += 0.075 * between(distance, 0.925, 1.0, 0.016);
    depth += level * 0.020 * sin(distance * 34 - time * 9) * smoothstep(0.62, 0.45, distance);
    return -depth;
}

/// "Mermer Sessizlik": the whole wall is one slab, and the voice is a bowl in it.
[[ stitchable ]] half4 marble(float2 position, float4 box, float radius, float time, float level, half4 gold) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float distance = length(at);
    float2 tiny = float2(0.004, 0);
    float here = carved(at, level, time);
    float2 slope = (float2(carved(at + tiny.xy, level, time), carved(at + tiny.yx, level, time)) - here) / tiny.x;
    float3 normal = normalize(float3(-slope * 0.95, 1));
    float deep = smoothstep(0.86, 0.60, distance);
    // the upper left edge keeps the light away from what lies below it
    float shade = deep * smoothstep(-0.05, 0.85, dot(at, normalize(float2(-0.48, 0.72))) + 0.05) * 0.34 + between(distance, 0.93, 0.995, 0.012) * 0.45;
    half3 color = lit(normal, mix(stone(at * 1.15), half3(0.96, 0.955, 0.945), 0.45h) * 1.07h, 0.42, shade * 0.55);
    // a hair of gold lies in the groove. It glows as loud as he speaks
    float line = beam(distance - 0.9625, 0.0075);
    float angle = atan2(at.x, at.y) / 6.28318 + 0.5;
    float run = 0.5 + 0.5 * cos(6.28318 * (angle - time * 0.22));
    half3 metal = gold.rgb * half(0.55 + 0.75 * pow(0.5 + 0.5 * cos(6.28318 * (angle * 2 - 0.15)), 3.0));
    color = mix(color, metal, half(line * 0.95));
    color += gold.rgb * half(exp(-fabs(distance - 0.9625) / 0.05) * level * 0.55 * (0.4 + 0.6 * run));
    // beyond the groove the slab behind it goes on
    float open = smoothstep(1.012, 0.998, distance);
    float cover = open * 1.0;
    return half4(clamp(color, half3(0), half3(1)) * half(cover), half(cover));
}

/// The slab without the bowl, for the whole screen.
[[ stitchable ]] half4 slab(float2 position, float4 box) {
    float2 at = (position - box.xy) / box.z * float2(1, -1);
    float2 square = (position - box.xy) / box.zw;
    half3 color = stone(at * 2.1 + 7.0);
    // light words need a quiet ground
    color = mix(color, half3(0.945, 0.937, 0.925), half(0.62));
    color *= half(1.02 - 0.10 * smoothstep(0.2, 1.1, length(square - float2(0.25, 0.1))));
    return half4(color + half(grain(position) / 200), 1);
}
