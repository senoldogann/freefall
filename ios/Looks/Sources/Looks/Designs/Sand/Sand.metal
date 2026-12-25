#include "../Kit/Light.metal"

/// Where the sand lies: leaves in rings around the middle, one ring turned against the other.
static float mandala(float2 at, float time, float level) {
    float distance = length(at), angle = atan2(at.y, at.x);
    float sum = beam(distance - 0.155, 0.012) * 0.9;
    for (int ring = 0; ring < 5; ring++) {
        float own = float(ring);
        float leaves = 6 + own * 4;
        float turn = angle + (ring % 2 == 0 ? 1.0 : -1.0) * time * 0.06 + own * 0.26;
        float leaf = fabs(fract(turn / 6.28318 * leaves) - 0.5) * 2;
        float middle = 0.27 + own * 0.155 + level * 0.022 * sin(own * 1.9 - time * 7);
        float tall = 0.068;
        // the outline of a leaf that is pointed at its outer end
        float outline = middle - tall + 2 * tall * (1 - pow(leaf, 1.55));
        sum += beam(distance - outline, 0.0085) * smoothstep(1.0, 0.90, leaf) + beam(distance - (middle - tall * 0.95), 0.0065) * 0.55;
        sum += beam(length(float2((leaf) * 3.14159 / leaves * distance, distance - middle + 0.012)), 0.016) * 0.95;
    }
    return clamp(sum, 0.0, 1.25) * smoothstep(1.06, 0.98, distance);
}

/// "Kum Saati": a mandala of golden sand on dark felt. Every grain is one, and has its own shine.
[[ stitchable ]] half4 sand(float2 position, float4 box, float radius, float time, float level, float running, half4 gold) {
    float2 middle = box.xy + box.zw * 0.5;
    half3 color = half3(0);
    float cover = 0;
    // two layers of grains of about one and a half points, each in a cell of its own
    for (int layer = 0; layer < 3; layer++) {
        float size = layer == 0 ? 1.7 : layer == 1 ? 2.2 : 3.1;
        float2 cell = floor(position / size) + float(layer) * 91.7;
        float2 place = (floor(position / size) + 0.25 + 0.5 * float2(hash(cell + 2.1), hash(cell + 6.3))) * size;
        float2 at = (place - middle) / radius * float2(1, -1);
        // the voice makes the plate tremble, and grains jump
        float jump = level * 0.030 * (hash(cell + floor(time * 14)) - 0.5);
        // the middle is swept clean for the sign
        float amount = mandala(at * (1 + jump), time, level) * smoothstep(0.235, 0.265, length(at));
        float stray = 0.030 * smoothstep(1.25, 0.2, length(at));
        float chance = hash(cell + 11.9);
        if (chance > amount * 0.96 + stray) { continue; }
        float away = length(position - place);
        float grainSize = (layer == 0 ? 0.92 : 1.22) * (0.65 + 0.6 * hash(cell + 4.4));
        float shape = smoothstep(grainSize + 0.42, grainSize - 0.42, away);
        float tone = hash(cell + 8.8);
        half3 own = gold.rgb * half(0.42 + 0.75 * tone);
        own = mix(own, half3(1.0, 0.94, 0.76), half(step(0.93, tone) * 0.9));
        // while something is being done a hand goes round, as on a clock, and the sand behind it shines
        float hand = fract(atan2(at.x, at.y) / 6.28318 - time / 3.2);
        own *= half(mix(1.0, 0.42 + 1.05 * pow(hand, 3.0), running));
        // each lies a little to the lower right of its light
        own *= half(1.12 - 0.5 * clamp(dot(position - place, float2(0.6, 0.8)) / grainSize, -0.5, 1.0));
        color = mix(color, own, half(shape));
        cover = max(cover, shape);
    }
    float2 at = (position - middle) / radius;
    float glow = exp(-length(at) / 0.8) * (0.05 + 0.10 * level);
    color = color * half(cover) + gold.rgb * half(glow * (1 - cover));
    return half4(min(color, half3(1)), half(max(cover, glow)));
}
