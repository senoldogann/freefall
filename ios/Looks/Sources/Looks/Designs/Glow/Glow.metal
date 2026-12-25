#include "../Kit/Light.metal"

/// "Saf Işık": nothing but light, in sheets that stand behind each other.
[[ stitchable ]] half4 pureLight(float2 position, float4 box, float time, float level, half4 warm, half4 white) {
    float2 at = (position - box.xy - box.zw * 0.5) / box.z * 2 * float2(1, -1);
    half3 color = half3(0);
    float swing = 0.13 + 0.20 * level;
    for (int index = 0; index < 7; index++) {
        float own = float(index);
        float depth = own / 6;
        float phase = own * 0.62;
        float line = swing * (1.15 - 0.35 * depth) * (sin(at.x * (1.75 + depth * 0.7) + phase + time * (0.55 + 0.10 * own)) + 0.42 * sin(at.x * 4.1 - phase * 1.7 - time * 0.8));
        float away = at.y - line;
        // sharp at its lower edge, and it fades away upward like a curtain of dust in the sun
        float sheet = away > 0 ? exp(-away / (0.16 + 0.10 * depth)) : exp(away / 0.010);
        float core = beam(away, 0.0055 + 0.004 * depth);
        half3 tone = mix(white.rgb, warm.rgb, half(0.25 + 0.75 * depth));
        color += tone * half((core * 0.85 + sheet * 0.17) * (1 - 0.55 * depth) * (0.85 + 0.6 * level));
    }
    // dust that floats in it
    float2 cell = floor(position / 15);
    float2 mote = (cell + 0.2 + 0.6 * float2(hash(cell + 2.2), hash(cell + 7.7)) + 0.10 * float2(sin(time * 0.6 + hash(cell) * 6), cos(time * 0.5 + hash(cell + 3) * 6))) * 15;
    float dust = step(0.72, hash(cell + 1.7)) * exp(-dot(position - mote, position - mote) / 0.8);
    color += white.rgb * half(dust * 0.75) * min(max(color.r, color.g) * 2.2h, 1.0h);
    color += warm.rgb * half(0.10 * exp(-dot(at, at) * 1.3));
    float open = veil(position, box, 60) * smoothstep(1.0, 0.55, fabs(at.x));
    color *= half(open);
    // light adds to what is there and never covers it
    float strength = clamp(float(max(max(color.r, color.g), color.b)), 0.0, 1.0);
    return half4(min(color, half3(1)), half(strength));
}
