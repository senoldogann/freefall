#include "../Kit/Light.metal"

/// "Kızıl Güneş": a sun printed with vermilion on handmade paper. Mist lies in front of it, and the voice makes its edge swim.
[[ stitchable ]] half4 redSun(float2 position, float4 box, float radius, float time, float level, half4 red, half4 ground) {
    float2 at = (position - box.xy - box.zw * float2(0.5, 0.46)) / radius * float2(1, -1);
    // hot air
    float low = smoothstep(1.1, -1.1, at.y);
    at.x += level * 0.055 * low * sin(at.y * 21 + time * 8) + level * 0.020 * sin(at.y * 47 - time * 13);
    float angle = atan2(at.y, at.x);
    float uneven = 0.006 * (noise(float2(cos(angle), sin(angle)) * 9) - 0.5) + 0.004 * (noise(position * 0.5) - 0.5);
    float distance = length(at) + uneven;
    float pixel = 1.3 / radius;
    float disc = smoothstep(1 + pixel, 1 - pixel, distance);
    // ink that was pressed on with a pad lies thicker at its edge, and thin where the paper is rough
    float press = 0.90 + 0.10 * smoothstep(0.80, 0.99, distance) - 0.16 * pow(noise(position * 0.42), 3.0) - 0.10 * (clouds(at * 2.4) - 0.4);
    half3 sun = mix(red.rgb, red.rgb * half3(0.86, 0.66, 0.62), half(smoothstep(0.6, -1.0, at.y) * 0.55));
    float cover = disc * clamp(press, 0.0, 1.0);
    // three bands of mist, wider toward the horizon
    float mist = 0;
    for (int index = 0; index < 4; index++) {
        float own = float(index);
        float line = -0.28 - own * 0.20 + 0.035 * sin(at.x * (1.7 + own * 0.5) + own * 2.1 + time * 0.22);
        float width = 0.012 + own * 0.024;
        mist = max(mist, smoothstep(width, width * 0.25, fabs(at.y - line)) * (0.62 + 0.12 * own));
    }
    cover *= 1 - clamp(mist, 0.0, 1.0) * 0.94;
    // the sun colours the air around it
    float glow = exp(-max(distance - 1, 0.0) / 0.30) * (0.085 + 0.13 * level) * (1 - disc);
    float open = veil(position, box, 40);
    float total = cover + (1 - cover) * glow * open;
    return half4(sun * half(cover) + red.rgb * half((1 - cover) * glow * open), half(total));
}
