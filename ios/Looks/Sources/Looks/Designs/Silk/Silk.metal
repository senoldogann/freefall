#include "../Kit/Light.metal"

/// One layer of cloth on its way around `middle`: how far across the band a place is (-1...1), and how far along.
static float3 wound(float2 at, float turn, float time, float level) {
    float away = length(at) + 1e-4;
    float angle = atan2(at.y, at.x);
    // the wind that keeps the cloth from lying like a spring
    float sway = 0.34 * sin(angle * 2 + away * 1.6 + turn) + 0.16 * sin(angle * 3 - away * 2.3 - time * 0.5 + turn * 2.0) + level * 0.14 * sin(angle * 5 + time * 6);
    float round = log(away / 0.62) / 0.235 - angle + time * 0.10 + sway + turn;
    float across = fract(round / 6.28318);
    float along = angle + 6.28318 * floor(round / 6.28318);
    return float3(across, along, away);
}

/// "Siber İpek": a band of silk that winds around the button and changes its colour with every fold. `reach` is the radius of the button
/// in points.
[[ stitchable ]] half4 silk(float2 position, float4 box, float2 centre, float reach, float time, float level, half4 ground) {
    float2 at = (position - centre) / reach * float2(1, -1);
    // seen a little from below
    at = float2(at.x * 0.86 + at.y * 0.10, at.y * 1.02);
    half3 color = ground.rgb;
    for (int layer = 0; layer < 2; layer++) {
        float3 place = wound(at * (layer == 0 ? 0.93 : 1.0), layer == 0 ? 2.5 : 0.0, time, level);
        float wide = layer == 0 ? 0.46 : 0.62;
        float across = (place.x - 0.5) / (wide * 0.5);
        float pixel = 0.018 + 0.010 / max(place.z, 0.4);
        float inside = smoothstep(1 + pixel, 1 - pixel, fabs(across));
        // the shadow that the upper layer throws on what lies below
        if (layer == 1) { color *= half(1 - 0.62 * smoothstep(1.55, 0.95, fabs(across)) * smoothstep(5.2, 2.0, place.z)); }
        if (inside <= 0) { continue; }
        float along = place.y;
        float fold = across * 6.2 + 1.9 * sin(along * 1.7 + time * 0.5) + 1.1 * sin(along * 3.4 - time * 0.4 + across * 1.9);
        float bend = cos(fold) * 0.80 + 0.34 * cos(fold * 2.3 + 1.1) + across * 1.0;
        float2 outward = at / place.z;
        float3 normal = normalize(float3(outward * bend + float2(-outward.y, outward.x) * 0.30 * sin(fold * 0.5 + along), 1.10));
        float3 toLight = normalize(float3(-0.45, 0.78, 0.58));
        float3 halfway = normalize(toLight + float3(0, 0, 1));
        float diffuse = clamp(dot(normal, toLight), 0.0, 1.0);
        float3 fibre = normalize(float3(-outward.y, outward.x, 0.12 * bend));
        float cut = dot(fibre, halfway);
        float shine = pow(max(1 - cut * cut, 0.0), 22.0) * pow(max(dot(normal, halfway), 0.0), 6.0);
        half3 hue = film(0.10 + 0.115 * along + 0.22 * normal.y + 0.10 * across + (layer == 0 ? 0.30 : 0.0));
        half3 base = mix(half3(0.08, 0.32, 0.40), hue, 0.64h);
        half3 cloth = base * half(0.035 + 0.82 * pow(diffuse, 1.6)) + mix(hue, half3(1), 0.55h) * half(shine);
        cloth += half3(0.65) * half(smoothstep(0.93, 0.99, fabs(across)) * 0.24 * diffuse);
        cloth *= half((layer == 0 ? 0.45 : 1.0) * (1 + 0.5 * level));
        // far out it goes back into the dark, where the words are
        float seen = smoothstep(5.4, 1.9, place.z) * smoothstep(0.86, 1.10, place.z);
        color = mix(color, cloth, half(inside * seen));
    }
    return half4(min(color, half3(1)), 1);
}
