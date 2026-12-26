#include "../Kit/Light.metal"

/// The distance to a square with round corners.
static float square(float2 at, float half_, float round) {
    float2 beside = fabs(at) - half_ + round;
    return length(max(beside, 0.0)) + min(max(beside.x, beside.y), 0.0) - round;
}

/// A tile of glazed clay: `at` is counted from its middle, `field` is negative inside. y grows downward here.
static half3 glazed(float2 at, float field, float bevel, float high, half3 clay, float2 lean) {
    float2 outward = fabs(at.x) > fabs(at.y) ? float2(sign(at.x), 0) : float2(0, sign(at.y));
    float rise = smoothstep(-bevel, 0.0, field);
    float3 normal = normalize(float3((outward * rise * 1.05 + lean) * float2(1, -1), 1));
    return lit(normal, clay * half(1 + 0.55 * high), 0.70, 0);
}

/// Where the thread of silver runs at `x`, in tiles from the middle.
static float strand(float x, float time, float level) {
    float open = exp(-x * x / 7.0);
    return open * (0.10 + 0.42 * level) * (sin(x * 2.9 - time * 4.2) + 0.5 * sin(x * 6.1 + time * 6.1));
}

/// Draws the thread over what is there already.
static half3 withSilver(half3 color, float2 at, float time, float level, half3 silver, float strength) {
    float line = strand(at.x, time, level), tiny = 0.01;
    float steep = (strand(at.x + tiny, time, level) - line) / tiny;
    // below the sign on the large tile, or it would strike it through
    float away = (at.y - 0.40 - line) / sqrt(1 + steep * steep);
    float width = 0.026 + 0.018 * level;
    color *= half(1 - 0.42 * strength * smoothstep(width * 4.5, width, fabs(away - width * 0.9)));
    float across = away / width;
    if (fabs(across) < 1) {
        float3 bent = normalize(float3(0, -across, sqrt(1 - across * across) + 0.12));
        half3 metal = mix(half3(0.22, 0.24, 0.28), silver, half(smoothstep(-0.35, 0.6, bent.y)));
        metal += half3(0.8) * half(pow(max(dot(bent, normalize(float3(-0.2, 0.65, 0.7))), 0.0), 16.0));
        color = mix(color, metal, half(strength * smoothstep(1.0, 0.86, fabs(across))));
    }
    return color;
}

/// "Manyetik Karolar", the wall: small tiles around the large one, which the voice lifts off the magnet. `size` is the side of a small
/// one in points.
[[ stitchable ]] half4 tileWall(float2 position, float4 box, float2 centre, float size, float time, float level, half4 clay, half4 silver, half4 ground) {
    float2 at = (position - centre) / size;
    float2 cell = floor(at);
    float2 place = fract(at) - 0.5;
    float far = max(fabs(at.x), fabs(at.y));
    // rings of tiles around the large one
    float ring = max(fabs(cell.x + 0.5), fabs(cell.y + 0.5));
    float high = level * (0.5 + 0.5 * sin(ring * 1.9 - time * 6)) * exp(-ring * 0.30) + 0.10 * noise(cell * 1.7 + 4);
    float field = square(place, 0.462 + 0.012 * high, 0.11);
    float pixel = 1.2 / size;
    float2 lean = (float2(hash(cell + 1.3), hash(cell + 5.9)) - 0.5) * 0.08 + float2(0.24, 0.20) * high * (hash(cell + 9.1) - 0.35) + 0.09 * place;
    float speckle = (clouds(at * 3.1) - 0.5) * 0.14;
    half3 tile = glazed(place, field, 0.075, high + speckle, clay.rgb, lean);
    // light comes out from under the large tile
    float around = square(position - centre, size, size * 0.22) / size;
    half3 gap = ground.rgb * 0.32h + silver.rgb * half((0.10 + 0.85 * level) * exp(-max(around, 0.0) * 5.5));
    half3 color = mix(gap, tile, half(smoothstep(pixel, -pixel, field)));
    color *= half(1 - 0.50 * smoothstep(0.34, 0.0, square(position - centre - float2(5, 9), size, size * 0.22) / size));
    color = withSilver(color, at, time, level, silver.rgb, smoothstep(3.0, 1.2, fabs(at.x)));
    // the farther away, the more the wall is only guessed at: words lie on it
    float seen = mix(0.13, 1.0, smoothstep(3.6, 1.25, far));
    return half4(mix(ground.rgb, clamp(color, half3(0), half3(1)), half(seen)) + half(grain(position) / 220), 1);
}

/// The large tile, which goes in under a finger.
[[ stitchable ]] half4 tileKey(float2 position, float4 box, float time, float level, float pressed, half4 clay, half4 silver) {
    float size = box.z * 0.5;
    float2 at = (position - box.xy - box.zw * 0.5) / size;
    float field = square(at, 0.955 - 0.012 * pressed, 0.20);
    float pixel = 1.2 / size;
    float speckle = (clouds(at * 3.1 + 11) - 0.5) * 0.12;
    half3 color = glazed(at, field, 0.10 - 0.05 * pressed, 0.55 + speckle - 0.7 * pressed + 0.25 * level, clay.rgb, 0.10 * at);
    color = withSilver(color, at, time, level, silver.rgb, 1);
    float inside = smoothstep(pixel, -pixel, field);
    return half4(clamp(color, half3(0), half3(1)) * half(inside), half(inside));
}
