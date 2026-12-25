#include "../Kit/Light.metal"

/// How high the land lies. Around the button it rises to a summit.
static float land(float2 at, float2 wide, float time, float level) {
    float drift = time * 0.05;
    float away = length(at);
    float hills = clouds(wide * 0.62 + float2(drift + 3.1, -drift * 0.7)) * 1.35 + 0.22 * noise(wide * 1.7 + 7.0 - drift);
    float summit = 1.75 * exp(-away * 0.62) + 0.10 * exp(-away * 0.5) * sin(atan2(at.y, at.x) * 3 + 0.7);
    // the voice throws a stone into it
    float wave = level * 0.22 * sin(away * 4.6 - time * 7) * exp(-away * 0.36);
    return mix(summit, hills, smoothstep(0.8, 3.4, away)) + 0.35 * summit + wave;
}

/// "Kinetik Dalga": lines of equal height, as on a map of the deep sea. `reach` is the radius of the button in points.
[[ stitchable ]] half4 contours(float2 position, float4 box, float2 centre, float reach, float time, float level, half4 line, half4 bright, half4 ground) {
    float2 at = (position - centre) / reach;
    // the hills are as large as they are, however small the button is
    float2 wide = (position - centre) / 72;
    float height = land(at, wide, time, level);
    float2 tiny = float2(0.02, 0);
    float2 slope = (float2(land(at + tiny.xy, wide + tiny.xy * reach / 72, time, level), land(at + tiny.yx, wide + tiny.yx * reach / 72, time, level)) - height) / tiny.x;
    float steep = max(length(slope), 0.05);
    float count = 11.0;
    float scaled = height * count;
    // the same width everywhere, however steep it is
    float points = fabs(fabs(fract(scaled) - 0.5) - 0.5) / (steep * count) * reach;
    bool isFifth = fmod(fabs(floor(scaled + 0.5)), 5.0) < 0.5;
    float width = isFifth ? 1.25 : 0.62;
    float drawn = smoothstep(width + 0.7, width - 0.4, points);
    // a lamp far to the left gives the land its shape
    float3 normal = normalize(float3(-slope * 0.62, 1));
    float light = clamp(dot(normal, normalize(float3(-0.55, -0.60, 0.62))), 0.0, 1.0);
    float away = length(at);
    float near = smoothstep(3.6, 0.9, away);
    half3 color = mix(line.rgb, bright.rgb, half(clamp(near * 0.75 + level * 0.25, 0.0, 1.0)));
    // where the words are the map is only guessed at
    float seen = mix(0.10, 1.0, smoothstep(4.6, 1.5, away)) * smoothstep(0.98, 1.06, away);
    float strength = drawn * (isFifth ? 1.0 : 0.50) * (0.30 + 0.95 * light) * seen;
    half3 floorTone = ground.rgb + line.rgb * half((pow(light, 2.2) * 0.17 + near * 0.05) * mix(0.35, 1.0, seen));
    // the summit is flat and lit from within
    float top = smoothstep(1.06, 0.98, away);
    half3 plate = mix(ground.rgb * 1.2h, line.rgb, half(0.42 + 0.30 * level + 0.22 * (0.5 - 0.5 * at.y)));
    float rim = smoothstep(0.93, 0.985, away) * smoothstep(1.03, 1.0, away);
    half3 shown = mix(floorTone, color, half(strength));
    shown = mix(shown, plate + half3(half(rim * 0.55)), half(top));
    return half4(min(shown + half(grain(position) / 200), half3(1)), 1);
}
