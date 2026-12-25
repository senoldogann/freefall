#include "../Kit/Light.metal"

/// How high the ice stands: rings of sound that froze while they ran outward, and cracks.
static float ice(float2 at, float time, float level) {
    float distance = length(at);
    float uneven = 0.045 * (clouds(at * 2.2 + 3.0) - 0.5);
    float height = 0.020 * cos((distance + uneven) * 27) * smoothstep(0.30, 0.42, distance) * smoothstep(1.02, 0.90, distance);
    height += 0.075 * smoothstep(0.36, 0.30, distance + uneven * 0.6);
    height += level * 0.013 * sin(distance * 40 - time * 8) * smoothstep(1.0, 0.3, distance);
    height += 0.010 * (clouds(at * 7) - 0.5);
    return height;
}

/// "Buzul": a slab of ice with frozen rings, blue where it is thick.
[[ stitchable ]] half4 glacier(float2 position, float4 box, float radius, float time, float level) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float angle = atan2(at.y, at.x);
    // broken and not cut
    float broken = 0.030 * (noise(float2(cos(angle), sin(angle)) * 5.5 + 2) - 0.5) + 0.018 * (noise(float2(cos(angle), sin(angle)) * 15) - 0.5);
    float distance = length(at) + broken;
    float pixel = 1.3 / radius;
    float dark = shadow(at, 1.0, 0.8) * 0.36 * veil(position, box, 30);
    half4 behind = half4(half3(0.20, 0.38, 0.50) * half(dark), half(dark));
    if (distance > 1 + pixel) { return behind; }
    float2 tiny = float2(0.004, 0);
    float here = ice(at, time, level);
    float2 slope = (float2(ice(at + tiny.xy, time, level), ice(at + tiny.yx, time, level)) - here) / tiny.x;
    float edge = smoothstep(0.90, 1.0, distance);
    float3 normal = normalize(float3(-slope * 1.35 + at / max(length(at), 1e-3) * edge * 1.1, 1));
    // one looks through the surface at what is frozen deep below
    float2 seen = at - normal.xy * 0.22;
    float depth = clouds(seen * 1.7 + 1.0);
    half3 color = mix(half3(0.50, 0.76, 0.87), half3(0.86, 0.95, 0.985), half(smoothstep(0.25, 0.75, depth)));
    color = mix(color, half3(0.16, 0.50, 0.68), half(smoothstep(0.56, 0.85, clouds(seen * 1.2 + 8.0)) * 0.55));
    // cracks: thin sheets that catch the light
    float one = fabs(clouds(seen * 1.5 + 20.0) - 0.5), two = fabs(clouds(seen * 2.6 + 33.0) - 0.48);
    color += half3(0.85, 0.96, 1.0) * half(beam(one, 0.0065) * 0.60 + beam(two, 0.0045) * 0.38);
    // bubbles
    float2 cell = floor(seen * 21);
    float2 bubble = seen * 21 - cell - 0.2 - 0.6 * float2(hash(cell + 3), hash(cell + 8));
    float size = 0.06 + 0.12 * hash(cell + 1);
    color += half3(1) * half(step(0.72, hash(cell)) * beam(length(bubble) - size, 0.03) * 0.42);
    float3 key = normalize(float3(-0.48, 0.72, 0.60));
    float light = clamp(dot(normal, key), 0.0, 1.0);
    color *= half(0.62 + 0.62 * light);
    float3 ray = reflect(float3(0, 0, -1), normal);
    color += half3(studio(ray) * 0.30 + pow(max(dot(ray, key), 0.0), 40.0) * 0.55);
    color = mix(color, half3(0.93, 0.985, 1.0), half(smoothstep(0.93, 0.995, distance) * 0.62));
    // the voice lights it from inside
    color += half3(0.25, 0.80, 1.0) * half(level * 0.34 * exp(-length(at) / 0.45));
    return mix(behind, half4(clamp(color, half3(0), half3(1)), 1), half(smoothstep(1 + pixel, 1 - pixel, distance)));
}
