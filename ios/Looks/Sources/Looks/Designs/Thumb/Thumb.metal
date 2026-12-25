#include "../Kit/Light.metal"

/// Where the sheet with this number ends, seen from the button: farther with every sheet, and never quite round.
static float edgeOf(float sheet, float angle, float first, float step, float time, float level) {
    float sway = sin(angle * 3 + sheet * 1.9) * 0.10 + sin(angle * 5 - sheet * 1.1 + 0.8) * 0.06;
    float voice = level * 0.20 * sin(angle * 6 + sheet * 1.3 - time * 5) * exp(-sheet * 0.22);
    return first + step * (sheet + sway + voice + 0.045 * sheet * sheet);
}

/// "Başparmak Yayı": sheets of thick paper lie around the button, each one cut a little farther out than the last. `centre` and
/// `first` are where the button lies and where the first sheet ends, in points.
[[ stitchable ]] half4 paperArcs(float2 position, float4 box, float time, float level, float2 centre, float first, half4 ground, half4 sheetTone) {
    float2 at = position - box.xy - centre;
    float away = length(at), angle = atan2(at.y, at.x);
    float step = 46;
    half3 base = ground.rgb, tone = sheetTone.rgb;
    float2 light = normalize(float2(-0.62, -0.78));
    half3 color = base;
    float top = 9;
    for (float sheet = 0; sheet < 9; sheet++) {
        float edge = edgeOf(sheet, angle, first, step, time, level);
        if (away < edge) { top = sheet; break; }
    }
    // the outer sheets lie deeper and come closer to the ground
    color = mix(tone, base, half(smoothstep(0.0, 8.0, top)));
    color *= half(1 + 0.05 * (clouds(position * 0.045) - 0.5) + 0.018 * grain(position));
    // the sheet above throws its shadow away from the lamp, and its cut edge catches the light
    if (top > 0) {
        float2 seen = at + light * 11;
        float inner = edgeOf(top - 1, atan2(seen.y, seen.x), first, step, time, level);
        float wide = smoothstep(26.0, -4.0, length(seen) - inner);
        float2 beside = at + light * 3;
        float close = smoothstep(7.0, -1.0, length(beside) - edgeOf(top - 1, atan2(beside.y, beside.x), first, step, time, level));
        float strength = 1 - 0.75 * smoothstep(1.0, 9.0, top);
        color *= half(1 - (0.17 * wide + 0.15 * close) * strength);
    }
    if (top < 9) {
        float rim = edgeOf(top, angle, first, step, time, level) - away;
        float toward = dot(at / max(away, 1.0), light);
        color += half3(half(0.12 * exp(-rim / 1.3) * max(toward, 0.0) * (1 - top / 10)));
    }
    // the well that is cut into the innermost sheet
    float well = smoothstep(first * 0.90, first * 0.86, away);
    color = mix(color, base * 0.80h, half(well));
    color *= half(1 - 0.30 * well * smoothstep(-0.2, 1.0, dot(at / first, light)));
    return half4(clamp(color, half3(0), half3(1)), 1);
}

/// The button in the well, glazed like a cup.
[[ stitchable ]] half4 glazedButton(float2 position, float4 box, float level, float pressed, half4 glaze) {
    float radius = min(box.z, box.w) * 0.5 - 2;
    float2 flat = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float far = length(flat);
    float rise = smoothstep(0.62, 1.0, far);
    float3 normal = normalize(float3(flat / max(far, 0.001) * (rise * 1.25 - 0.10 * (1 - rise)) - flat * 0.12, 1));
    half3 color = lit(normal, glaze.rgb, 0.95, 0.10 + 0.14 * pressed);
    color += glaze.rgb * half(0.30 * level * smoothstep(1.0, 0.2, far));
    float inside = smoothstep(1.0 + 1.0 / radius, 1.0 - 1.0 / radius, far);
    return half4(clamp(color, half3(0), half3(1)) * half(inside), half(inside));
}
