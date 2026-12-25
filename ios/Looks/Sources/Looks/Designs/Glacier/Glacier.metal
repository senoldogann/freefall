#include "../Kit/Light.metal"

/// How high the slab stands: rings of sound that froze while they ran outward from the button, and what weather has left on it. `at` is
/// counted in radii of the button.
static float ice(float2 at, float time, float level) {
    float away = length(at);
    float uneven = 0.55 * (clouds(at * 0.62 + 3.0) - 0.5);
    float rings = smoothstep(1.05, 1.35, away) * smoothstep(5.0, 2.2, away);
    float height = 0.085 * cos((away + uneven) * 9.2) * rings;
    height += level * 0.045 * sin(away * 11 - time * 8) * smoothstep(4.2, 1.2, away);
    // the button is polished flat, and stands a little higher
    height += 0.20 * smoothstep(1.06, 0.94, away);
    return height + 0.05 * (clouds(at * 2.3) - 0.5) * smoothstep(0.9, 1.2, away);
}

/// "Buzul": a wall of ice, blue where one looks deep into it, with frozen rings of sound around the button. `reach` is the radius of the button in
/// points.
[[ stitchable ]] half4 glacier(float2 position, float4 box, float2 centre, float reach, float time, float level, half4 ground, half4 deep, half4 light, float isDark) {
    float2 at = (position - centre) / reach * float2(1, -1);
    float away = length(at);
    float2 tiny = float2(0.012, 0);
    float here = ice(at, time, level);
    float2 slope = (float2(ice(at + tiny.xy, time, level), ice(at + tiny.yx, time, level)) - here) / tiny.x;
    float3 normal = normalize(float3(-slope * 1.15, 1));
    // one looks through the surface at what is frozen deep below
    float2 seen = at - normal.xy * 0.55;
    float depth = clouds(seen * 0.52 + 1.0);
    half3 clear = mix(deep.rgb, light.rgb, half(smoothstep(0.28, 0.72, depth)));
    clear = mix(clear, deep.rgb * 0.62h, half(smoothstep(0.54, 0.82, clouds(seen * 0.36 + 8.0)) * 0.70));
    // cracks: thin sheets that catch the light
    float one = fabs(clouds(seen * 0.46 + 20.0) - 0.5), two = fabs(clouds(seen * 0.85 + 33.0) - 0.48);
    clear += light.rgb * half(beam(one, 0.0060) * 0.55 + beam(two, 0.0042) * 0.34);
    float2 cell = floor(seen * 6.5);
    float2 bubble = seen * 6.5 - cell - 0.2 - 0.6 * float2(hash(cell + 3), hash(cell + 8));
    float size = 0.05 + 0.11 * hash(cell + 1);
    clear += half3(1) * half(step(0.70, hash(cell)) * beam(length(bubble) - size, 0.03) * 0.40);
    // far from the button frost lies on it, white and even, and most of all below it, where the words are
    float frost = smoothstep(1.7, 4.4, away + 0.9 * (clouds(at * 0.9 + 5) - 0.5) + 2.6 * smoothstep(1.05, 2.3, -at.y));
    half3 color = mix(clear, ground.rgb * half(1 + 0.05 * (clouds(position * 0.02) - 0.5)), half(frost * 0.93));
    float3 key = normalize(float3(-0.48, 0.72, 0.60));
    float lamp_ = clamp(dot(normal, key), 0.0, 1.0);
    color *= half(mix(0.60 + 0.66 * lamp_, 1.0, frost * 0.72));
    float3 ray = reflect(float3(0, 0, -1), normal);
    color += half3(half((studio(ray) * 0.22 + pow(max(dot(ray, key), 0.0), 34.0) * 0.50) * (1 - 0.80 * frost) * mix(1.0, 0.6, isDark)));
    // the polished face, with a bright cut around it
    float face = smoothstep(1.0, 0.96, away);
    color = mix(color, mix(light.rgb, clear, 0.45h) + half3(half(0.10 * (at.y - at.x * 0.4))), half(face * mix(0.78, 0.35, isDark)));
    color += half3(half(0.42 * beam(away - 0.985, 0.022) * (0.45 + 0.55 * dot(at / max(away, 0.001), normalize(float2(-0.5, 0.85))))));
    // the voice lights it from inside
    color += half3(0.20, 0.72, 0.95) * half(level * 0.30 * exp(-away / 1.5));
    return half4(clamp(color + half(grain(position) / 200), half3(0), half3(1)), 1);
}
