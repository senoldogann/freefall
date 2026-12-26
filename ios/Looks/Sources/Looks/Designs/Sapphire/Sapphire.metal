#include "../Kit/Light.metal"

/// "Safir Mekanizma": a watch dial with engine turning under a dome of sapphire. The hand is the voice.
[[ stitchable ]] half4 sapphire(float2 position, float4 box, float radius, float time, float level, half4 ice) {
    float2 at = (position - box.xy - box.zw * 0.5) / radius * float2(1, -1);
    float distance = length(at);
    float angle = atan2(at.y, at.x);
    float pixel = 1.3 / radius;
    float dark = shadow(at, 1.0, 1.0) * 0.85 * veil(position, box, 40);
    half4 behind = half4(0, 0, 0, half(dark));
    if (distance > 1 + pixel) { return behind; }
    float2 outward = distance > 1e-4 ? at / distance : float2(0);
    half3 color;
    float3 normal = float3(0, 0, 1);
    if (distance > 0.905) {
        // a case of white gold
        float round = (distance - 0.9525) / 0.0475;
        normal = normalize(float3(outward * round * 1.35, 1));
        half3 gold = mix(half3(0.20, 0.23, 0.28), half3(0.82, 0.87, 0.95), half(0.5 + 0.5 * dot(normal, normalize(float3(-0.5, 0.75, 0.35)))));
        color = gold * half(0.55 + 0.45 * fabs(sin(angle * 90)) * step(0.955, distance) + 0.45 * step(distance, 0.955)) + half3(studio(reflect(float3(0, 0, -1), normal)) * 0.8);
    } else {
        // waves cut into the metal, turned a little with every round
        float ripple = sin(angle * 36 + 2.2 * sin(distance * 26)) * smoothstep(0.10, 0.4, distance);
        float cut = cos(distance * 118 + ripple * 1.5);
        float2 across = float2(-outward.y, outward.x);
        normal = normalize(float3(outward * cut * 0.42 + across * ripple * 0.16, 1));
        float3 key = normalize(float3(-0.45, 0.8, 0.55));
        float diffuse = clamp(dot(normal, key), 0.0, 1.0);
        // the sun of a dial: two bright wedges opposite each other
        float wedge = pow(fabs(dot(outward, normalize(float2(-0.55, 0.83)))), 5.0) + 0.35 * pow(fabs(dot(outward, normalize(float2(0.83, 0.55)))), 9.0);
        half3 deep = mix(half3(0.012, 0.055, 0.170), half3(0.045, 0.200, 0.520), half(diffuse * 0.75 + wedge * 0.55));
        deep += half3(0.16, 0.42, 0.85) * half(pow(diffuse, 14.0) * (0.30 + 1.3 * wedge));
        color = deep * half(1 - 0.60 * smoothstep(0.55, 0.92, distance));
        // minutes, applied and polished
        float turn = fract(angle / 6.28318 * 60 + 0.5) - 0.5;
        float side = fabs(turn) * 6.28318 * distance / 60;
        bool isHour = fmod(fabs(floor(angle / 6.28318 * 60 + 0.5)), 5.0) < 0.5;
        float marker = smoothstep((isHour ? 0.0105 : 0.0036) + pixel, (isHour ? 0.0105 : 0.0036) - pixel, side) * between(distance, isHour ? 0.735 : 0.805, 0.862, pixel);
        color = mix(color, half3(0.80, 0.88, 0.98) * half(0.65 + 0.35 * step(0, turn)), half(marker * (isHour ? 1.0 : 0.75)));
        // the arc of the voice
        float from = 0.75 * 3.14159, spread = 1.5 * 3.14159;
        float along = fmod(from - angle + 6.28318 * 2, 6.28318) / spread;
        float reach = clamp(0.10 + 0.88 * level + 0.02 * sin(time * 8), 0.0, 1.0);
        float ring = fabs(distance - 0.655);
        float rail = smoothstep(0.012 + pixel, 0.012 - pixel, ring) * step(along, 1.0);
        float on = step(along, reach);
        color = mix(color, half3(0.010, 0.030, 0.085), half(rail * 0.75));
        color += ice.rgb * half(on * (beam(ring, 0.009) * 1.05 + exp(-ring / 0.035) * 0.34) * step(along, 1.0));
        float2 tip = 0.655 * float2(cos(from - reach * spread), sin(from - reach * spread));
        color += half3(1) * half(exp(-dot(at - tip, at - tip) / 0.0007)) + ice.rgb * half(exp(-dot(at - tip, at - tip) / 0.010) * 0.7);
    }
    // the dome: light slides over all of it
    float3 dome = normalize(float3(at * 0.62, 1));
    float3 ray = reflect(float3(0, 0, -1), dome);
    float fresnel = 0.03 + 0.97 * pow(1 - dome.z, 3.0);
    color += half3(0.75, 0.87, 1.0) * half(studio(ray) * (0.10 + fresnel) + smoothstep(0.35, 0.95, dot(outward, normalize(float2(-0.6, 0.8))) * distance) * 0.05);
    return mix(behind, half4(clamp(color + half(grain(position) / 200), half3(0), half3(1)), 1), half(smoothstep(1 + pixel, 1 - pixel, distance)));
}
