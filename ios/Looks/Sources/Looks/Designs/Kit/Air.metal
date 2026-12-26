#include "Light.metal"

/// The air of a studio: light from the upper left, a glow where the thing hangs, and a floor that begins far below.
[[ stitchable ]] half4 studioAir(float2 position, float4 box, half4 ground, half4 light, half4 dusk, float horizon) {
    float2 at = (position - box.xy) / box.zw;
    float2 square = float2(at.x, at.y * box.w / box.z);
    half3 color = ground.rgb;
    color = mix(color, plain(light), half(light.a * exp(-pow(length(square - float2(0.18, 0.1)) * 1.25, 2.0))));
    color = mix(color, plain(light), half(0.55 * light.a * exp(-pow(length(square - float2(0.5, 0.78)) * 1.7, 2.0))));
    color = mix(color, plain(dusk), half(dusk.a * smoothstep(0.35, 1.35, length(square - float2(0.32, 0.7)))));
    float floorLine = smoothstep(horizon - 0.16, horizon + 0.10, at.y);
    color = mix(color, plain(dusk), half(0.35 * dusk.a * floorLine));
    return half4(color + half(grain(position) / 180), 1);
}

/// The ground as it is without a drawing, laid under words. It has no edge anywhere: over the last `soft` points it fades out.
[[ stitchable ]] half4 calm(float2 position, float4 box, float soft, float strength, half4 ground) {
    float2 beyond = max(fabs(position - box.xy - box.zw * 0.5) - box.zw * 0.5 + soft, 0.0);
    float strong = strength * (1 - smoothstep(0.0, soft, length(beyond)));
    return half4(ground.rgb * half(strong), half(strong));
}
