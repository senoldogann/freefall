#include "../Kit/Light.metal"

/// Signs in eleven columns and thirteen rows: a microphone, a question mark, a check mark, an exclamation mark.
constant ushort signs[4][13] = {
    { 0x0F8, 0x0F8, 0x0F8, 0x0F8, 0x4F9, 0x4F9, 0x4F9, 0x673, 0x306, 0x1FC, 0x020, 0x020, 0x0F8 },
    { 0x0F8, 0x18C, 0x18C, 0x00C, 0x018, 0x030, 0x070, 0x070, 0x000, 0x070, 0x070, 0x000, 0x000 },
    { 0x000, 0x001, 0x003, 0x006, 0x00C, 0x418, 0x630, 0x360, 0x1C0, 0x080, 0x000, 0x000, 0x000 },
    { 0x000, 0x070, 0x070, 0x070, 0x070, 0x070, 0x070, 0x070, 0x000, 0x070, 0x070, 0x000, 0x000 },
};

/// "Mekanik Şerit": slots milled into titanium, with a lamp in each of their steps.
[[ stitchable ]] half4 ledger(float2 position, float4 box, float time, float level, float sign, half4 hot) {
    float2 at = position - box.xy;
    // always fifteen rows, and as many columns as keep the slots square. Their number is odd, so that one is the middle
    float rows = 15, high = box.w / rows;
    float count = max(2 * floor((box.z / high - 1) / 2) + 1, 13.0), pitch = box.z / count;
    float2 cell = floor(float2(at.x / pitch, at.y / high));
    float2 place = float2(fract(at.x / pitch) - 0.5, fract(at.y / high) - 0.5) * float2(pitch, high);
    float2 size = float2(pitch * 0.33, high * 0.31);
    float2 beside = abs(place) - size + 1.4;
    float field = length(max(beside, 0.0)) + min(max(beside.x, beside.y), 0.0) - 1.4;
    float x = (cell.x + 0.5) / count * 2 - 1;
    float open = pow(max(1 - x * x, 0.0), 0.8);
    float voice = 0.5 + 0.5 * sin(cell.x * 1.7 + time * 9) * sin(cell.x * 0.63 - time * 5.3);
    float reach = 0.55 + (rows * 0.5 - 0.6) * open * (0.08 + level * (0.35 + 0.80 * voice));
    float away = fabs(cell.y - (rows - 1) * 0.5);
    float on = smoothstep(0.35, -0.15, away - reach);
    if (sign >= 0) {
        // a sign stands in the middle of the line. While something is being done, light runs along it instead
        int2 dot_ = int2(cell) - int2((int(count) - 11) / 2, (int(rows) - 13) / 2);
        bool isInside = dot_.x >= -1 && dot_.x <= 11;
        if (sign < 4) {
            if (isInside) { on = dot_.x >= 0 && dot_.x < 11 && dot_.y >= 0 && dot_.y < 13 && ((signs[int(sign)][dot_.y] >> (10 - dot_.x)) & 1) ? 1.0 : 0.0; }
        } else {
            float behind = fract(time * 0.55 - cell.x / count);
            on = max(on * 0.25, smoothstep(2.6, 0.4, away) * pow(1 - behind, 5.0));
        }
    }
    float inside = smoothstep(0.6, -0.4, field);
    // a slot is dark at its upper edge and catches light at its lower one
    half3 slot = half3(0.030, 0.032, 0.036) + half3(0.14, 0.15, 0.17) * half(smoothstep(0.0, size.y, place.y) * 0.5);
    half3 lamp = mix(hot.rgb, half3(1, 0.88, 0.70), half(exp(-dot(place, place) / (size.y * size.y * 1.1)) * 0.75));
    half3 color = mix(slot, lamp, half(on));
    float rim = smoothstep(1.6, 0.2, field) * (1 - inside);
    float shine = rim * smoothstep(-0.2, 1.0, place.y / (size.y + 2)) * 0.34;
    float glow = on * exp(-max(field, 0.0) / 5.5) * (1 - inside) * 0.42;
    float fade = smoothstep(0.0, 0.05, at.x / box.z) * smoothstep(1.0, 0.95, at.x / box.z);
    half3 total = color * half(inside) + half3(0.75, 0.80, 0.88) * half(shine) + hot.rgb * half(glow);
    float cover = clamp(inside + shine + glow, 0.0, 1.0);
    return half4(total, half(cover)) * half(fade);
}
