#include "../Kit/Light.metal"

static float bulb(float2 at) {
    // a round head on a neck that gets narrower
    float head = length(at - float2(0, 0.22)) - 0.62;
    float2 neck = abs(at - float2(0, -0.52)) - float2(0.215, 0.34);
    float below = length(max(neck, 0.0)) + min(max(neck.x, neck.y), 0.0) - 0.05;
    float near = max(0.42 - fabs(head - below), 0.0) / 0.42;
    return min(head, below) - near * near * 0.42 * 0.25;
}

/// How far a place is from the wire, which goes up, winds its way across and comes down again.
static float wire(float2 at, float time, float level) {
    float x = clamp(at.x, -0.30, 0.30);
    float open = 1 - pow(fabs(x) / 0.30, 4.0) * 0.6;
    float shake = level * 0.030 * sin(x * 40 + time * 26) * open;
    float line = 0.27 + open * (0.085 + 0.05 * level) * sin(x * 52 + time * 2.0 * level) + shake;
    // the slope would make it look thicker where it is steep
    float rise = open * (0.085 + 0.05 * level) * 52 * cos(x * 52 + time * 2.0 * level);
    float across = fabs(at.y - line) / sqrt(1 + rise * rise);
    float coil = max(across, (fabs(at.x) - 0.30));
    float posts = max(fabs(fabs(at.x) - 0.30 + (0.27 - at.y) * 0.22) , max(at.y - 0.27, -0.62 - at.y));
    return min(fabs(at.x) <= 0.302 ? coil : 1.0, 1.0) < posts ? coil : posts + 0.004;
}

/// "Kehribar Lamba": a wire that glows in smoked glass.
[[ stitchable ]] half4 lamp2(float2 position, float4 box, float radius, float time, float level, half4 amber) {
    float2 at = (position - box.xy - box.zw * float2(0.5, 0.48)) / radius * float2(1, -1);
    float pixel = 1.3 / radius;
    float power = 0.50 + 0.75 * level;
    float field = bulb(at);
    float away = length(at - float2(0, 0.27));
    half3 air = amber.rgb * half((exp(-away / 0.55) * 0.42 + exp(-away / 1.6) * 0.16) * power);
    air *= half(veil(position, box, 70));
    half4 behind = half4(air, max(max(air.r, air.g), air.b));
    // the socket: brass with a thread
    if (at.y < -0.86 && at.y > -1.26 && fabs(at.x) < 0.27) {
        float round = at.x / 0.27;
        float thread2 = 0.5 + 0.5 * sin(at.y * 72 + round * 0.9);
        float3 normal = normalize(float3(round * 1.25, 0.55 * cos(at.y * 72 + round * 0.9), 1));
        half3 brass = half3(0.60, 0.43, 0.21) * half(0.20 + 0.85 * clamp(dot(normal, normalize(float3(-0.5, 0.6, 0.62))), 0.0, 1.0)) * half(0.62 + 0.38 * thread2);
        brass += half3(1, 0.86, 0.6) * half(studio(reflect(float3(0, 0, -1), normal)) * 0.42) + amber.rgb * half(0.16 * power * smoothstep(-1.1, -0.86, at.y));
        float side = smoothstep(1.0, 0.96, fabs(round)) * between(at.y, -1.25, -0.87, 0.006);
        behind = mix(behind, half4(brass, 1), half(side));
    }
    if (field > pixel) { return behind; }
    float2 tiny = float2(0.005, 0);
    float2 slope = (float2(bulb(at + tiny.xy), bulb(at + tiny.yx)) - field) / tiny.x;
    float inside = clamp(-field / 0.50, 0.0, 1.0);
    float steep = pow(1 - inside, 2.2);
    float3 normal = normalize(float3(slope * steep * 1.9, 1));
    // smoke in the glass, and the light in the smoke
    half3 color = half3(0.105, 0.080, 0.055) * half(0.55 + 0.45 * steep);
    color += amber.rgb * half((exp(-away / 0.26) * 0.75 + exp(-away / 0.7) * 0.26) * power);
    float near = wire(at, time, level);
    color += amber.rgb * half(exp(-max(near, 0.0) / 0.030) * 0.72 * power);
    color = mix(color, half3(1.0, 0.95, 0.80), half(clamp(smoothstep(0.0105, 0.0035, near) * (0.75 + 0.5 * level), 0.0, 1.0)));
    float3 ray = reflect(float3(0, 0, -1), normal);
    float fresnel = 0.05 + 0.95 * pow(1 - normal.z, 2.8);
    color += half3(0.95, 0.92, 0.88) * half(studio(ray) * (0.10 + 0.70 * fresnel));
    color += amber.rgb * half(smoothstep(0.10, 0.0, inside) * 0.34 * power);
    return mix(behind, half4(min(color + half(grain(position) / 160), half3(1)), 1), half(smoothstep(pixel, -pixel, field)));
}
