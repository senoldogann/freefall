#include "../Kit/Light.metal"

/// How far a place is from a triangle that stands on its base, below nought inside it.
static float triangle(float2 at) {
    float side = 0.866 * fabs(at.x) + 0.5 * at.y - 0.42;
    return max(side, -at.y - 0.42);
}

/// Where the light goes in and where it comes out, in the measure of the prism.
constant float2 entry = float2(-0.46, 0.05);
constant float2 leave = float2(0.49, 0.03);

/// The colour that light of this kind has: 0 is red, 1 is violet.
static half3 spectrum(float tone) {
    half3 hue = clamp(half3(fabs(tone * 5.0 - 3.4) - 1.0, 2 - fabs(tone * 5.0 - 1.9), 2 - fabs(tone * 5.0 - 3.6)), 0.0h, 1.0h);
    hue = mix(hue, half3(1, 0.12, 0.10), half(smoothstep(0.16, 0.0, tone)));
    return mix(hue, half3(0.46, 0.16, 0.92), half(smoothstep(0.84, 1.0, tone)));
}

/// "Prizma", the wall: white light comes in from the left, and the voice goes out over the wall in all its colours. `centre` and
/// `radius` are where the prism hangs and how large it is, in points.
[[ stitchable ]] half4 prismLight(float2 position, float4 box, float2 centre, float radius, float time, float level, half4 ground, float isDark) {
    float2 at = (position - centre) / radius * float2(1, -1);
    half3 wall = ground.rgb * half(1 + 0.022 * (clouds(position * 0.03) - 0.5));
    // the beam that comes in. On a white wall it is only seen as a shade of grey, in the dark as light
    float2 way = normalize(entry - float2(-2.2, -0.62));
    float beside = fabs((at.x - entry.x) * way.y - (at.y - entry.y) * way.x);
    float before = step(at.x, entry.x + 0.06) * beam(beside, 0.022 + 0.012 * level);
    wall = mix(wall, mix(half3(0.70, 0.71, 0.80), half3(1), half(isDark)), half(before * mix(0.70, 0.85, isDark)));
    // the fan of colours, which grows wider and paler the farther it goes
    float2 out = at - leave;
    if (out.x > 0) {
        float slope = out.y / max(out.x, 0.02);
        float open = 0.62 + 0.26 * level;
        float shade = (-0.16 - slope) / open + 0.016 * level * sin(out.x * 16 - time * 9);
        float within = smoothstep(-0.05, 0.05, shade) * smoothstep(1.05, 0.93, shade);
        half3 hue = spectrum(clamp(shade, 0.0, 1.0));
        // glass is never quite even, and neither is its light
        float streak = 0.86 + 0.28 * noise(float2(shade * 26, out.x * 1.4));
        float strength = within * streak * smoothstep(0.0, 0.05, out.x) * exp(-out.x / (1.9 + 0.8 * level)) * (0.86 + 0.20 * level);
        wall = mix(wall, isDark > 0.5 ? wall + hue * half(strength) : mix(hue, wall * hue, 0.25h), half(isDark > 0.5 ? 1.0 : strength * 0.88));
    }
    float2 fall = (at - float2(0.05, -0.60)) * float2(1.25, 5.5);
    wall *= half(1 - exp(-dot(fall, fall) * 1.2) * 0.26);
    return half4(clamp(wall + half(grain(position) / 220), half3(0), half3(1)), 1);
}

/// The prism itself.
[[ stitchable ]] half4 prism(float2 position, float4 box, float radius, float time, float level, float isDark) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float pixel = 1.3 / radius;
    float field = triangle(at) - 0.05;
    if (field > pixel) { return half4(0); }

    // three polished faces that rise toward one point
    float2 tiny = float2(0.004, 0);
    float inside = clamp(-field, 0.0, 0.5);
    float2 slope = (float2(triangle(at + tiny.xy), triangle(at + tiny.yx)) - 0.05 - field) / tiny.x;
    float bevel = smoothstep(0.075, 0.0, inside);
    float3 normal = normalize(float3(slope * (0.36 + 1.0 * bevel), 1));
    float3 ray = reflect(float3(0, 0, -1), normal);
    float2 seen = at - normal.xy * 0.35;
    float light = 0.5 + 0.5 * dot(normalize(float2(-0.5, 0.86)), seen);
    half3 glass = mix(half3(0.62, 0.62, 0.80), half3(0.98, 0.98, 1.0), half(light)) * mix(half3(1), half3(0.42, 0.42, 0.56), half(isDark));
    glass *= half3(1) - half3(0.10, 0.09, 0.03) * half(smoothstep(0.4, 0.0, inside));
    // inside, the beam begins to fall apart
    float path = (at.x - entry.x) / (leave.x - entry.x);
    float middleLine = mix(entry.y, leave.y, path) + 0.02 * sin(path * 3.1);
    float spread = 0.010 + 0.075 * clamp(path, 0.0, 1.0);
    float place = (at.y - middleLine) / spread;
    float inBeam = exp(-place * place) * step(0.0, path) * step(path, 1.0);
    half3 parts = film(0.02 - place * 0.17);
    glass = mix(glass, mix(half3(1), parts, half(0.25 + 0.7 * clamp(path, 0.0, 1.0))), half(inBeam * (0.72 + 0.28 * level)));
    // the edges throw thin rainbows of their own
    glass += (film(dot(at, float2(0.9, 0.4)) * 1.6 + 0.2) - 0.5h) * half(bevel * 0.42);
    float fresnel = 0.05 + 0.95 * pow(1 - normal.z, 3.5);
    glass += half3(studio(ray) * (0.16 + 0.85 * fresnel));
    glass += half3(smoothstep(0.012, 0.0, inside) * 0.35);
    float covered = smoothstep(pixel, -pixel, field);
    return half4(clamp(glass, half3(0), half3(1)) * half(covered), half(covered));
}
