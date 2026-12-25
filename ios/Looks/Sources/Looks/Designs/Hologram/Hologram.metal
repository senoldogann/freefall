#include "../Kit/Light.metal"

/// The ring as it hangs in the air: it leans toward whoever looks at it, and sways a little.
static float3 leaning(float3 at, float time) {
    float one = 0.86 + 0.10 * sin(time * 0.35), two = 0.42 + 0.22 * sin(time * 0.27 + 1.0);
    at.yz = float2(at.y * cos(one) - at.z * sin(one), at.y * sin(one) + at.z * cos(one));
    at.xy = float2(at.x * cos(two) - at.y * sin(two), at.x * sin(two) + at.y * cos(two));
    return at;
}

/// How far a place is from a ring that is laid out of thin layers of glass. The voice runs around it. `layer` tells where between two
/// layers the place is.
static float layered(float3 at, float time, float level, thread float &layer) {
    float around = atan2(at.y, at.x);
    float2 across = float2(length(at.xy) - 0.665, at.z);
    layer = cos(atan2(across.y, across.x) * 11 + 0.8 * sin(around * 2 + time * 0.3));
    float voice = level * (0.050 * sin(around * 5 - time * 5.0) + 0.025 * sin(around * 9 + time * 7));
    return length(across) - (0.232 + 0.013 * layer + voice);
}

/// "Hologram": a ring of lavender glass in many layers, which shows other colours from every side.
[[ stitchable ]] half4 hologram(float2 position, float4 box, float radius, float time, float level, half4 ground, float isDark) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    // it throws a coloured shadow, as glass does
    float2 fall = (at - float2(0.04, -1.16)) * float2(1.05, 5.4);
    float below = exp(-dot(fall, fall) * 1.2);
    half3 pool = mix(half3(0.42, 0.33, 0.70), film(0.60 + at.x * 0.34), 0.42h);
    float pooled = below * mix(0.42, 0.30, isDark) * (0.85 + 0.5 * level);
    half4 behind = half4(pool * half(pooled), half(pooled)) * half(veil(position, box, 30));
    if (length(at) > 1.10) { return behind; }

    float layer = 0, way = 0, near = 1;
    bool isHit = false;
    float3 start = float3(at, 1.1);
    for (int index = 0; index < 52 && way < 2.2; index++) {
        float field = layered(leaning(start - float3(0, 0, way), time), time, level, layer);
        near = min(near, field);
        if (field < 0.0035) { isHit = true; break; }
        way += max(field * 0.72, 0.006);
    }
    if (!isHit) { return behind; }
    float3 there = start - float3(0, 0, way);
    float2 tiny = float2(0.004, 0);
    float unused = 0;
    float here = layered(leaning(there, time), time, level, unused);
    float3 normal = normalize(float3(
        layered(leaning(there + tiny.xyy, time), time, level, unused), layered(leaning(there + tiny.yxy, time), time, level, unused), layered(leaning(there + tiny.yyx, time), time, level, unused)
    ) - here);
    // how much glass one looks through
    float thick = 0.03;
    for (int index = 0; index < 12; index++) {
        float field = layered(leaning(there - float3(0, 0, thick), time), time, level, unused);
        if (field > 0) { break; }
        thick += max(-field * 0.9, 0.025);
    }
    float facing = clamp(normal.z, 0.0, 1.0);
    float edge = pow(1 - facing, 1.7);
    half3 through = mix(ground.rgb, half3(0.16, 0.11, 0.30), half(isDark * 0.55)) * half3(exp(-thick * mix(float3(0.95, 1.20, 0.34), float3(0.5, 0.7, 0.1), isDark)));
    // the thinner the film looks, the farther its colour has gone round
    half3 hue = film(0.58 + 0.80 * facing + 0.35 * thick + 0.18 * normal.y + time * 0.03);
    half3 color = mix(through, hue * half(mix(0.96, 0.85, isDark)), half(0.20 + 0.52 * edge + 0.10 * level));
    // between two layers the light gets lost, and on their edges it stays
    color *= half(1 - 0.20 * smoothstep(-0.35, -1.0, layer));
    color += half3(half(0.16 * smoothstep(0.80, 1.0, layer)));
    float3 ray = reflect(float3(0, 0, -1), normal);
    float fresnel = 0.05 + 0.95 * pow(1 - facing, 3.4);
    color += half3(half(studio(ray) * (0.34 + 0.75 * fresnel)));
    color += half3(half(0.24 * smoothstep(0.35, 0.05, facing)));
    return half4(clamp(color, half3(0), half3(1)), 1);
}
