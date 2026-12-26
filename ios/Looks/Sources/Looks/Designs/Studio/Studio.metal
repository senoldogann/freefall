#include "../Kit/Light.metal"

/// Walnut: the rings of a tree that was sawn along its length.
static half3 walnut(float2 at) {
    float2 bent = at + float2(0.10 * noise(float2(at.x * 1.6, at.y * 0.7) + 3), 0);
    float ring = bent.x * 5.2 + 1.7 * clouds(float2(bent.x * 1.3, bent.y * 0.34)) + 0.30 * noise(float2(bent.x * 9, bent.y * 1.1));
    float wave = fract(ring);
    float late = smoothstep(0.0, 0.72, wave) * smoothstep(1.0, 0.90, wave);
    float pore = smoothstep(0.70, 0.95, noise(float2(at.x * 210, at.y * 9.5))) * (0.35 + 0.65 * late);
    half3 color = mix(half3(0.235, 0.135, 0.080), half3(0.120, 0.064, 0.037), half(late * 0.85));
    color = mix(color, half3(0.33, 0.20, 0.12), half(0.35 * clouds(float2(at.x * 2.2, at.y * 0.5) + 9)));
    return color * half(1 - 0.42 * pore);
}

[[ stitchable ]] half4 walnutWall(float2 position, float4 box, half4 ground) {
    float2 at = (position - box.xy) / box.z;
    half3 color = walnut(at);
    // light from above, and enough quiet for the words
    color = mix(color, ground.rgb, 0.36h) * half(1.18 - 0.42 * at.y / (box.w / box.z));
    return half4(color + half(grain(position) / 180), 1);
}

/// "Akustik Stüdyo": a grille of brass bars in walnut, and a bar of light that shows how loud it is.
[[ stitchable ]] half4 grille(float2 position, float4 box, float time, float level, half4 warm) {
    float2 at = position - box.xy;
    float barHeight = 34;
    float tall = box.w - barHeight - 22;
    // the light bar below the grille
    if (at.y > tall) {
        float y = at.y - tall - 22;
        float2 beside = abs(float2(at.x - box.z * 0.5, y - barHeight * 0.5)) - float2(box.z * 0.5 - 1, barHeight * 0.5 - 1) + 9;
        float field = length(max(beside, 0.0)) + min(max(beside.x, beside.y), 0.0) - 9;
        if (field > 1.5) { return half4(0); }
        float inside = smoothstep(0.8, -0.8, field);
        float count = 24;
        float which = floor(at.x / box.z * count);
        float2 place = float2(fract(at.x / box.z * count) - 0.5, y / barHeight - 0.5);
        float reach = clamp(0.10 + 0.86 * level + 0.05 * sin(time * 9 + which) * level, 0.0, 1.0);
        float on = step((which + 0.5) / count, reach);
        half3 tone = which / count > 0.80 ? half3(1.0, 0.30, 0.13) : warm.rgb;
        float shape = smoothstep(0.42, 0.33, fabs(place.x)) * smoothstep(0.36, 0.29, fabs(place.y));
        half3 color = half3(0.052, 0.034, 0.024) + tone * half(shape * (0.085 + 0.95 * on * (0.78 + 0.22 * cos(place.x * 5))));
        color += tone * half(on * exp(-fabs(place.y) * 3.2) * 0.16);
        color += half3(0.10) * half(smoothstep(-0.12, -0.42, place.y) * inside);
        color += half3(0.66, 0.50, 0.28) * half(smoothstep(-2.4, -0.4, field) * smoothstep(0.2, 0.5, place.y + 0.3) * 0.5);
        return half4(color, 1) * half(inside);
    }
    float2 beside = abs(float2(at.x - box.z * 0.5, at.y - tall * 0.5)) - float2(box.z * 0.5 - 1, tall * 0.5 - 1) + 24;
    float field = length(max(beside, 0.0)) + min(max(beside.x, beside.y), 0.0) - 24;
    float inside = smoothstep(0.8, -0.8, field);
    if (inside <= 0) { return half4(0); }
    float pitch = 11.5;
    float which = floor(at.y / pitch);
    float round = (fract(at.y / pitch) - 0.5) * 2 / 0.80;
    float x = at.x / box.z * 2 - 1, y2 = at.y / tall * 2 - 1;
    // behind the bars a membrane moves
    float far = length(float2(x, y2 * tall / box.z));
    float beat = level * sin(far * 16 - time * 12) * exp(-far * 0.8);
    half3 color = half3(0.026, 0.016, 0.011) + warm.rgb * half(0.075 * max(beat, 0.0) + 0.050 * level * exp(-far * 2.0));
    if (fabs(round) < 1) {
        float lift = sqrt(1 - round * round);
        float3 normal = normalize(float3(0.02 * beat, -round, lift));
        float brushed2 = noise(float2(at.x * 0.045, which * 7.7)) * 0.5 + hash(float2(floor(at.x * 0.9), which)) * 0.10;
        float light = clamp(dot(normal, normalize(float3(0, 0.72, 0.60))), 0.0, 1.0);
        float across = exp(-pow((x + 0.34) / 0.52, 2.0));
        half3 brass = mix(half3(0.26, 0.165, 0.065), half3(0.92, 0.71, 0.37), half(light * (0.42 + 0.58 * across)));
        brass *= half(0.86 + 0.28 * brushed2);
        brass += half3(1.0, 0.92, 0.70) * half(pow(light, 22.0) * (0.22 + 0.62 * across));
        color = mix(color, brass, half(smoothstep(1.0, 0.86, fabs(round))));
    }
    // the frame is milled into the wood, so its upper edge lies in the shade
    float edge = smoothstep(-9.0, 0.0, field);
    color *= half(1 - 0.62 * edge * smoothstep(0.4, -1.0, y2));
    color += half3(0.78, 0.60, 0.32) * half(smoothstep(-2.2, -0.6, field) * (0.18 + 0.50 * smoothstep(-0.2, 1.0, y2)));
    return half4(clamp(color, half3(0), half3(1)), 1) * half(inside);
}

/// The knob: solid brass with a milled edge, and a face that was turned on a lathe.
[[ stitchable ]] half4 brassKnob(float2 position, float4 box, float press) {
    float2 at = (position - box.xy - box.zw * 0.5) / (box.z * 0.5) * float2(1, -1);
    float away = length(at), angle = atan2(at.y, at.x);
    float pixel = 2.4 / box.z;
    // teeth all around, for the fingers
    float outline = 0.915 + 0.011 * cos(angle * 72);
    float dark = shadow(at / 0.92, 1.0, 0.55) * 0.75;
    half4 behind = half4(0, 0, 0, half(dark * smoothstep(1.0, 0.94, away)));
    if (away > outline + pixel) { return behind; }
    float2 outward = at / max(away, 1e-3);
    float toLight = clamp(dot(outward, normalize(float2(-0.5, 0.85))), 0.0, 1.0);
    float face = smoothstep(0.795, 0.775, away);
    // light lies on turned metal in two wedges that meet in the middle
    float wedge = 0.62 * pow(fabs(cos(angle - 2.15)), 6.0) + 0.34 * pow(fabs(cos(angle - 0.55)), 10.0);
    float groove = hash(float2(floor(away * 70), 5)) - 0.5;
    float value = 0.50 + 0.42 * wedge + 0.05 * groove - 0.10 * press;
    float teeth = 0.26 + 0.55 * toLight + 0.30 * cos(angle * 72 + 0.9) * (0.35 + 0.65 * toLight);
    value = mix(teeth, value, face);
    // a chamfer between the two, polished
    float chamfer = beam(away - 0.785, 0.014);
    value = mix(value, 0.35 + 0.85 * clamp(dot(outward, normalize(float2(0.5, -0.85))) * -1.0, 0.0, 1.0), chamfer);
    half3 brass = mix(half3(0.24, 0.13, 0.045), half3(1.0, 0.80, 0.44), half(clamp(value, 0.0, 1.0)));
    brass += half3(half(0.32 * smoothstep(0.80, 1.05, value)));
    half4 knob = half4(min(brass + half(grain(position) / 150), half3(1)), 1);
    return mix(behind, knob, half(smoothstep(outline + pixel, outline - pixel, away)));
}
