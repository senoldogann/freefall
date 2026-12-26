#include "../Kit/Light.metal"

/// One curtain of light: how bright it is at `at`, whose foot is a line that wanders over the sky.
static float curtain(float2 at, float seed, float time, float level) {
    float drift = time * 0.045;
    float foot = 0.34 + 0.085 * sin(at.x * 3.4 + seed * 2.7 + drift * 2) + 0.05 * sin(at.x * 7.9 - seed + drift * 3) + 0.06 * (clouds(float2(at.x * 2.1 + seed * 9, drift)) - 0.5);
    float above = foot - at.y;
    // folds, of which one sees the edge as a ray that reaches higher
    float fold = clouds(float2(at.x * 5.5 + seed * 13 + 0.6 * sin(at.y * 3 + drift * 4), drift * 1.4));
    float ray = 0.35 + 0.95 * pow(noise(float2(at.x * 34 + seed * 31 + fold * 5, drift * 6)), 1.8);
    float height = 0.10 + 0.34 * fold + 0.14 * level;
    float body = smoothstep(-0.012, 0.018, above) * exp(-max(above, 0.0) / height);
    return body * ray * smoothstep(0.18, 0.62, fold + 0.12);
}

/// "Kuzey Işığı": the light over the hills, the halo of the moon and the way it lays over the ice. It adds to the night behind it and covers none
/// of it. `moon` is where the moon stands and `radius` how large it is, in points.
[[ stitchable ]] half4 northernLight(float2 position, float4 box, float2 moon, float radius, float shore, float time, float level, half4 pale) {
    float line = box.y + box.w * shore;
    float2 at = float2((position.x - box.x) / box.z, (position.y - box.y) / (line - box.y));
    half3 light = half3(0);
    if (at.y < 1) {
        float2 field = float2(at.x * box.z / (line - box.y) * 1.15, at.y);
        float power = 0.80 + 0.95 * level;
        float one = curtain(field + float2(0.05, -0.36), 0.2, time, level), two = curtain(field + float2(0.62, -0.20), 1.9, time * 0.8, level), three = curtain(field + float2(-0.3, -0.05), 3.4, time * 1.2, level);
        float high = clamp(1 - at.y / 0.8, 0.0, 1.0);
        // green near its foot, violet where the air gets thin
        half3 low = half3(0.14, 0.95, 0.60), middle = half3(0.10, 0.74, 0.88), thin = half3(0.52, 0.27, 0.92);
        light = mix(low, thin, half(smoothstep(0.38, 0.85, high))) * half(one) + mix(middle, thin, half(smoothstep(0.45, 0.95, high))) * half(two * 0.75) + mix(low, middle, 0.4h) * half(three * 0.55);
        light *= half(power * smoothstep(1.0, 0.80, at.y) * (0.55 + 0.45 * smoothstep(0.0, 0.22, at.y)));
    }
    // ice in the air makes a ring around the moon
    float away = length(position - moon) / radius;
    float halo = 0.42 * exp(-max(away - 1, 0.0) * 1.9) + 0.13 * exp(-max(away - 1, 0.0) * 0.55) + (0.10 + 0.22 * level) * beam(away - 1.95 - 0.25 * level, 0.10);
    light += pale.rgb * half(halo * (0.75 + 0.6 * level) * (position.y < line ? 1.0 : 0.35));
    if (position.y > line) {
        float depth = (position.y - line) / radius;
        float aside = (position.x - moon.x) / radius;
        float glitter = noise(float2(aside * 3.0 + 9, depth * 17 - time * 0.35)) * 0.62 + noise(float2(aside * 9.0, depth * 41 + time * 0.5)) * 0.38;
        float way = exp(-pow(aside / (0.55 + 0.34 * depth), 2.0)) * smoothstep(0.42, 0.74, glitter) * exp(-depth * 0.62);
        light += pale.rgb * half(way * (0.30 + 0.45 * level));
    }
    light = min(light, half3(1));
    return half4(light, half(max(max(light.r, light.g), light.b) * 0.55h));
}

/// The moon, which is the button.
[[ stitchable ]] half4 moonDisc(float2 position, float4 box, float level, half4 pale) {
    float radius = min(box.z, box.w) * 0.5 - 1;
    float2 at = (position - box.xy - box.zw * 0.5) / radius;
    float away = length(at);
    float height = sqrt(max(1 - away * away, 0.0));
    float seas = smoothstep(0.42, 0.68, clouds(at * 1.7 + float2(4.2, 1.1))) * 0.20 + (clouds(at * 5.2 + 3) - 0.5) * 0.10;
    half3 color = pale.rgb * half((0.70 + 0.30 * height + 0.10 * level) * (1 - seas));
    float inside = smoothstep(1 + 1.0 / radius, 1 - 1.0 / radius, away);
    return half4(min(color, half3(1)) * half(inside), half(inside));
}

/// The night it shines on: stars, two ranges of hills, and a frozen lake that still shows some of the light.
[[ stitchable ]] half4 polarNight(float2 position, float4 box, float shore, half4 ground) {
    float2 at = (position - box.xy) / box.z;
    float line = shore * box.w / box.z;
    float high = clamp(1 - at.y / line, 0.0, 1.0);
    half3 color = mix(half3(0.030, 0.105, 0.138), half3(0.010, 0.026, 0.060), half(smoothstep(0.0, 0.8, high)));
    float2 cell = floor(position / 21);
    float2 star = (cell + 0.15 + 0.7 * float2(hash(cell), hash(cell + 17.3))) * 21;
    color += half3(step(0.55, hash(cell + 5.1)) * pow(hash(cell + 9.7), 4.0) * exp(-dot(position - star, position - star) / 0.55) * 0.85 * smoothstep(0.08, 0.4, high));
    float far = line - 0.050 - 0.105 * clouds(float2(at.x * 2.6 + 2, 1.5)), near = line - 0.010 - 0.10 * clouds(float2(at.x * 4.1 + 8, 7.5)) * smoothstep(0.05, 0.9, fabs(at.x - 0.42) * 2);
    color = mix(color, half3(0.022, 0.066, 0.092), half(smoothstep(far - 0.002, far + 0.002, at.y)));
    color = mix(color, half3(0.008, 0.024, 0.037), half(smoothstep(near - 0.002, near + 0.002, at.y)));
    if (at.y > line) {
        float depth = at.y - line;
        float ripple = noise(float2(at.x * 5.0 + 3, depth * 60)) * 0.6 + noise(float2(at.x * 13, depth * 130)) * 0.4;
        half3 ice = mix(half3(0.030, 0.150, 0.145), ground.rgb * 0.55h, half(smoothstep(0.0, 0.42, depth)));
        color = ice * half(0.55 + 0.75 * ripple * exp(-depth * 4.0));
        color = mix(color, ground.rgb * 0.55h, half(smoothstep(0.10, 0.60, depth)));
    }
    color += half3(0.10, 0.34, 0.29) * half(beam(at.y - line, 0.0035) * 0.45);
    return half4(color + half(grain(position) / 150), 1);
}
