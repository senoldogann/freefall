#include "../Kit/Light.metal"

static float join(float one, float other, float width) {
    float near = max(width - fabs(one - other), 0.0) / width;
    return min(one, other) - near * near * width * 0.25;
}

/// How far a place is from the metal, below nought inside it. Drops leave the big one and fall back into it.
static float quicksilver(float2 at, float time, float level) {
    float angle = atan2(at.y, at.x);
    float wave = 0.012 * sin(angle * 3 + time * 0.9) + level * (0.026 * sin(angle * 5 - time * 5.5) + 0.010 * sin(angle * 9 + time * 8));
    float field = length(at) - 0.80 - wave;
    for (int index = 0; index < 5; index++) {
        float own = float(index);
        float turn = own * 2.4 + 0.55 + time * (0.30 + 0.05 * own);
        float away = 0.90 + 0.26 * sin(time * 0.75 + own * 1.9 + 0.8) + 0.12 * level;
        float size = 0.085 + 0.045 * fract(own * 0.62);
        field = join(field, length(at - away * float2(cos(turn), sin(turn))) - size, 0.24);
    }
    return field;
}

/// What a mirror sees in this studio: a bright ceiling, a dark line where the walls meet the floor, and the lamps. The line lies below
/// the middle, so that a sign in the middle stands on something bright.
static half3 mirrored(float3 ray, half3 floorColor, half3 wall) {
    float up = ray.y + 0.42;
    half3 color = mix(wall * 0.55h, half3(0.93, 0.95, 0.98), half(smoothstep(-0.02, 0.75, up)));
    color = mix(color, floorColor, half(smoothstep(0.03, -0.10, up)));
    color = mix(color, wall * 0.9h, half(smoothstep(-0.10, -0.95, up) * 0.6));
    color *= half(1 - 0.72 * exp(-pow((up + 0.04) / 0.10, 2.0)));
    // the lamps above only: one from below would draw a mouth into the drop
    float lamps = lamp(ray, float3(-0.62, 0.92, 0.75), float2(0.52, 0.2), 0.1) + 0.55 * lamp(ray, float3(0.95, 0.35, 0.5), float2(0.09, 0.5), 0.07);
    return color + half3(half(lamps * 0.85));
}

[[ stitchable ]] half4 liquidMetal(float2 position, float4 box, float radius, float time, float level, half4 ground, half4 wall) {
    float2 middle = box.xy + box.zw * 0.5;
    float2 at = (position - middle) / radius * float2(1, -1);
    float pixel = 1.3 / radius;
    float field = quicksilver(at, time, level);
    // it hangs above a floor as dark and smooth as itself
    float2 fall = at - float2(0.03, -1.12);
    float shade = exp(-dot(fall * float2(0.95, 4.6), fall * float2(0.95, 4.6)) * 1.3) * 0.75;
    float2 below = float2(at.x, -2.28 - at.y);
    float image = smoothstep(0.10, -0.25, quicksilver(below * float2(1, 1.7) + float2(0, 0.82), time, level)) * 0.16;
    half4 behind = half4(half3(image) * half3(0.75, 0.8, 0.9), half(max(shade, image))) * half(veil(position, box, 46));
    if (field > pixel) { return behind; }

    // its height rises quickly from the edge and is flat in the middle, like every drop
    float2 tiny = float2(0.006, 0);
    float3 heights;
    for (int index = 0; index < 3; index++) {
        float2 there = at + (index == 1 ? tiny.xy : index == 2 ? tiny.yx : float2(0));
        float depth = clamp(-quicksilver(there, time, level) / 0.62, 0.0, 1.0);
        float ripple = level * 0.0085 * sin(length(there) * 21 - time * 10) * smoothstep(0.1, 0.5, depth);
        heights[index] = 0.62 * sqrt(1 - (1 - depth) * (1 - depth)) + ripple;
    }
    float3 normal = normalize(float3((heights.x - heights.yz) / tiny.x, 1));
    float3 ray = reflect(float3(0, 0, -1), normal);
    half3 color = mirrored(ray, ground.rgb * 0.6h, wall.rgb);
    // at its very edge everything is mirrored, a little colder
    color = mix(color, half3(0.86, 0.91, 1.0), half(0.35 * pow(1 - normal.z, 5.0)));
    half4 drop = half4(clamp(color + half(grain(position) / 200), half3(0), half3(1)), 1);
    return mix(behind, drop, half(smoothstep(pixel, -pixel, field)));
}
