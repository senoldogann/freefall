#include <metal_stdlib>
#include <SwiftUI/SwiftUI.h>
using namespace metal;

// How light falls on the things of the material looks. Every one of them is worked out for each pixel from its height, so that it
// bends what lies behind it and reflects the lamps of one and the same studio.

/// One lamp of the studio as somebody sees it who looks along `ray`: a rectangle with soft edges.
static float lamp(float3 ray, float3 toward, float2 size, float softness) {
    float3 forward = normalize(toward);
    float3 right = normalize(cross(float3(0, 1, 0), forward));
    float3 up = cross(forward, right);
    float depth = dot(ray, forward);
    if (depth <= 0) { return 0; }
    float2 at = abs(float2(dot(ray, right), dot(ray, up)) / depth) - size;
    return smoothstep(softness, -softness, max(at.x, at.y));
}

/// The long lamp above the left shoulder, the small one behind it, and a strip of light from below.
static float studio(float3 ray) {
    float key = lamp(ray, float3(-0.62, 0.92, 0.75), float2(0.52, 0.2), 0.1);
    float back = lamp(ray, float3(0.95, 0.35, 0.5), float2(0.09, 0.5), 0.07) * 0.55;
    float floorLight = lamp(ray, float3(0.35, -1.0, 0.55), float2(0.75, 0.1), 0.16) * 0.45;
    return key + back + floorLight;
}

/// Thin rings that run outward from the middle: how much of a line lies at `distance`, which is counted in radii of the thing in the middle.
static float rings(float distance, float time, float level) {
    float sum = 0;
    for (int index = 0; index < 5; index++) {
        float way = fract(float(index) / 5 + time * 0.085);
        float radius = 0.5 + way * 1.55;
        float width = 0.004 + 0.007 * level;
        float line = smoothstep(width + 0.006, width - 0.002, fabs(distance - radius));
        sum += line * pow(1 - way, 1.3) * smoothstep(0, 0.12, way);
    }
    return sum;
}

/// Grain that is too fine to be seen, and keeps wide gradients from showing steps.
static float grain(float2 position) {
    return fract(sin(dot(position, float2(12.9898, 78.233))) * 43758.5453) - 0.5;
}

/// Fades out toward the edges of the place something is drawn in, so that nothing is ever cut.
static float veil(float2 position, float4 box, float width) {
    float2 inside = min(position - box.xy, box.xy + box.zw - position);
    return smoothstep(0, width, inside.x) * smoothstep(0, width, inside.y);
}

/// The air of a studio: light from the upper left, a glow where the thing hangs, and a floor that begins far below.
[[ stitchable ]] half4 studioAir(float2 position, float4 box, half4 ground, half4 light, half4 dusk, float horizon) {
    float2 at = (position - box.xy) / box.zw;
    float2 square = float2(at.x, at.y * box.w / box.z);
    half3 color = ground.rgb;
    color = mix(color, light.rgb, half(light.a * exp(-pow(length(square - float2(0.18, 0.1)) * 1.25, 2.0))));
    color = mix(color, light.rgb, half(0.55 * light.a * exp(-pow(length(square - float2(0.5, 0.78)) * 1.7, 2.0))));
    color = mix(color, dusk.rgb, half(dusk.a * smoothstep(0.35, 1.35, length(square - float2(0.32, 0.7)))));
    float floorLine = smoothstep(horizon - 0.16, horizon + 0.10, at.y);
    color = mix(color, dusk.rgb, half(0.35 * dusk.a * floorLine));
    return half4(color + half(grain(position) / 180), 1);
}

/// "Sıvı Cam": a thick lens that hangs in the air. `radius` is in points.
[[ stitchable ]] half4 liquidLens(float2 position, float4 box, float radius, float time, float level, half4 ground, half4 deep, half4 line, float isDark) {
    float2 middle = box.xy + box.zw * 0.5;
    // y grows upward from here on
    float2 at = (position - middle) / radius * float2(1, -1);
    float distance = length(at);
    float pixel = 1.2 / radius;
    float open = veil(position, box, 46);
    // what stands behind everything: the air is there already, so only the rings and the shadow are drawn on it
    float ring = rings(distance, time, level) * mix(0.55, 0.7, isDark) * (0.75 + 0.6 * level);
    half4 behind = line * half(ring);
    float2 fall = at - float2(0.06, -1.27);
    float far = dot(fall * float2(0.95, 5.2), fall * float2(0.95, 5.2));
    // the lens keeps light away from the ground, and what it takes it gathers in one place
    float shade = exp(-far * 1.5) * mix(0.26, 0.6, isDark);
    behind = half4(behind.rgb * half(1 - shade) + deep.rgb * half(shade * mix(0.5, 0.05, isDark)), max(behind.a, half(shade)));
    float caustic = exp(-dot(fall * float2(1.9, 13), fall * float2(1.9, 13)) * 1.7) * mix(0.8, 0.42, isDark) * (0.8 + 0.6 * level);
    behind += half4(half3(mix(half3(1), line.rgb, half(0.35 + 0.3 * isDark))) * half(caustic), half(caustic) * (1 - behind.a));
    behind *= half(open);
    if (distance > 1 + pixel) { return behind; }

    // the height of the lens: nearly flat in the middle and round at its edge
    float edge = min(distance, 0.9995);
    float power = 3.0;
    float body = 1 - pow(edge, power);
    float slope = pow(edge, power - 1) * pow(max(body, 1e-4), 1 / power - 1);
    float2 outward = distance > 1e-4 ? at / distance : float2(0);
    // the voice runs over the glass
    float swell = level * (0.20 * sin(distance * 15 - time * 10) + 0.08 * sin(distance * 27 - time * 17)) * smoothstep(1.0, 0.3, distance) * smoothstep(0.0, 0.25, distance);
    float3 normal = normalize(float3(outward * (slope * 0.8 + swell), 1));

    // glass bends the three colours each a little more than the one before
    half3 through;
    for (int color = 0; color < 3; color++) {
        float bend = 0.36 + 0.05 * float(color);
        float2 seen = at - normal.xy * bend * (0.55 + 0.95 * (1 - normal.z));
        float from = length(seen);
        float light = 0.5 + 0.5 * dot(normalize(float2(-0.5, 0.85)), clamp(seen, -1.4, 1.4) * 0.75);
        // at night the glass gathers what light there is, and carries the colour of the look
        float lit = mix(min(ground[color] * 1.06 + 0.05, 1.0), ground[color] * 1.4 + deep[color] * 0.42 + 0.03, isDark);
        float base = mix(ground[color] * mix(0.86, 1.0, isDark) + 0.10 * isDark * deep[color], lit, light);
        float drawn = rings(from, time, level) * mix(0.75, 1.0, isDark);
        through[color] = half(mix(base, float(line[color]), min(drawn, 1.0)));
    }
    // thick glass takes light away where one looks through more of it, most at its lower edge
    float thick = smoothstep(0.5, 1.0, distance);
    float below = smoothstep(0.0, 1.0, dot(outward, normalize(float2(0.35, -0.94)))) * thick;
    float above = smoothstep(0.3, 1.0, dot(outward, normalize(float2(-0.4, 0.92)))) * smoothstep(0.72, 0.99, distance);
    through = mix(through, deep.rgb, half(thick * mix(0.24, 0.26, isDark) + below * mix(0.34, 0.26, isDark) + above * mix(0.18, 0.05, isDark)));

    // what the lamps leave on it
    float3 ray = reflect(float3(0, 0, -1), normal);
    float fresnel = 0.045 + 0.955 * pow(1 - normal.z, 4.0);
    float shine = studio(ray) * (0.13 + 0.9 * fresnel) * 1.2;
    // light that entered above comes out again on the other side
    float glow = pow(max(dot(outward, normalize(float2(0.5, -0.85))), 0.0), 4.0) * smoothstep(0.6, 0.9, distance) * smoothstep(1.0, 0.955, distance);
    float rim = smoothstep(0.95, 0.99, distance) * mix(0.7, 0.45, isDark);
    half3 color = through + half3(shine);
    color += mix(half3(1), line.rgb, half(0.3)) * half(glow * mix(0.62, 0.5, isDark) * (1 + 0.5 * level));
    color += half3(rim * (0.25 + 0.75 * smoothstep(-0.2, 0.9, dot(outward, normalize(float2(-0.5, 0.85))))));
    half4 glass = half4(min(color + half(grain(position) / 200), half3(1)), 1);
    return mix(behind, glass, half(smoothstep(1 + pixel, 1 - pixel, distance)));
}

// "Sıvı Cıva"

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
    color = mix(color, wall * 1.6h, half(smoothstep(-0.25, -0.95, up) * 0.75));
    color *= half(1 - 0.72 * exp(-pow((up + 0.04) / 0.10, 2.0)));
    return color + half3(studio(ray) * 0.85);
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
    float2 step = float2(0.006, 0);
    float3 heights;
    for (int index = 0; index < 3; index++) {
        float2 there = at + (index == 1 ? step.xy : index == 2 ? step.yx : float2(0));
        float depth = clamp(-quicksilver(there, time, level) / 0.62, 0.0, 1.0);
        float ripple = level * 0.0085 * sin(length(there) * 21 - time * 10) * smoothstep(0.1, 0.5, depth);
        heights[index] = 0.62 * sqrt(1 - (1 - depth) * (1 - depth)) + ripple;
    }
    float3 normal = normalize(float3((heights.x - heights.yz) / step.x, 1));
    float3 ray = reflect(float3(0, 0, -1), normal);
    half3 color = mirrored(ray, ground.rgb * 0.6h, wall.rgb);
    // at its very edge everything is mirrored, a little colder
    color = mix(color, half3(0.86, 0.91, 1.0), half(0.35 * pow(1 - normal.z, 5.0)));
    half4 drop = half4(clamp(color + half(grain(position) / 200), half3(0), half3(1)), 1);
    return mix(behind, drop, half(smoothstep(pixel, -pixel, field)));
}

// "Güneş Tutulması"

static float hash(float2 at) { return fract(sin(dot(at, float2(127.1, 311.7))) * 43758.5453); }

static float noise(float2 at) {
    float2 cell = floor(at), part = fract(at);
    part = part * part * (3 - 2 * part);
    return mix(mix(hash(cell), hash(cell + float2(1, 0)), part.x), mix(hash(cell + float2(0, 1)), hash(cell + float2(1, 1)), part.x), part.y);
}

static float clouds(float2 at) {
    float sum = 0, share = 0.5;
    for (int index = 0; index < 5; index++) {
        sum += noise(at) * share;
        at = float2x2(1.6, 1.2, -1.2, 1.6) * at;
        share *= 0.5;
    }
    return sum;
}

/// The moon in front of the sun. What shines around it grows with the voice.
[[ stitchable ]] half4 corona(float2 position, float4 box, float radius, float time, float level, half4 light, half4 warm) {
    float2 middle = box.xy + box.zw * 0.5;
    float2 at = (position - middle) / radius * float2(1, -1);
    float distance = length(at);
    float angle = atan2(at.y, at.x);
    float pixel = 1.2 / radius;
    // the streamers stand still at the moon and drift farther out. Two samples hide where the angle begins anew
    float2 round = float2(cos(angle), sin(angle));
    float drift = time * 0.05;
    float ray = clouds(round * 2.1 + float2(0, distance * 0.55 - drift));
    float fine = clouds(round * 7.5 + float2(distance * 0.9 - drift * 2, 3.7));
    float reach = 0.30 + 0.34 * level + 0.42 * smoothstep(0.42, 0.75, ray) + 0.10 * (0.5 + 0.5 * cos(angle * 2));
    float out = max(distance - 1, 0.0);
    float streamer = exp(-out / (reach * 0.52)) * (0.42 + 1.05 * pow(fine, 1.6)) * smoothstep(0.25, 0.62, ray + 0.16);
    float glow = exp(-out / 0.075) * 0.95 + exp(-out / 0.42) * 0.22 * (1 + level);
    // light that finds its way through a valley of the moon
    float2 bead = at - float2(cos(0.86), sin(0.86));
    float diamond = exp(-dot(bead, bead) / (0.0016 + 0.0014 * level)) * 1.5 + exp(-dot(bead, bead) / 0.045) * 0.5;
    float flare = exp(-fabs(bead.x * 0.64 + bead.y * 0.77) * 46) * exp(-length(bead) * 2.6) * 0.5;
    float edge = smoothstep(0.03, 0.0, fabs(distance - 1)) * 0.95;
    float sum = (streamer + glow) * smoothstep(1 - pixel, 1 + pixel, distance) + edge;
    half3 color = mix(warm.rgb, light.rgb, half(clamp(sum * 0.9, 0.0, 1.0))) * half(sum) + light.rgb * half(diamond + flare);
    // the night side is not quite black: the earth shines on it
    float inside = smoothstep(1 + pixel, 1 - pixel, distance);
    float seas = clouds(at * 2.3 + 4.2);
    half3 moon = half3(0.030, 0.031, 0.037) + half3(0.030, 0.033, 0.042) * half(smoothstep(0.35, 0.7, seas)) * half(0.4 + 0.6 * smoothstep(1.0, -0.6, dot(at, normalize(float2(0.65, 0.76)))));
    moon += warm.rgb * half(0.20 * exp(-(1 - min(distance, 1.0)) / 0.035));
    color = mix(color, moon + light.rgb * half(diamond), half(inside));
    float strength = clamp(max(max(color.r, color.g), color.b), 0.0h, 1.0h);
    float alpha = max(float(strength), inside);
    return half4(min(color, half3(1)), half(alpha)) * half(veil(position, box, 60));
}

/// A night sky: nearly black, with stars that are only seen on the second look.
[[ stitchable ]] half4 nightSky(float2 position, float4 box, half4 ground, half4 haze) {
    float2 at = (position - box.xy) / box.z;
    half3 color = mix(ground.rgb, haze.rgb, half(haze.a * exp(-pow(length(at - float2(0.5, 0.62)) * 1.35, 2.0))));
    float2 cell = floor(position / 26);
    float2 star = (cell + 0.15 + 0.7 * float2(hash(cell), hash(cell + 17.3))) * 26;
    float size = hash(cell + 5.1);
    float shine = step(0.62, size) * pow(hash(cell + 9.7), 3.0) * exp(-dot(position - star, position - star) / (0.25 + 0.5 * size));
    return half4(color + half3(shine * 0.75) + half(grain(position) / 200), 1);
}
