#include "../Kit/Light.metal"

/// The upper edge of a sheet, counted from below.
static float sheet(float x, float own, float time, float level) {
    float swing = 0.055 + 0.075 * level;
    return 0.90 - own * 0.145 + swing * (sin(x * (3.4 + own * 0.35) + own * 1.9 + time * (0.35 + own * 0.05)) + 0.45 * sin(x * 7.3 - own * 2.3 - time * 0.55)) + 0.10 * x * (own < 3 ? 1.0 : -0.6);
}

/// "Başparmak Yayı": waves cut out of coloured paper, one sheet in front of the other.
[[ stitchable ]] half4 cutPaper(float2 position, float4 box, float time, float level, half4 deep, half4 light) {
    float2 at = float2((position.x - box.x) / box.z, 1 - (position.y - box.y) / box.w);
    float unit = box.z / box.w;
    half3 color = half3(0);
    float cover = 0;
    for (int index = 0; index < 6; index++) {
        float own = float(index);
        float edge = sheet(at.x, own, time, level);
        float slope = (sheet(at.x + 0.004, own, time, level) - edge) / 0.004 / unit;
        // how far below the edge, straight through the paper
        float away = (edge - at.y) / unit / sqrt(1 + slope * slope);
        float pixel = 1.1 / box.z;
        // each sheet throws a shadow on the one behind it, down and to the right
        float edge2 = sheet(at.x - 0.020, own, time, level) + 0.020 * unit;
        float drop = (edge2 - at.y) / unit;
        float dark = smoothstep(-0.050, 0.012, drop) * 0.30 * (own == 0 ? 0.55 : 1.0);
        color = mix(color, half3(0.32, 0.07, 0.03), half(dark * cover));
        float ground = (1 - cover) * dark * 0.55;
        color += half3(0.40, 0.14, 0.08) * half(ground);
        cover += ground;
        float on = smoothstep(-pixel, pixel, away);
        half3 tone = mix(light.rgb, deep.rgb, half(own / 5));
        float fibre = (noise(position * float2(0.35, 0.8) + own * 31) - 0.5) * 0.045;
        half3 own2 = tone * half(1 + fibre - 0.10 * smoothstep(0.0, 0.5, away));
        // the cut edge is bright where the lamp reaches it
        own2 += half3(0.24) * half(smoothstep(0.0052, 0.0, away) * step(0, away) * (0.55 - 0.45 * clamp(slope, -1.0, 1.0)));
        color = mix(color, own2, half(on));
        cover = max(cover, on);
    }
    // the front sheet ends in the paper of the page
    float open = smoothstep(0.0, 0.16, at.y);
    return half4(min(color, half3(1)), half(cover)) * half(open);
}
