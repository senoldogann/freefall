#include "../Kit/Light.metal"

/// Thin rings that run outward from the lens: how much of a line lies at `away`, which is counted in its radii.
static float rings(float away, float time, float level) {
    float sum = 0;
    for (int index = 0; index < 5; index++) {
        float way = fract(float(index) / 5 + time * 0.085);
        float radius = 0.6 + way * 2.1;
        float width = 0.004 + 0.007 * level;
        sum += smoothstep(width + 0.007, width - 0.002, fabs(away - radius)) * pow(1 - way, 1.2) * smoothstep(0, 0.12, way);
    }
    return sum;
}

/// What stands behind the lens: air full of light, with large soft colours in it, far out of focus. `at` is counted in radii of the
/// lens, y upward.
static half3 air(float2 at, float time, float level, half3 ground, half3 cool, half3 warm, half3 third, half3 line, float isDark) {
    float drift = time * 0.10;
    float2 one = at - float2(-1.55 + 0.10 * sin(drift), 1.05), two = at - float2(1.60, -0.55 + 0.12 * cos(drift * 1.3)), three = at - float2(1.25 + 0.08 * cos(drift), 1.55), four = at - float2(-1.35, -1.25);
    half3 color = ground;
    float strength = mix(0.86, 0.95, isDark) * (1 + 0.25 * level);
    color = mix(color, cool, half(min(strength * exp(-dot(one, one) * 0.62), 1.0)));
    color = mix(color, warm, half(min(strength * 0.92 * exp(-dot(two, two) * 0.72), 1.0)));
    color = mix(color, third, half(min(strength * 0.72 * exp(-dot(three, three) * 0.85), 1.0)));
    color = mix(color, third, half(min(strength * 0.42 * exp(-dot(four, four) * 0.80), 1.0)));
    color = mix(color, line, half(min(rings(length(at), time, level) * mix(0.42, 0.55, isDark) * (0.8 + 0.6 * level), 1.0)));
    return color;
}

/// "Sıvı Cam": a thick lens that hangs in the air and turns everything behind it upside down. `radius` is in points.
[[ stitchable ]] half4 liquidLens(float2 position, float4 box, float2 centre, float radius, float time, float level, half4 ground, half4 cool, half4 warm, half4 third, half4 line, float isDark) {
    float2 at = (position - centre) / radius * float2(1, -1);
    float away = length(at), pixel = 1.2 / radius;
    half3 behind = air(at, time, level, ground.rgb, cool.rgb, warm.rgb, third.rgb, line.rgb, isDark);
    // what the lens keeps from the air below it, and the bright spot in which it gathers that light
    float2 fall = (at - float2(0.05, -1.34)) * float2(1.0, 4.6);
    float shade = exp(-dot(fall, fall) * 1.25) * mix(0.30, 0.62, isDark);
    behind *= half3(1) - (half3(1) - mix(cool.rgb, half3(0.02), half(isDark * 0.8))) * half(shade);
    float2 spot = (at - float2(0.05, -1.34)) * float2(2.2, 12);
    behind += mix(half3(1), warm.rgb, 0.45h) * half(exp(-dot(spot, spot) * 1.4) * mix(0.50, 0.34, isDark) * (0.8 + 0.7 * level));
    if (away > 1 + pixel) { return half4(min(behind + half(grain(position) / 210), half3(1)), 1); }

    // nearly flat in the middle and round at its edge
    float edge = min(away, 0.9995), power = 3.2;
    float body_ = 1 - pow(edge, power);
    float slope = pow(edge, power - 1) * pow(max(body_, 1e-4), 1 / power - 1);
    float2 outward = away > 1e-4 ? at / away : float2(0);
    // the voice runs over the glass
    float swell = level * (0.20 * sin(away * 15 - time * 10) + 0.08 * sin(away * 27 - time * 17)) * smoothstep(1.0, 0.3, away) * smoothstep(0.0, 0.25, away);
    float3 normal = normalize(float3(outward * (slope * 0.8 + swell), 1));
    // a lens as thick as this shows the world behind it upside down, and smaller the closer to its edge. Each colour goes its own way
    half3 through;
    for (int color = 0; color < 3; color++) {
        float own = 1 + 0.045 * float(color - 1);
        float2 seen = -at * (1.30 + 1.75 * pow(edge, 3.0)) * own - outward * swell * 1.6;
        through[color] = air(seen, time, level, ground.rgb, cool.rgb, warm.rgb, third.rgb, line.rgb, isDark)[color];
    }
    // glass is clearest where the sign stands
    through = mix(through, mix(half3(1), ground.rgb * 1.3h, half(isDark)), half(mix(0.34, 0.10, isDark) * smoothstep(0.72, 0.10, away)));
    float below = smoothstep(0.0, 1.0, dot(outward, normalize(float2(0.35, -0.94)))) * smoothstep(0.62, 1.0, away);
    through *= half(1 - mix(0.20, 0.30, isDark) * smoothstep(0.70, 0.985, away) - 0.14 * below);
    // what the lamps leave on it
    float3 ray = reflect(float3(0, 0, -1), normal);
    float fresnel = 0.045 + 0.955 * pow(1 - normal.z, 4.0);
    float shine = studio(ray) * (0.15 + 0.95 * fresnel) * 1.15;
    float glow = pow(max(dot(outward, normalize(float2(0.5, -0.85))), 0.0), 3.0) * smoothstep(0.66, 0.92, away) * smoothstep(1.0, 0.955, away);
    float rim = smoothstep(0.945, 0.985, away) * smoothstep(1.0, 0.985, away);
    half3 color = through + half3(shine) + mix(half3(1), warm.rgb, 0.35h) * half(glow * 0.55 * (1 + 0.5 * level));
    color += half3(rim * (0.18 + 0.72 * smoothstep(-0.2, 0.9, dot(outward, normalize(float2(-0.5, 0.85))))));
    color = mix(behind, min(color, half3(1)), half(smoothstep(1 + pixel, 1 - pixel, away)));
    return half4(color + half(grain(position) / 210), 1);
}
