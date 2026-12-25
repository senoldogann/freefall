#include "../Kit/Light.metal"

/// How high the land lies.
static float land(float2 at, float time, float level) {
    float drift = time * 0.06;
    float hills = clouds(at * 1.15 + float2(drift, -drift * 0.7)) * 1.5 + 0.35 * noise(at * 3.1 + 7.0 - drift);
    float away = length(at - float2(0.0, 0.1));
    // the voice throws a stone into it
    return hills + level * 0.30 * sin(away * 7.5 - time * 7) * exp(-away * 0.75);
}

/// "Kinetik Dalga": lines of equal height, as on a map of the deep sea.
[[ stitchable ]] half4 contours(float2 position, float4 box, float time, float level, half4 line, half4 bright) {
    float2 at = (position - box.xy - box.zw * float2(0.5, 0.5)) / box.z * 3.1;
    float height = land(at, time, level);
    float2 tiny = float2(0.012, 0);
    float2 slope = float2(land(at + tiny.xy, time, level), land(at + tiny.yx, time, level)) - height;
    float steep = max(length(slope) / tiny.x, 0.25);
    float count = 13.0;
    float scaled = height * count;
    float near = fabs(fract(scaled) - 0.5) - 0.5;
    // the same width everywhere, however steep it is
    float points = fabs(near) / (steep * count) * box.z / 3.1;
    float index = floor(scaled + 0.5);
    bool isFifth = fmod(fabs(index), 5.0) < 0.5;
    float width = isFifth ? 1.15 : 0.6;
    float drawn = smoothstep(width + 0.65, width - 0.35, points);
    // a lamp far to the left gives the land its shape
    float3 normal = normalize(float3(-slope / tiny.x * 0.55, 1));
    float light = clamp(dot(normal, normalize(float3(-0.6, 0.55, 0.6))), 0.0, 1.0);
    float high = smoothstep(0.55, 1.35, height);
    half3 color = mix(line.rgb, bright.rgb, half(clamp(high * 0.8 + level * 0.3, 0.0, 1.0)));
    float strength = drawn * (isFifth ? 1.0 : 0.55) * (0.35 + 0.95 * light);
    float fill = pow(light, 2.4) * 0.16 + high * 0.07;
    // it ends above the words
    float2 place = (position - box.xy) / box.zw;
    float open = (0.25 + 0.75 * smoothstep(0.16, 0.34, place.y)) * smoothstep(0.0, 0.10, place.y) * smoothstep(1.0, 0.70, place.y);
    float alpha = clamp(strength + fill, 0.0, 1.0) * open;
    return half4(color * half(alpha), half(alpha));
}
