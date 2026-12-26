#include "../Kit/Light.metal"

/// Uncoated paper: fibres, a little cloudiness, and light that falls over it from the side.
[[ stitchable ]] half4 paper(float2 position, float4 box, half4 ground, float warmth) {
    float2 at = (position - box.xy) / box.z;
    float cloud = clouds(at * 2.3) - 0.5;
    float fibre = noise(float2(position.x * 0.55 + 14 * noise(position * 0.02), position.y * 0.09)) * 0.5 + noise(float2(position.x * 0.10, position.y * 0.60 + 11 * noise(position * 0.017))) * 0.5 - 0.5;
    float speck = step(0.9965, hash(floor(position / 1.6))) * 0.10;
    float fall = smoothstep(0.0, 2.3, length(at - float2(0.15, 0.0)));
    half3 color = ground.rgb * half(1.012 + cloud * 0.022 + fibre * 0.034 - speck - 0.055 * fall * warmth);
    return half4(color + half(grain(position) / 90), 1);
}

/// One line of ink from edge to edge. A pen that is pressed leaves more of it.
[[ stitchable ]] half4 penLine(float2 position, float4 box, float time, float level, half4 ink) {
    float x = (position.x - box.x) / box.z * 2 - 1;
    float y = position.y - box.y - box.w * 0.5;
    float open = pow(max(1 - x * x, 0.0), 1.2);
    float swing = box.w * (0.030 + 0.40 * level) * open;
    float line = swing * (sin(x * 9 - time * 6) * 0.60 + sin(x * 17 + time * 9) * 0.28 + sin(x * 31 - time * 13) * 0.16);
    float width = 0.85 + 1.15 * open * (0.35 + level) + 0.35 * noise(float2(position.x * 0.12, 3));
    float away = fabs(y - line);
    float drawn = smoothstep(width + 0.7, width - 0.4, away) * smoothstep(0.0, 0.06, 1 - fabs(x));
    // it dries lighter where the paper drank it
    float dry = 0.86 + 0.14 * noise(position * 0.35);
    return ink * half(drawn * dry);
}
