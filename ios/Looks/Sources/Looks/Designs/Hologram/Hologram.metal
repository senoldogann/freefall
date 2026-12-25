#include "../Kit/Light.metal"

/// "Hologram": a ring of thin glass that shows other colours from every side.
[[ stitchable ]] half4 hologram(float2 position, float4 box, float radius, float time, float level, float isDark) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float pixel = 1.3 / radius;
    half3 color = half3(0);
    float cover = 0;
    // three shells inside each other, each leaning a little more
    for (int shell = 2; shell >= 0; shell--) {
        float own = float(shell);
        float lean = 0.36 + own * 0.42 + time * 0.16 * (1 + own * 0.4);
        float2 axis = float2(cos(lean), sin(lean));
        float2 turned = float2(dot(at, axis), dot(at, float2(-axis.y, axis.x)));
        float flat = 0.70 + 0.10 * own;
        float2 round = float2(turned.x, turned.y / flat);
        float distance = length(round);
        float2 outward = distance > 1e-4 ? round / distance : float2(0);
        float middle = 0.70 + 0.045 * own, thick = (0.225 - 0.045 * own) * (1 + 0.16 * level * sin(atan2(round.y, round.x) * 4 + time * 5 + own));
        float across = (distance - middle) / thick;
        float inside = smoothstep(1 + pixel / thick, 1 - pixel / thick, fabs(across));
        if (inside <= 0) { continue; }
        float height = sqrt(max(1 - across * across, 1e-3));
        float3 normal = normalize(float3(axis * outward.x * across + float2(-axis.y, axis.x) * outward.y * across, height));
        float3 ray = reflect(float3(0, 0, -1), normal);
        float facing = clamp(normal.z, 0.0, 1.0);
        // the thinner the film looks, the farther its colour has gone round
        half3 hue = film(0.62 + 0.95 * facing + 0.16 * normal.y + 0.10 * own + time * 0.04);
        half3 body = mix(half3(0.70, 0.63, 0.92), hue, half(0.42 + 0.30 * (1 - facing)));
        float edge = pow(1 - facing, 2.2);
        float strength = (0.16 + 0.72 * edge + 0.10 * level) * (1 - 0.18 * own);
        half3 shown = body * half(mix(0.92, 1.0, isDark));
        shown = mix(shown, half3(1), half(clamp(studio(ray) * (0.45 + 0.5 * edge), 0.0, 1.0)));
        float alpha = clamp(strength + studio(ray) * 0.55, 0.0, 1.0) * inside;
        color = mix(color, shown, half(alpha));
        cover = cover + (1 - cover) * alpha;
    }
    float2 fall = at - float2(0.04, -1.10);
    float dark = exp(-dot(fall * float2(1.1, 5.2), fall * float2(1.1, 5.2)) * 1.3);
    half3 pool = film(0.55 + at.x * 0.35) * 0.35h + half3(0.42, 0.34, 0.66);
    float below = dark * 0.30 * (1 - cover);
    half4 drawn = half4(color, half(cover)) + half4(pool * half(below), half(below));
    // rgb of the shells was mixed over nothing, so it has to be weighed once
    return half4(min(drawn.rgb, half3(drawn.a)), drawn.a) * half(veil(position, box, 30));
}
