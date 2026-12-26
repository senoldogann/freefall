#include "../Kit/Light.metal"

static float pill(float2 at, float2 half2, float radius) {
    float2 away = abs(at) - half2 + radius;
    return length(max(away, 0.0)) + min(max(away.x, away.y), 0.0) - radius;
}

/// "Kapsül": frosted glass that stands upright, with a ring burning inside it.
[[ stitchable ]] half4 capsule(float2 position, float4 box, float radius, float time, float level, half4 fire, float isDark) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float pixel = 1.3 / radius;
    float2 half2 = float2(0.50, 1.0);
    float field = pill(at, half2, 0.50);
    float2 fall = at - float2(0.08, -0.12);
    float dark = smoothstep(0.42, -0.25, pill(fall, half2, 0.50)) * 0.30 + smoothstep(0.10, -0.02, pill(at - float2(0.02, -0.03), half2, 0.50)) * 0.22;
    float open = veil(position, box, 40);
    // the fire can be seen on the wall behind
    float2 ringAt = at - float2(0, 0.0);
    float glow = exp(-max(length(ringAt) - 0.30, 0.0) / 0.42) * (0.10 + 0.34 * level);
    half4 behind = half4(half3(0.42, 0.44, 0.50) * half(dark) * 0.55h + fire.rgb * half(glow), half(max(dark, glow * 0.8))) * half(open);
    if (field > pixel) { return behind; }
    float inside = clamp(-field / 0.50, 0.0, 1.0);
    float2 tiny = float2(0.004, 0);
    float2 slope = (float2(pill(at + tiny.xy, half2, 0.50), pill(at + tiny.yx, half2, 0.50)) - field) / tiny.x;
    float steep = pow(1 - inside, 2.6);
    float3 normal = normalize(float3(slope * steep * 2.1, 1));
    half3 color = mix(half3(0.90, 0.915, 0.94), half3(0.995), half(clamp(0.5 + 0.5 * dot(normal.xy, normalize(float2(-0.5, 0.85))) + 0.22 * at.y, 0.0, 1.0)));
    // frost scatters what burns behind it
    float distance = length(ringAt);
    float angle = atan2(ringAt.y, ringAt.x);
    float flicker = 1 + level * (0.055 * sin(angle * 3 + time * 3.1) + 0.035 * sin(angle * 5 - time * 4.3) + 0.020 * sin(angle * 8 + time * 6.0));
    float size = 0.285 + 0.035 * level;
    float ring = fabs(distance - size * flicker);
    color = mix(color, fire.rgb, half(clamp(exp(-ring / (0.075 + 0.05 * level)) * (0.72 + 0.4 * level), 0.0, 1.0)));
    color = mix(color, half3(1.0, 0.93, 0.80), half(clamp(beam(ring, 0.020 + 0.008 * level) * (0.90 + 0.3 * level), 0.0, 1.0)));
    color = mix(color, half3(1.0, 0.80, 0.62), half(exp(-distance / 0.55) * (0.10 + 0.18 * level)));
    color += half(grain(position) / 40);
    float3 ray = reflect(float3(0, 0, -1), normal);
    float fresnel = 0.04 + 0.96 * pow(1 - normal.z, 3.0);
    color += half3(studio(ray) * (0.05 + 0.75 * fresnel));
    // the wall of the glass, thicker than the frost inside it
    float wall = between(inside, 0.055, 0.075, 0.010);
    color = mix(color, half3(0.74, 0.77, 0.83), half(wall * 0.38));
    color = mix(color, half3(1), half(smoothstep(0.045, 0.0, inside) * 0.75));
    return mix(behind, half4(clamp(color, half3(0), half3(1)), 1), half(smoothstep(pixel, -pixel, field)));
}
