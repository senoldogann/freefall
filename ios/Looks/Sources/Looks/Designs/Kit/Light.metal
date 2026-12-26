#pragma once
#include <metal_stdlib>
#include <SwiftUI/SwiftUI.h>
using namespace metal;

// Light and air that the looks share. Each look has its own shader next to its stage and includes this one.

/// One lamp of the studio as somebody sees it who looks along `ray`: a rectangle with soft edges.
static inline float lamp(float3 ray, float3 toward, float2 size, float softness) {
    float3 forward = normalize(toward);
    float3 right = normalize(cross(float3(0, 1, 0), forward));
    float3 up = cross(forward, right);
    float depth = dot(ray, forward);
    if (depth <= 0) { return 0; }
    float2 at = abs(float2(dot(ray, right), dot(ray, up)) / depth) - size;
    return smoothstep(softness, -softness, max(at.x, at.y));
}

/// The long lamp above the left shoulder, the small one behind it, and a strip of light from below.
static inline float studio(float3 ray) {
    float key = lamp(ray, float3(-0.62, 0.92, 0.75), float2(0.52, 0.2), 0.1);
    float back = lamp(ray, float3(0.95, 0.35, 0.5), float2(0.09, 0.5), 0.07) * 0.55;
    float floorLight = lamp(ray, float3(0.35, -1.0, 0.55), float2(0.75, 0.1), 0.16) * 0.45;
    return key + back + floorLight;
}

/// The colour alone. SwiftUI hands a colour over already weighed with its opacity.
static inline half3 plain(half4 color) { return color.rgb / max(color.a, 0.001h); }

/// Grain that is too fine to be seen, and keeps wide gradients from showing steps.
static inline float grain(float2 position) {
    return fract(sin(dot(position, float2(12.9898, 78.233))) * 43758.5453) - 0.5;
}

/// Fades out toward the edges of the place something is drawn in, so that nothing is ever cut.
static inline float veil(float2 position, float4 box, float width) {
    float2 inside = min(position - box.xy, box.xy + box.zw - position);
    return smoothstep(0, width, inside.x) * smoothstep(0, width, inside.y);
}

static inline float hash(float2 at) { return fract(sin(dot(at, float2(127.1, 311.7))) * 43758.5453); }

static inline float noise(float2 at) {
    float2 cell = floor(at), part = fract(at);
    part = part * part * (3 - 2 * part);
    return mix(mix(hash(cell), hash(cell + float2(1, 0)), part.x), mix(hash(cell + float2(0, 1)), hash(cell + float2(1, 1)), part.x), part.y);
}

static inline float clouds(float2 at) {
    float sum = 0, share = 0.5;
    for (int index = 0; index < 5; index++) {
        sum += noise(at) * share;
        at = float2x2(1.6, 1.2, -1.2, 1.6) * at;
        share *= 0.5;
    }
    return sum;
}

/// A light that is brightest on a line and fades to both sides of it.
static inline float beam(float away, float width) { return exp(-away * away / (width * width)); }

/// All colours of a thin film, one after the other, for `phase` 0...1.
static inline half3 film(float phase) {
    return half3(0.5 + 0.5 * cos(6.28318 * (float3(phase) + float3(0.0, 0.33, 0.67))));
}

/// How a thing looks under the lamps of the studio. `gloss` is 0 for paper and 1 for glaze, `cavity` how deep it lies.
static inline half3 lit(float3 normal, half3 color, float gloss, float cavity) {
    float3 key = normalize(float3(-0.48, 0.72, 0.60));
    float wrap = clamp((dot(normal, key) + 0.32) / 1.32, 0.0, 1.0);
    float sky = 0.5 + 0.5 * normal.y;
    half3 shade = color * half(0.34 + 0.26 * sky + 0.74 * wrap * wrap) * half(1 - 0.72 * cavity);
    float3 ray = reflect(float3(0, 0, -1), normal);
    float fresnel = 0.04 + 0.96 * pow(1 - max(normal.z, 0.0), 5.0);
    float mirrored = studio(ray) * (0.10 + 0.85 * fresnel) * gloss;
    float soft = pow(max(dot(ray, key), 0.0), 9.0) * 0.16 * (1 - gloss * 0.5);
    return shade + half3(mirrored + soft * (1 - cavity));
}

/// The soft shadow of a round thing that lies on something, and the light that is missing close to it.
static inline float shadow(float2 at, float radius, float height) {
    float2 fall = at - float2(0.10, -0.16) * height;
    float wide = smoothstep(radius + 0.55 * height, radius - 0.30 * height, length(fall));
    float close = smoothstep(radius + 0.10 * height, radius - 0.02, length(at - float2(0.02, -0.03) * height));
    return max(wide * 0.62, close * 0.55);
}

/// 1 between `low` and `high`, with edges as soft as `soft`.
static inline float between(float value, float low, float high, float soft) { return smoothstep(low - soft, low + soft, value) * smoothstep(high + soft, high - soft, value); }
