#include "../Kit/Light.metal"

/// How high a tile stands. The voice lifts them, one after the other.
static float lifted(float2 cell, float time, float level, float2 middle) {
    float away = length(cell - middle);
    return level * (0.5 + 0.5 * sin(away * 1.35 - time * 7)) * exp(-away * 0.20) + 0.10 * noise(cell * 1.7 + 4);
}

/// "Manyetik Karolar": tiles of dark ceramic on a magnet, with a thread of silver that finds its way between them.
[[ stitchable ]] half4 tiles(float2 position, float4 box, float time, float level, half4 clay, half4 silver) {
    float count = 7;
    float size = box.z / count;
    float2 at = (position - box.xy) / size;
    float2 middle = float2((count - 1) * 0.5, floor(box.w / size * 0.5) );
    float2 cell = floor(at);
    float high = lifted(cell, time, level, middle);
    float2 place = (fract(at) - 0.5) * float2(1, -1);
    float grown = 0.445 + 0.022 * high;
    float2 beside = abs(place) - grown + 0.10;
    float field = length(max(beside, 0.0)) + min(max(beside.x, beside.y), 0.0) - 0.10;
    float pixel = 1.2 / size;
    half3 gap = half3(0.018, 0.019, 0.022);
    // the shadow of a tile that stands higher than its neighbours
    float inside = smoothstep(pixel, -pixel, field);
    float2 outward = normalize(max(beside, 0.0) + 1e-4) * sign(place);
    if (max(beside.x, beside.y) < 0) { outward = beside.x > beside.y ? float2(sign(place.x), 0) : float2(0, sign(place.y)); }
    float bevel = smoothstep(-0.070, 0.0, field);
    // each hangs a little askew
    float2 lean = (float2(hash(cell + 1.3), hash(cell + 5.9)) - 0.5) * 0.10 + float2(0.30, -0.24) * high * (hash(cell + 9.1) - 0.35);
    float3 normal = normalize(float3(outward * bevel * 1.15 + lean + 0.10 * place, 1));
    float speckle = (clouds(at * 3.3) - 0.5) * 0.16;
    half3 color = lit(normal, clay.rgb * half(1.05 + speckle + 0.75 * high), 0.70, 0);
    color = mix(gap, color, half(inside));
    // silver runs over them where the voice is
    float x = (position.x - box.x) / box.z * 2 - 1;
    float y = (position.y - box.y) / box.w - 0.5;
    float open = pow(max(1 - x * x, 0.0), 0.9);
    float line = open * (0.030 + 0.20 * level) * (sin(x * 6.2 - time * 4.2) + 0.5 * sin(x * 13 + time * 6.1));
    float width = 0.0105 + 0.011 * open * (0.4 + level);
    float across = (y - line) / width;
    if (fabs(across) < 1.25) {
        float round = clamp(across, -1.0, 1.0);
        float3 bent = normalize(float3(0, -round * 1.35, sqrt(max(1 - round * round, 0.02))));
        float up = bent.y;
        half3 metal = mix(half3(0.20, 0.22, 0.26), silver.rgb, half(smoothstep(-0.25, 0.65, up)));
        metal += half3(0.75) * half(pow(max(dot(bent, normalize(float3(-0.3, 0.7, 0.6))), 0.0), 18.0));
        color = mix(color, metal, half(smoothstep(1.08, 0.92, fabs(across)) * smoothstep(1.0, 0.94, fabs(x))));
    } else {
        color *= half(1 - 0.42 * smoothstep(3.4, 1.0, fabs(across - 0.9)) * open);
    }
    float2 edge = (position - box.xy) / box.zw;
    float fade = smoothstep(0.0, 0.16, edge.y) * smoothstep(1.0, 0.80, edge.y);
    return half4(clamp(color, half3(0), half3(1)) * half(fade), half(fade));
}
