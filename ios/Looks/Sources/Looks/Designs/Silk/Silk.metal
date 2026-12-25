#include "../Kit/Light.metal"

/// The middle of the cloth at `x`, and how wide it is there.
static float2 cloth(float x, float time, float level) {
    float swing = 0.20 + 0.16 * level;
    float middle = swing * sin(x * 2.3 + time * 0.7) + 0.09 * sin(x * 4.9 - time * 1.1 + 1.3) - x * 0.16;
    float width = 0.235 + 0.12 * sin(x * 1.9 - time * 0.5 + 0.6) + 0.05 * sin(x * 5.7 + time * 0.9);
    return float2(middle, width);
}

/// "Siber İpek": a band of silk that changes its colour with every fold.
[[ stitchable ]] half4 silk(float2 position, float4 box, float time, float level) {
    float2 at = (position - box.xy - float2(box.z * 0.5, box.w - box.z * 0.42)) / box.z * 2 * float2(1, -1);
    half3 color = half3(0);
    float cover = 0;
    // the back of the cloth first, then its front
    for (int side = 0; side < 2; side++) {
        float x = at.x + (side == 0 ? 0.55 : 0.0);
        float when = time + (side == 0 ? 2.6 : 0.0);
        float2 here = cloth(x, when, level);
        float across = (at.y - here.x) / max(fabs(here.y), 0.02);
        float pixel = 2.4 / box.z / max(fabs(here.y), 0.02);
        float inside = smoothstep(1 + pixel, 1 - pixel, fabs(across));
        if (inside <= 0) { continue; }
        // folds run along it. They are where the threads bunch, and they carry the light
        float fold = across * 7.5 + 2.1 * sin(x * 2.6 + when * 0.8) + 1.3 * sin(x * 5.1 - when * 0.6 + across * 1.7);
        float bend = cos(fold) * 0.85 + 0.35 * cos(fold * 2.3 + 1.1) + across * 1.1;
        float2 along = cloth(x + 0.01, when, level);
        float rise = (along.x - here.x) / 0.01;
        float3 normal = normalize(float3(-rise * 0.55 + 0.25 * sin(fold * 0.5), bend * 0.95, 1.15));
        float3 toLight = normalize(float3(-0.45, 0.75, 0.62));
        float diffuse = clamp(dot(normal, toLight), 0.0, 1.0);
        // silk shines across its threads
        float3 fibre = normalize(float3(1, rise, 0));
        float3 halfway = normalize(toLight + float3(0, 0, 1));
        float along2 = dot(fibre, halfway);
        float shine = pow(max(1 - along2 * along2, 0.0), 26.0) * pow(max(dot(normal, halfway), 0.0), 5.0);
        half3 hue = film(0.16 + 0.30 * x + 0.20 * normal.y + 0.10 * when * 0.35 + (side == 0 ? 0.35 : 0.0));
        half3 base = mix(half3(0.10, 0.34, 0.42), hue, 0.62h);
        half3 lit = base * half(0.05 + 0.80 * pow(diffuse, 1.5)) + mix(hue, half3(1), 0.55h) * half(shine * 0.95);
        lit *= half(side == 0 ? 0.42 : 1.0);
        lit += half3(0.7) * half(smoothstep(0.90, 0.985, fabs(across)) * 0.28 * diffuse);
        // the front throws a shadow on the back
        if (side == 1) { color *= half(1 - 0.55 * smoothstep(1.5, 0.9, fabs(across))); }
        color = mix(color, lit, half(inside));
        cover = max(cover, inside);
    }
    return half4(min(color, half3(1)), half(cover));
}
