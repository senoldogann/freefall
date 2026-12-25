#include "../Kit/Light.metal"

/// How far a place is from a triangle that stands on its base, below nought inside it.
static float triangle(float2 at) {
    float side = 0.866 * fabs(at.x) + 0.5 * at.y - 0.42;
    return max(side, -at.y - 0.42);
}

/// "Prizma": white light goes in on one side, and the voice comes out in all its colours on the other.
[[ stitchable ]] half4 prism(float2 position, float4 box, float radius, float time, float level) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float pixel = 1.3 / radius;
    float field = triangle(at) - 0.05;
    // on a white wall light is only seen as colour, and the beam as a faint grey line
    half3 paint = half3(1);
    float2 entry = float2(-0.46, 0.05), leave = float2(0.49, 0.03);
    float2 way = normalize(entry - float2(-2.2, -0.62));
    float beside = fabs((at.x - entry.x) * way.y - (at.y - entry.y) * way.x);
    float before = step(at.x, entry.x + 0.06);
    paint -= half3(0.24, 0.20, 0.12) * half(before * beam(beside, 0.018 + 0.010 * level) * smoothstep(-1.75, -0.8, at.x) * 1.0);
    // the fan of colours
    float2 out = at - leave;
    float away = out.x;
    if (away > 0) {
        float slope = out.y / max(away, 0.02);
        float open = 0.52 + 0.30 * level;
        float middle = -0.30;
        float shade = (middle + open * 0.5 - slope) / open;
        float waver = 0.012 * level * sin(away * 22 - time * 9);
        shade += waver;
        float within = smoothstep(-0.04, 0.05, shade) * smoothstep(1.04, 0.95, shade);
        // red on top, violet below
        float tone = clamp(shade, 0.0, 1.0);
        half3 hue = clamp(half3(fabs(tone * 5.0 - 3.4) - 1.0 + 0.0, 2 - fabs(tone * 5.0 - 1.9), 2 - fabs(tone * 5.0 - 3.6)), 0.0h, 1.0h);
        hue = mix(hue, half3(1, 0.12, 0.10), half(smoothstep(0.16, 0.0, tone)));
        hue = mix(hue, half3(0.46, 0.16, 0.92), half(smoothstep(0.84, 1.0, tone)));
        float strength = within * smoothstep(0.0, 0.10, away) * exp(-away / (1.25 + 0.6 * level)) * (0.72 + 0.28 * level);
        paint = mix(paint, hue, half(strength * 0.92));
    }
    float open2 = veil(position, box, 30);
    float cover = 1 - min(min(paint.r, paint.g), paint.b);
    half4 behind = half4(max(paint - half(1 - cover), 0.0h), half(cover)) * half(open2);
    float2 fall = at - float2(0.05, -0.60);
    float dark = exp(-dot(fall * float2(1.25, 5.5), fall * float2(1.25, 5.5)) * 1.2) * 0.26;
    behind = half4(behind.rgb * half(1 - dark) + half3(0.30, 0.27, 0.42) * half(dark), max(behind.a, half(dark)));
    if (field > pixel) { return behind; }

    // three polished faces that rise toward one point
    float2 tiny = float2(0.004, 0);
    float inside = clamp(-field, 0.0, 0.5);
    float2 slope = (float2(triangle(at + tiny.xy), triangle(at + tiny.yx)) - 0.05 - field) / tiny.x;
    float bevel = smoothstep(0.075, 0.0, inside);
    float3 normal = normalize(float3(slope * (0.36 + 1.0 * bevel), 1));
    float3 ray = reflect(float3(0, 0, -1), normal);
    float2 seen = at - normal.xy * 0.35;
    float light = 0.5 + 0.5 * dot(normalize(float2(-0.5, 0.86)), seen);
    half3 glass = mix(half3(0.76, 0.75, 0.86), half3(0.985, 0.985, 1.0), half(light));
    glass *= half3(1) - half3(0.10, 0.09, 0.03) * half(smoothstep(0.4, 0.0, inside));
    // inside, the beam begins to fall apart
    float path = (at.x - entry.x) / (leave.x - entry.x);
    float middleLine = mix(entry.y, leave.y, path) + 0.02 * sin(path * 3.1);
    float spread = 0.010 + 0.075 * clamp(path, 0.0, 1.0);
    float place = (at.y - middleLine) / spread;
    float inBeam = exp(-place * place) * step(0.0, path) * step(path, 1.0);
    half3 parts = film(0.02 - place * 0.17);
    glass = mix(glass, mix(half3(1), parts, half(0.25 + 0.6 * clamp(path, 0.0, 1.0))), half(inBeam * (0.55 + 0.35 * level)));
    // the edges throw thin rainbows of their own
    glass += (film(dot(at, float2(0.9, 0.4)) * 1.6 + 0.2) - 0.5h) * half(bevel * 0.24);
    float fresnel = 0.05 + 0.95 * pow(1 - normal.z, 3.5);
    glass += half3(studio(ray) * (0.16 + 0.85 * fresnel));
    glass += half3(smoothstep(0.012, 0.0, inside) * 0.35);
    return mix(behind, half4(clamp(glass, half3(0), half3(1)), 1), half(smoothstep(pixel, -pixel, field)));
}
