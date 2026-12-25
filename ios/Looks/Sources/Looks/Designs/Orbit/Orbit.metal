#include "../Kit/Light.metal"

/// "Yörünge": a world at night. Its air shines where the sun is about to rise, and brighter while somebody speaks.
[[ stitchable ]] half4 world(float2 position, float4 box, float radius, float time, float level, half4 air) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float distance = length(at);
    float pixel = 1.3 / radius;
    float3 sun = normalize(float3(-0.62, 0.70, -0.10));
    float2 outward = distance > 1e-4 ? at / distance : float2(0);
    float lit2 = clamp(0.5 + 0.75 * dot(outward, normalize(sun.xy)), 0.0, 1.0);
    float out = max(distance - 1, 0.0);
    // the thin line of air, and what it scatters
    float halo = exp(-out / (0.055 + 0.05 * level)) * 0.85 + exp(-out / 0.28) * (0.16 + 0.22 * level);
    half3 glow = air.rgb * half(halo * (0.12 + 0.95 * pow(lit2, 1.6)));
    if (distance > 1 + pixel) {
        glow *= half(veil(position, box, 30));
        return half4(glow, max(max(glow.r, glow.g), glow.b));
    }
    float3 normal = float3(at, sqrt(max(1 - min(distance, 1.0) * min(distance, 1.0), 0.0)));
    // the ground turns below
    float turn = time * 0.05 + 0.9;
    float3 ground = float3(normal.x * cos(turn) + normal.z * sin(turn), normal.y, normal.z * cos(turn) - normal.x * sin(turn));
    float2 map = float2(atan2(ground.x, ground.z), asin(clamp(ground.y, -1.0, 1.0)));
    float country = clouds(map * 1.9 + 3.0), shore = smoothstep(0.50, 0.54, country);
    float day = smoothstep(-0.10, 0.45, dot(normal, sun) + 0.12);
    half3 sea = half3(0.012, 0.045, 0.110), earth = mix(half3(0.045, 0.075, 0.075), half3(0.110, 0.115, 0.095), half(clouds(map * 5.0)));
    half3 color = mix(sea, earth, half(shore)) * half(0.35 + 2.6 * day);
    // cities, only by night and only on land
    float2 cell = floor(map * 34);
    float lamps = step(0.80, hash(cell)) * shore * smoothstep(0.55, 0.70, clouds(map * 4.2 + 11)) * (1 - day);
    color += half3(1.0, 0.74, 0.38) * half(lamps * exp(-length(fract(map * 34) - 0.5) * 4.5) * 0.95);
    float weather = smoothstep(0.48, 0.80, clouds(map * 3.0 + float2(time * 0.02, 8)));
    color = mix(color, half3(0.62, 0.70, 0.80) * half(0.05 + 1.0 * day), half(weather * 0.60));
    float rim = pow(1 - normal.z, 2.6);
    color += air.rgb * half(rim * (0.10 + 1.25 * pow(lit2, 1.5)) * (0.85 + 0.6 * level));
    half4 outside = half4(glow, max(max(glow.r, glow.g), glow.b));
    return mix(outside, half4(min(color + half(grain(position) / 200), half3(1)), 1), half(smoothstep(1 + pixel, 1 - pixel, distance)));
}
