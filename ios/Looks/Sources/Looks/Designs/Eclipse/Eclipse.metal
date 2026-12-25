#include "../Kit/Light.metal"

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
    half3 color = mix(ground.rgb, plain(haze), half(haze.a * exp(-pow(length(at - float2(0.5, 0.62)) * 1.35, 2.0))));
    float2 cell = floor(position / 26);
    float2 star = (cell + 0.15 + 0.7 * float2(hash(cell), hash(cell + 17.3))) * 26;
    float size = hash(cell + 5.1);
    float shine = step(0.62, size) * pow(hash(cell + 9.7), 3.0) * exp(-dot(position - star, position - star) / (0.25 + 0.5 * size));
    return half4(color + half3(shine * 0.75) + half(grain(position) / 200), 1);
}
