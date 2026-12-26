#include "../Kit/Light.metal"

/// How high the console is at a distance from its middle: a glazed plate with a trough, and the button in it.
static float console(float2 at, float press) {
    float distance = length(at);
    float height = 0.20 * smoothstep(1.0, 0.90, distance);
    height -= 0.10 * between(distance, 0.545, 0.80, 0.030);
    float button = clamp(1 - distance / 0.50, 0.0, 1.0);
    height += (0.17 - 0.07 * press) * smoothstep(0.0, 0.16, button) + 0.05 * (1 - pow(1 - button, 2.0));
    // where a finger finds the middle
    height -= 0.030 * smoothstep(0.34, 0.0, distance);
    return height;
}

/// "Seramik Konsol": warm ceramic with an orange button. Sixty lamps in the trough follow the voice.
[[ stitchable ]] half4 ceramic(float2 position, float4 box, float radius, float time, float level, float press, half4 clay, half4 glaze, float isDark) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float distance = length(at);
    float pixel = 1.3 / radius;
    float dark = shadow(at, 1.0, 1.0) * mix(0.42, 0.85, isDark) * veil(position, box, 40);
    half4 behind = half4(half3(0.16, 0.08, 0.03) * half(dark * (1 - isDark)), half(dark));
    if (distance > 1 + pixel) { return behind; }
    float2 tiny = float2(0.004, 0);
    float here = console(at, press);
    float3 normal = normalize(float3((here - float2(console(at + tiny.xy, press), console(at + tiny.yx, press))) / tiny.x * 0.62, 1));
    bool isButton = distance < 0.515;
    half3 color = isButton ? glaze.rgb : clay.rgb;
    // fired clay is never quite even
    float speckle = smoothstep(0.80, 0.92, noise(at * 58)) * 0.10 + (clouds(at * 3.1) - 0.5) * 0.05;
    color *= half(isButton ? 1 + (clouds(at * 4 + 9) - 0.5) * 0.06 : 1 - speckle);
    float cavity = between(distance, 0.515, 0.565, 0.018) * 0.85 + between(distance, 0.545, 0.80, 0.03) * 0.06;
    half3 shown = lit(normal, color * half(isButton ? 1.12 : 1.16), isButton ? 0.95 : 0.55, cavity);
    // light that went a little way into the clay comes out warm
    shown += color * half3(0.10, 0.055, 0.02) * half(1 - cavity);
    // lamps
    float angle = atan2(at.x, at.y) / 6.28318 + 0.5;
    float turn = angle * 60;
    float which = floor(turn);
    float2 lampAt = float2((fract(turn) - 0.5) * 6.28318 * distance / 60, distance - 0.672);
    float dot2 = smoothstep(0.0135 + pixel, 0.0135 - pixel, length(lampAt));
    float middle = fabs(which / 60 - 0.5) * 2;
    float reach = 0.06 + 0.94 * level + 0.05 * sin(time * 9 + which * 0.8) * level;
    float on = smoothstep(middle - 0.03, middle + 0.03, reach);
    half3 hot = mix(glaze.rgb, half3(1, 0.82, 0.55), 0.55h);
    shown = mix(shown, mix(clay.rgb * 0.42h, hot * 1.25h, half(on)), half(dot2));
    shown += glaze.rgb * half(on * exp(-length(lampAt) / 0.030) * 0.55 * (isButton ? 0 : 1));
    return mix(behind, half4(clamp(shown + half(grain(position) / 180), half3(0), half3(1)), 1), half(smoothstep(1 + pixel, 1 - pixel, distance)));
}
