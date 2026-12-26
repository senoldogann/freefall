#include "../Kit/Light.metal"

/// "Saf Işık": threads of light that run across the dark and open around the sign, as a stream does around a stone. `nest` is the radius
/// of the place that they leave free, in points.
[[ stitchable ]] half4 pureLight(float2 position, float4 box, float2 centre, float nest, float time, float level, half4 warm, half4 white, half4 ground) {
    float2 at = (position - centre) / nest * float2(1, -1);
    float wide = box.z / nest * 0.5;
    float x = at.x / wide;
    half3 color = half3(0);
    // how far the stream is open here
    float open = exp(-pow(at.x / 1.75, 2.0));
    float swing = (0.42 + 0.85 * level) * (1 - 0.82 * open);
    for (int index = 0; index < 9; index++) {
        float own = float(index) - 4;
        float side = own < 0 ? -1 : 1;
        float phase = own * 0.71;
        float wave = sin(at.x * 0.62 + phase + time * (0.50 + 0.05 * own)) + 0.45 * sin(at.x * 1.35 - phase * 1.6 - time * 0.75);
        float nested = side * (1.02 + 0.115 * fabs(own) + 0.05 * level * sin(time * 7 + own));
        float line = mix(swing * wave * 0.62, nested, open);
        float away = at.y - line;
        float strength = 1 - 0.075 * fabs(own);
        float core = beam(away, 0.014 + 0.004 * fabs(own));
        float halo = exp(-fabs(away) / (0.16 + 0.10 * level)) * 0.20;
        // outward the light falls off like dust in the sun
        float outside = side * away > 0 ? exp(-side * away / 0.75) * 0.075 : 0;
        half3 tone = mix(white.rgb, warm.rgb, half(0.18 + 0.19 * fabs(own)));
        color += tone * half((core + halo + outside) * strength * (0.80 + 0.75 * level));
    }
    float2 cell = floor(position / 17);
    float2 mote = (cell + 0.2 + 0.6 * float2(hash(cell + 2.2), hash(cell + 7.7)) + 0.12 * float2(sin(time * 0.6 + hash(cell) * 6), cos(time * 0.5 + hash(cell + 3) * 6))) * 17;
    float dust = step(0.66, hash(cell + 1.7)) * exp(-dot(position - mote, position - mote) / (0.6 + 1.4 * hash(cell + 4.4)));
    color += white.rgb * half(dust * 0.9) * min(max(color.r, color.g) * 2.4h + 0.03h, 1.0h);
    float2 glow = at * float2(0.30, 0.42);
    color += warm.rgb * half((0.13 + 0.12 * level) * exp(-dot(glow, glow) * 1.2));
    color *= half(smoothstep(1.02, 0.45, fabs(x)) * 0.85 + 0.15);
    return half4(min(ground.rgb + color + half(grain(position) / 190), half3(1)), 1);
}
