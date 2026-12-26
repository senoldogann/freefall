#include "../Kit/Light.metal"

/// How high a strand of the ribbon stands at `x`, -1...1.
static float strand(float x, float seed, float time, float level) {
    float open = pow(max(1 - x * x, 0.0), 1.4);
    float swing = 0.13 + 0.24 * level;
    return open * swing * (sin(x * 3.6 + seed * 1.35 + time * (1.2 + seed * 0.12)) + 0.45 * sin(x * 7.1 - seed * 2.1 - time * 1.9)) ;
}

/// "Obsidyen Çekirdek": a stone of black glass with a ribbon of sound burning inside it.
[[ stitchable ]] half4 obsidian(float2 position, float4 box, float radius, float time, float level) {
    float2 middle = box.xy + box.zw * 0.5;
    float2 at = (position - middle) / radius * float2(1, -1);
    // a cube whose corners have been ground round
    float power = 3.6;
    float2 folded = pow(abs(at), float2(power));
    float distance = pow(folded.x + folded.y, 1 / power);
    float pixel = 1.3 / radius;
    float2 fall = at - float2(0.0, -1.24);
    float pool = exp(-dot(fall * float2(0.95, 4.4), fall * float2(0.95, 4.4)) * 1.5);
    half3 spill = mix(half3(0.55, 0.22, 0.95), half3(0.08, 0.72, 0.88), half(smoothstep(-0.7, 0.7, at.x)));
    half4 behind = half4(spill * half(pool * (0.20 + 0.5 * level)), half(pool * 0.25)) * half(veil(position, box, 46));
    if (distance > 1 + pixel) { return behind; }

    float edge = min(distance, 0.9995);
    float slope = pow(edge, 5.0) * pow(max(1 - pow(edge, 6.0), 1e-4), -0.62);
    float2 outward = normalize(pow(abs(at) + 1e-4, float2(power - 1)) * sign(at));
    float3 normal = normalize(float3(outward * slope * 0.75, 1));
    // the ribbon lies deep in the stone, so that the round edges bend it
    float2 seen = at - normal.xy * 0.42 * (1 - normal.z * 0.5) + float2(0, 0.34);
    half3 light = half3(0);
    half3 colors[3] = { half3(0.66, 0.36, 1.0), half3(0.10, 0.80, 0.98), half3(1.0, 0.36, 0.72) };
    for (int index = 0; index < 3; index++) {
        float own = float(index);
        float x = seen.x / 0.92;
        float near = 1e3, veiled = 0;
        // each colour is a sheet between two lines and not only a line
        float top = strand(x, own * 1.7, time, level), low = strand(x, own * 1.7 + 0.75, time, level);
        near = min(fabs(seen.y - top), fabs(seen.y - low));
        float within = step(min(top, low), seen.y) * step(seen.y, max(top, low));
        veiled = within * (0.16 + 0.20 * fabs(seen.y - low) / (fabs(top - low) + 0.02));
        float ends = smoothstep(1.02, 0.72, fabs(x));
        light += colors[index] * half((beam(near, 0.010) * 1.1 + beam(near, 0.05) * 0.34 + exp(-near / 0.16) * 0.16 + veiled) * ends * (0.8 + 0.7 * level));
    }
    half3 stone = half3(0.013, 0.012, 0.020) + half3(0.035, 0.030, 0.055) * half(smoothstep(1.0, -0.6, dot(at, normalize(float2(0.5, -0.8)))));
    float3 ray = reflect(float3(0, 0, -1), normal);
    float fresnel = 0.05 + 0.95 * pow(1 - normal.z, 3.2);
    float shine = studio(ray) * (0.10 + 0.95 * fresnel);
    float rim = smoothstep(0.93, 0.992, distance) * (0.10 + 0.55 * smoothstep(-0.1, 0.9, dot(outward, normalize(float2(-0.55, 0.83)))));
    half3 color = stone + light + half3(0.86, 0.88, 1.0) * half(shine + rim * 0.6) + spill * half(smoothstep(0.7, 0.98, distance) * smoothstep(0.2, 1.0, -outward.y) * (0.25 + 0.5 * level));
    return mix(behind, half4(min(color + half(grain(position) / 200), half3(1)), 1), half(smoothstep(1 + pixel, 1 - pixel, distance)));
}
