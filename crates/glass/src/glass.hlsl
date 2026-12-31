// The material. Positions and lengths are in device pixels, origin at the top left of the drawing; colours are sRGB
// values. The optics come from liquid-glass-rust (squircle profile, Snell's law at 1.5, split colours, melting boxes);
// the body, the tint and the lens are made for a bar that people read all day: strong on the rim, calm in the middle.

cbuffer Frame : register(b0) {
    float4 res;      // width, height, pixels per unit, how many boxes
    float4 look;     // exposure, already in sRGB values, where the drawing starts in the monitor
    float4 desk;     // size of the monitor, presence, light mode (0 dark glass, 1 light glass)
    float4 boxes[4]; // centre and half size
    float4 shape[4]; // radius, corner exponent, glow, how clear
    float4 glow[4];  // where the touch is
    float4 own[4];   // how much it bends, frost (as a blur level), how much color, how strong the light on its rim is
    float4 hue[4];   // a color of its own, and how much it takes the place of the common one
    float4 a;        // bevel, depth, frost (blur level over a busy place), how clear
    float4 b;        // dispersion, light x, light y, melting distance
    float4 c;        // shadow size, shadow strength, where the second colour starts to come and where it is alone
    float4 tint;     // colour and how much
    float4 tint_to;  // the second colour, and whether it comes downwards
    float4 lens;     // centre and half size
    float4 lens_a;   // radius, exponent, bevel, depth
    float4 lens_b;   // dispersion, presence, veil of light, -
    float4 lens_c;   // the colour the drop picks up from what lies on it, and how much
};
cbuffer Step : register(b1) { float4 to; };  // size of the target

Texture2D<float4> t0 : register(t0);
SamplerState smp : register(s0);

float lum(float3 k) { return dot(k, float3(0.2126, 0.7152, 0.0722)); }
float top(float3 k) { return max(k.r, max(k.g, k.b)); }
float3 grey(float3 k, float s) { return max(lerp(lum(k).xxx, k, s), 0.0); }
float hash(float2 p) {
    float3 q = frac(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}

float4 vs_full(uint i : SV_VertexID) : SV_Position { return float4(i == 1 ? 3.0 : -1.0, i == 2 ? -3.0 : 1.0, 0.0, 1.0); }

// ---------------------------------------------------------------- what is behind

float4 ps_desk(float4 at : SV_Position) : SV_Target {
    // past the end of the monitor its last pixels go on, so that glass near the border has something to bend
    float2 p = clamp(floor(at.xy) + look.zw, 0.0, desk.xy - 1.0);
    float3 k = t0.Load(int3(p, 0)).rgb;
    if (look.y < 0.5) {
        k = saturate(k * look.x);
        k = k <= 0.0031308 ? k * 12.92 : 1.055 * pow(abs(k), 1.0 / 2.4) - 0.055;
    }
    // alpha keeps the square of the light: its blurred copies tell how busy a place is
    float l = lum(k);
    return float4(k, l * l);
}
// One step down, 13 taps: no shimmer.
float4 ps_down(float4 at : SV_Position) : SV_Target {
    float w, h;
    t0.GetDimensions(w, h);
    float2 px = 1.0 / float2(w, h);
    float2 uv = at.xy / to.xy;
    float4 s = t0.SampleLevel(smp, uv, 0) * 0.125;
    [unroll] for (int y = -1; y <= 1; y++)
        [unroll] for (int x = -1; x <= 1; x++)
            if (x != 0 || y != 0) s += t0.SampleLevel(smp, uv + float2(x, y) * 2.0 * px, 0) * ((x == 0 || y == 0) ? 0.0625 : 0.03125);
    s += (t0.SampleLevel(smp, uv + px, 0) + t0.SampleLevel(smp, uv - px, 0) + t0.SampleLevel(smp, uv + float2(px.x, -px.y), 0) + t0.SampleLevel(smp, uv + float2(-px.x, px.y), 0)) * 0.125;
    return s;
}
// One square of the strip, `to.x` pixels wide. Red: it has strokes both ways, as text has, that are still there with the grain of a
// video smoothed away. Green: an edge goes through it, even a faint one: the mean along each column and each row, that noise does not
// reach. The side of a box is one step with nothing around it, and that of a cloud is a slope, so what the rest of the square also
// climbs is taken from the step. `to.y`: exposure of linear light, 0 when it is sRGB.
float3 plain(int2 p) {
    float3 k = t0.Load(int3(p, 0)).rgb;
    if (to.y > 0.0) {
        k = saturate(k * to.y);
        k = k <= 0.0031308 ? k * 12.92 : 1.055 * pow(abs(k), 1.0 / 2.4) - 0.055;
    }
    return k;
}
float3 smooth(int2 p, int2 last) {
    return (plain(min(p, last)) + plain(min(p + int2(1, 0), last)) + plain(min(p + int2(0, 1), last)) + plain(min(p + 1, last))) * 0.25;
}
// The step between a line of the square and the next one, as a mean along it: columns, or rows. Added up again each time it is asked
// for and never kept in a list: a list in a shader is room that the card puts aside for everything it can draw at once, and two of 48
// were 217 MB of it (`soleira-proof weight`).
float step_at(int2 from, int2 last, int n, int i, bool row) {
    float3 sum = 0.0;
    int2 next = row ? int2(0, 1) : int2(1, 0);
    [loop] for (int j = 0; j < n; j++) {
        int2 p = from + (row ? int2(j, i) : int2(i, j));
        sum += plain(min(p + next, last)) - plain(p);
    }
    return top(abs(sum)) / n;
}
// How much the highest step stands out of the others that are not beside it.
float stands(int2 from, int2 last, int n, bool row) {
    int best = 0, far = 0;
    float most = 0.0, rest = 0.0;
    [loop] for (int i = 0; i < n; i++) {
        float v = step_at(from, last, n, i, row);
        if (v > most) { most = v; best = i; }
    }
    [loop] for (int j = 0; j < n; j++)
        if (abs(j - best) > max(n / 6, 2)) { rest += step_at(from, last, n, j, row); far++; }
    return most - 4.0 * rest / max(far, 1);
}
float4 ps_busy(float4 at : SV_Position) : SV_Target {
    int w, h, n = (int)to.x;
    t0.GetDimensions(w, h);
    int2 from = (int2)at.xy * n, last = int2(w, h) - 1;
    float across = 0.0, down = 0.0;
    n = min(n, 48);
    [loop] for (int y = 0; y < n; y++)
        [loop] for (int x = 0; x < n; x++) {
            int2 p = from + int2(x, y);
            float3 s = smooth(p, last);
            across += top(abs(smooth(p + int2(2, 0), last) - s)) > 0.085;
            down += top(abs(smooth(p + int2(0, 2), last) - s)) > 0.085;
        }
    return float4(min(across, down) >= 0.03 * n * n, max(stands(from, last, n, false), stands(from, last, n, true)) > 0.0196, 0.0, 1.0);
}
// B-spline read of one level, so blurred areas never show texels.
float4 cubic(float2 uv, float level) {
    float2 size = max(floor(res.xy / exp2(level)), 1.0);
    float2 p = uv * size - 0.5;
    float2 f = frac(p);
    p -= f;
    float2 f2 = f * f, f3 = f2 * f;
    float2 w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    float2 w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    float2 w3 = f3 / 6.0;
    float2 w2 = 1.0 - w0 - w1 - w3;
    float2 g0 = w0 + w1, g1 = w2 + w3;
    float2 q = (p - 0.5 + w1 / g0) / size, r = (p + 1.5 + w3 / g1) / size;
    return (t0.SampleLevel(smp, q, level) * g0.x + t0.SampleLevel(smp, float2(r.x, q.y), level) * g1.x) * g0.y
         + (t0.SampleLevel(smp, float2(q.x, r.y), level) * g0.x + t0.SampleLevel(smp, r, level) * g1.x) * g1.y;
}
float3 back(float2 p, float level) {
    float2 uv = p / res.xy;
    if (level < 0.02) return t0.SampleLevel(smp, uv, 0).rgb;
    float lo = floor(level), k = level - lo;
    float3 u;
    if (lo < 0.5) u = t0.SampleLevel(smp, uv, 0).rgb; else u = cubic(uv, lo).rgb;
    if (k < 0.01) return u;
    return lerp(u, cubic(uv, lo + 1.0).rgb, k);
}

// ---------------------------------------------------------------- shape and optics

float rounded(float2 p, float4 box, float r, float n) {
    float2 q = abs(p - box.xy) - box.zw + r;
    float2 m = max(q, 0.0);
    float k;
    if (n < 2.01) k = length(m);
    else if (m.x > 0.0 && m.y > 0.0) k = pow(pow(m.x, n) + pow(m.y, n), 1.0 / n);
    else k = max(m.x, m.y);
    return k + min(max(q.x, q.y), 0.0) - r;
}
// Neighbours flow into each other.
float field(float2 p) {
    float d = rounded(p, boxes[0], shape[0].x, shape[0].y);
    float k = b.w;
    int n = (int)res.w;
    [loop] for (int i = 1; i < n; i++) {
        float e = rounded(p, boxes[i], shape[i].x, shape[i].y);
        float h = max(k - abs(d - e), 0.0) / max(k, 1e-4);
        d = min(d, e) - h * h * k * 0.25;
    }
    return d;
}
float3 facing(float2 g) { // direction, and how certain it is
    float l = length(g);
    return l < 1e-4 ? 0.0 : float3(g / l, min(l, 1.0));
}
float3 normal(float2 p) {
    return facing(float2(field(p + float2(1, 0)) - field(p - float2(1, 0)), field(p + float2(0, 1)) - field(p - float2(0, 1))) * 0.5);
}
float loupe(float2 p) { return rounded(p, lens, lens_a.x, lens_a.y); }
float3 loupe_normal(float2 p) {
    return facing(float2(loupe(p + float2(1, 0)) - loupe(p - float2(1, 0)), loupe(p + float2(0, 1)) - loupe(p - float2(0, 1))) * 0.5);
}
// Bend at t (0 on the rim, 1 where the glass becomes flat): h = (1 - (1 - t)^4)^(1/4), refracted at an index of 1.5.
float2 snell(float2 n, float t) {
    float v = 1.0 - t, v3 = v * v * v;
    float slope = v3 / pow(max(1.0 - v3 * v, 0.0012), 0.75);
    float3 ray = refract(float3(0, 0, -1), normalize(float3(n * slope, 1.0)), 1.0 / 1.5);
    return ray.xy / max(-ray.z, 0.2);
}
float3 prism(float x) { return saturate(float3(1.0 - abs(x + 0.66) * 1.5, 1.0 - abs(x) * 1.5, 1.0 - abs(x - 0.66) * 1.5)); }

// Where p is along the pieces, -1 on the left end and 1 on the right one. Light comes from a place, not from everywhere.
float along(float2 p) {
    float sum = 0.0, weight = 0.0;
    int n = (int)res.w;
    [loop] for (int i = 0; i < n; i++) {
        float w = exp(-max(rounded(p, boxes[i], shape[i].x, shape[i].y), 0.0) / (3.0 * res.z)) + 1e-5;
        sum += clamp((p.x - boxes[i].x) / boxes[i].z, -1.0, 1.0) * w;
        weight += w;
    }
    return sum / weight;
}
// How much of the bend a place gets: a thin piece beside a thick one has a rim of its own size, and keeps a calm middle.
float slim(float2 p) {
    float sum = 0.0, weight = 0.0;
    int n = (int)res.w;
    [loop] for (int i = 0; i < n; i++) {
        float w = exp(-max(rounded(p, boxes[i], shape[i].x, shape[i].y), 0.0) / (3.0 * res.z)) + 1e-5;
        sum += min(0.72 * min(boxes[i].z, boxes[i].w) / a.x, 1.0) * w;
        weight += w;
    }
    return clamp(sum / weight, 0.2, 1.0);
}
float bell(float x) { return exp(-x * x); }
// What the piece around p is made of. Where two of them flow together, so does this.
float4 made_of(float2 p, out float4 color, out float clear) {
    float4 sum = 0.0;
    float weight = 0.0;
    color = 0.0;
    clear = 0.0;
    int n = (int)res.w;
    [loop] for (int i = 0; i < n; i++) {
        float w = exp(-max(rounded(p, boxes[i], shape[i].x, shape[i].y), 0.0) / (3.0 * res.z)) + 1e-5;
        sum += own[i] * w;
        color += hue[i] * w;
        clear += shape[i].w * w;
        weight += w;
    }
    color /= weight;
    clear /= weight;
    return sum / weight;
}

// Dark glass. A dark place gains light by multiplying, so black stays black and what shines there shines more. A bright
// place is held down until white text reads on it; pastels go to a cool smoke instead of a dirty version of themselves.
float3 dark_body(float3 k, float3 wide, float plain) {
    float near = lum(wide);
    k *= 1.0 + 1.15 * (1.0 - smoothstep(0.02, 0.34, near));
    // judged by the whole neighbourhood: a point between two colours is grey by accident
    float high = top(wide), low = min(wide.r, min(wide.g, wide.b));
    float vivid = smoothstep(0.05, 0.19, (high - low) / max(high, 0.05));
    // on the rim the colours are the ones the glass itself split
    float own = (top(k) - min(k.r, min(k.g, k.b))) / max(top(k), 0.05);
    vivid = max(vivid, smoothstep(0.10, 0.45, own) * (1.0 - plain));
    float l = lum(k);
    float3 smoke = l * lerp(float3(0.965, 0.997, 1.052), wide / max(near, 0.05), 0.22);
    k = lerp(smoke, grey(k, 1.22), lerp(1.0, vivid, smoothstep(0.25, 0.60, near)));
    // the most light the middle may have: white on it stays above 5 to 1
    float light = dot(pow(max(k, 0.0), 2.2), float3(0.2126, 0.7152, 0.0722));
    float most = lerp(lerp(0.112, 0.170, vivid), lerp(0.084, 0.108, vivid), plain);
    float held = light / pow(1.0 + pow(light / most, 3.0), 1.0 / 3.0);
    k *= pow(held / max(light, 1e-5), 1.0 / 2.2);
    return k + float3(0.017, 0.019, 0.023);
}
float3 pale_body(float3 k, float3 wide, float t, float clear) {
    float3 milk = lerp(0.985, wide / max(top(wide), 0.05), 0.10);
    // the milk comes in right after the rim: the date is written close to it
    return lerp(grey(k, 1.35), milk, lerp(0.26, 0.64, smoothstep(0.0, 0.42, t)) * (1.0 - 0.86 * clear));
}

// The bar at p, without looking at its outline: the lens calls it too, for places that are bent.
float3 body(float2 p) {
    float px = res.z;
    float d = field(p);
    float3 nn = normal(p);
    float2 n = nn.xy;
    float inside = max(-d, 0.0);
    float thin = slim(p), bevel = a.x * thin;
    float4 color;
    float clear;
    float4 made = made_of(p, color, clear);
    float t = saturate(inside / bevel);
    float plain = smoothstep(0.0, 1.0, t);
    float4 wide = cubic(p / res.xy, 5.0);
    // a quiet wallpaper stays sharp enough to be seen; text and windows melt into colour
    float busy = smoothstep(0.05, 0.24, sqrt(max(wide.a - lum(wide.rgb) * lum(wide.rgb), 0.0)));
    float level = lerp(min(made.y, 1.9), made.y, busy) * lerp(0.12, 1.0, smoothstep(0.15, 1.0, t));
    float2 bend = snell(n, t) * a.y * made.x * thin * nn.z;
    float3 k;
    if (length(bend) < 0.6 * px) k = back(p + bend, level);
    else {
        float3 sum = 0.0, weight = 0.0;
        [unroll] for (int i = 0; i < 6; i++) {
            float x = (i + 0.5) / 3.0 - 1.0;
            float3 w = prism(x);
            sum += back(p + bend * (1.0 + x * b.x), level) * w;
            weight += w;
        }
        k = sum / weight;
    }
    float l = lum(k);
    // colour from the surroundings spills onto the surface
    float3 around = back(p + n * 30.0 * px, 5.0);
    float3 dark = lerp(dark_body(k, wide.rgb, plain), k * 0.90 + 0.055, clear) + max(around - lum(around), 0.0) * 0.14;
    k = lerp(dark, pale_body(k, wide.rgb, t, clear), desk.w);
    float3 common = lerp(tint.rgb, tint_to.rgb, saturate(((tint_to.w > 0.5 ? p.y : p.x) - c.z) / max(c.w - c.z, 1.0)));
    common = lerp(common, color.rgb, color.a);
    k = lerp(k, common * (0.93 + 0.22 * l) + 0.04 * l, made.z * lerp(0.82, 1.0, plain));

    // the lamp hangs to the left and above; what it loses at the top right comes back at the bottom
    float u = along(p);
    float lamp = 0.24 + 1.10 * bell((u + 0.52) / 0.48), back_lamp = 0.16 + 1.10 * bell((u - 0.58) / 0.42);
    float facing_it = dot(n, b.yz) * nn.z;
    float a1 = pow(max(facing_it, 0.0), 1.7) * lamp * made.w, a2 = pow(max(-facing_it, 0.0), 2.1) * back_lamp * made.w;

    // roundness: light gathers under the lit edge, a shade behind the other one
    float deep = exp(-inside / (0.42 * bevel));
    float round_ = lerp(0.20, 0.06, desk.w);
    k += (a1 * round_ + a2 * round_ * 0.55) * deep * (1.0 - k) * (1.0 - 0.75 * smoothstep(0.30, 0.80, lum(wide.rgb)));
    k *= 1.0 - (0.03 + 0.20 * (0.5 - 0.5 * facing_it)) * exp(-pow((inside - 2.6 * px) / (2.6 * px), 2.0)) * (1.0 - 0.72 * desk.w);
    float shine_in = 0.0;
    int count = (int)res.w;
    [loop] for (int j = 0; j < count; j++) {
        float2 g = p - glow[j].xy;
        float reach = 34.0 * px + 0.28 * min(boxes[j].z, 160.0 * px);
        shine_in += shape[j].z * exp(-dot(g, g) / (2.0 * reach * reach));
    }
    k += shine_in * (0.24 + 0.20 * exp(-inside / (6.0 * px))) * (1.0 - 0.6 * k);

    // rim: a hairline that lives of the lamp and of what is near, almost gone where neither reaches
    float hair = exp(-pow(inside / (0.90 * px), 1.8)), halo = exp(-inside / (2.8 * px));
    float3 mirror = back(p + n * 14.0 * px, 2.6);
    float glint = lum(mirror);
    float3 shine = lerp(1.0, mirror / max(top(mirror), 0.08), 0.35);
    float rim = hair * (0.075 * made.w + 0.80 * a1 + 0.62 * a2) + halo * (0.012 * made.w + 0.21 * a1 + 0.17 * a2);
    return k + (shine * rim + mirror * hair * min(made.w, 1.4) * (0.30 + 0.55 * saturate(1.0 - 3.0 * glint))) * (1.0 - 0.45 * k);
}

// A drop lying on the bar: bends the bar itself, with everything the bar was already bending.
float3 with_lens(float2 p, float3 under) {
    float px = res.z;
    float d = loupe(p);
    float shade = 0.20 / (1.0 + exp((loupe(p - float2(0, 3.0 * px))) / (4.0 * px)));
    float cover = saturate(0.5 - d) * saturate(lens_b.y);
    float3 out_ = under * (1.0 - shade * lens_b.y * (1.0 - 0.6 * desk.w));
    if (cover <= 0.0) return out_;
    float3 nn = loupe_normal(p);
    float inside = max(-d, 0.0);
    float t = saturate(inside / lens_a.z);
    float2 bend = snell(nn.xy, t) * lens_a.w * nn.z * lens_b.y;
    float3 k;
    if (length(bend) < 0.6 * px) k = body(p + bend);
    else {
        // three places are enough here: the bar below already splits colours by itself
        k = float3(body(p + bend * (1.0 - lens_b.x)).r, body(p + bend).g, body(p + bend * (1.0 + lens_b.x)).b);
    }
    float v = saturate((p.y - lens.y) / lens.w * 0.5 + 0.5);
    // light through a drop gathers at the far side; it takes the colour of the icon that lies on it
    float3 light = lerp(1.0, lens_c.rgb, lens_c.a);
    float2 from = (p - lens.xy) / lens.zw;
    float pool = lens_b.z * (0.42 + 0.95 * smoothstep(-0.2, 1.0, v) * bell(from.x * 0.75));
    k = lerp(grey(k, 1.12), light, pool * (1.0 - 0.35 * desk.w));
    float facing_it = dot(nn.xy, b.yz) * nn.z;
    k *= 1.0 - (0.03 + 0.16 * (0.5 - 0.5 * facing_it)) * exp(-pow((inside - 2.4 * px) / (2.6 * px), 2.0));
    float a1 = pow(max(facing_it, 0.0), 1.8) * (0.35 + 0.65 * bell((from.x + 0.5) / 0.7));
    float a2 = pow(max(-facing_it, 0.0), 2.0) * (0.30 + 0.70 * bell((from.x - 0.5) / 0.7));
    float hair = exp(-pow(inside / (0.90 * px), 1.8)), halo = exp(-inside / (3.2 * px));
    k += lerp(1.0, light, 0.45) * (hair * (0.10 + 0.78 * a1 + 0.62 * a2) + halo * (0.02 + 0.16 * a1 + 0.13 * a2)) * (1.0 - 0.4 * k);
    return lerp(out_, k, cover);
}

// The finished glass and its shadow around it, premultiplied, for the compositor to lay over the real desktop.
float4 ps_glass(float4 at : SV_Position) : SV_Target {
    float2 p = at.xy;
    float px = res.z, size = c.x;
    float d = field(p);
    float cover = saturate(0.5 - d);
    float shade = 0.0;
    if (cover < 1.0) {
        shade = (0.34 / (1.0 + exp(field(p - float2(0, size * 0.42)) / (size * 0.30))) + 0.16 / (1.0 + exp(field(p - float2(0, 1.5 * px)) / (2.2 * px)))) * c.y;
        // the tail must reach zero before the end of the drawing; the end of the monitor cuts it anyway
        float3 rest = float3(p.x, res.x - p.x, p.y);
        shade *= smoothstep(0.0, 20.0 * px, min(rest.x, min(rest.y, rest.z)));
    }
    float3 below = back(p, 5.0);
    float4 around = float4(0.42 * shade * below * below / max(top(below), 0.05), shade);
    if (cover <= 0.0) return around * desk.z;
    float3 k = body(p);
    if (lens_b.y > 0.001) k = with_lens(p, k);
    k = saturate(k + (hash(p) - 0.5) / 255.0);
    return lerp(around, float4(k, 1.0), cover) * desk.z;
}

// ---------------------------------------------------------------- what lies on the glass: icons and flat shapes

struct Mark {
    float4 pos : SV_Position;
    float2 uv : TEXCOORD0;
    nointerpolation float4 rect : TEXCOORD1;
    nointerpolation float4 color : TEXCOORD2;
    nointerpolation float4 more : TEXCOORD3; // radius, kind (0 shape, 1 picture, 2 soft shadow, 3 shadow of a picture), softness, -
};
cbuffer One : register(b2) { float4 m_rect; float4 m_color; float4 m_more; };

Mark vs_mark(uint i : SV_VertexID) {
    float grow = m_more.y >= 2.0 ? m_more.z * 3.0 : 1.0;
    float2 k = float2(i & 1, i >> 1);
    float2 p = m_rect.xy - grow + k * (m_rect.zw + 2.0 * grow);
    Mark o;
    o.pos = float4(p.x / res.x * 2.0 - 1.0, 1.0 - p.y / res.y * 2.0, 0, 1);
    o.uv = (p - m_rect.xy) / m_rect.zw;
    o.rect = m_rect;
    o.color = m_color;
    o.more = m_more;
    return o;
}
float4 ps_mark(Mark m) : SV_Target {
    if (m.more.y == 1.0) return any(m.uv < 0.0) || any(m.uv > 1.0) ? 0.0 : t0.Sample(smp, m.uv) * m.color.a * desk.z;
    if (m.more.y == 3.0) {
        // what covers the light is the figure itself: its alpha, looked at from many places around
        float sum = 0.0, weight = 0.0;
        [loop] for (int i = 0; i < 24; i++) {
            float r = sqrt((i + 0.5) / 24.0), turn = i * 2.39996;
            float2 q = m.uv + float2(cos(turn), sin(turn)) * r * 2.4 * m.more.z / m.rect.zw;
            float w = exp(-2.2 * r * r);
            if (all(q > 0.0) && all(q < 1.0)) sum += t0.SampleLevel(smp, q, 3.0).a * w;
            weight += w;
        }
        return float4(m.color.rgb, 1.0) * m.color.a * (sum / weight) * desk.z;
    }
    float2 half_ = m.rect.zw * 0.5;
    float d = rounded(m.pos.xy, float4(m.rect.xy + half_, half_), min(m.more.x, min(half_.x, half_.y)), 2.0);
    float cover = m.more.y == 2.0 ? 1.0 / (1.0 + exp(d / (m.more.z * 0.45))) : saturate(0.5 - d);
    return float4(m.color.rgb, 1.0) * m.color.a * cover * desk.z;
}
