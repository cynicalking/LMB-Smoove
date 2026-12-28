// RCAS, Robust Contrast Adaptive Sharpening, as RenoDX's mods have it: `ApplyRCAS` / `ApplyLiliumRCAS` in their
// `lilium_rcas.hlsl` (clshortfuse/renodx, MIT; "from Lilium", after AMD's FSR 1 RCAS, MIT). Its formulas and
// constants, noise removal on. Ours is what stands around them:
//
// - a compute pass that reads the upscaled picture and writes it back, the neighbours held at the edge;
// - the picture here is before the title's tone mapping, linear light without a fixed white. The normalization point
//   is the one of the mods that sharpen such a picture (125: Clair Obscur, Borderlands 4). Far below 1 the limit
//   that depends on the scale does not bite, so night and noon are sharpened alike;
// - no division by 0 and nothing that is not finite comes out: a black pixel and a flat place stay as they are.
//   Channels below 0 (colours outside the primaries) keep their sign.

cbuffer RcasConfig : register(b0)
{
    uint kWidth;
    uint kHeight;
    float kSharpness;
    uint kHdrMode;
};

Texture2D<float4> in_texture : register(t0);
RWTexture2D<float4> out_texture : register(u0);

#if RCAS_HDR_MODE == 1
static const float NORMALIZATION_POINT = 125.0f;
#else
static const float NORMALIZATION_POINT = 1.0f;
#endif
// 0.25 - 1/16: "the limit of providing unnatural results for sharpening".
static const float RCAS_LIMIT = 0.1875f;
static const float FP16_MAX = 65504.0f;

float Finite(float v)
{
    return isfinite(v) ? clamp(v, -FP16_MAX, FP16_MAX) : 0.0f;
}

float3 Clean(float3 c)
{
    c = float3(Finite(c.x), Finite(c.y), Finite(c.z));
#if RCAS_HDR_MODE == 1
    return c;
#else
    return saturate(c);
#endif
}

float Luminance(float3 c)
{
    return max(dot(c, float3(0.2126f, 0.7152f, 0.0722f)), 0.0f) / NORMALIZATION_POINT;
}

float LuminanceAt(int2 at, int2 last)
{
    return Luminance(Clean(in_texture.Load(int3(clamp(at, int2(0, 0), last), 0)).rgb));
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= kWidth || id.y >= kHeight)
    {
        return;
    }
    int2 at = int2(id.xy);
    int2 last = int2(int(kWidth) - 1, int(kHeight) - 1);
    float4 center = in_texture.Load(int3(at, 0));
    float3 color = Clean(center.rgb);

    //    b
    //  d e f
    //    h
    float b = LuminanceAt(at + int2(0, -1), last);
    float d = LuminanceAt(at + int2(-1, 0), last);
    float e = Luminance(color);
    float f = LuminanceAt(at + int2(1, 0), last);
    float h = LuminanceAt(at + int2(0, 1), last);

    float min4 = min(min(b, d), min(f, h));
    float max4 = max(max(b, d), max(f, h));
    float low = min(min4, e);
    float high = max(max4, e);
    if (e <= 0.0f || max4 <= 0.0f || high <= low)
    {
        out_texture[at] = float4(color, center.a);
        return;
    }

    // "this helps reducing massive overshoot that would happen otherwise"
    float limited_max4 = min(max4, 0.99f);
    float hit_min = min4 / (4.0f * limited_max4);
    // (At 1 and above the ring is past the normalization point: nothing is sharpened there.)
    float hit_max = min4 < 1.0f ? (1.0f - limited_max4) / (4.0f * min4 - 4.0f) : 0.0f;
    float local_lobe = max(-hit_min, hit_max);
    float lobe = max(-RCAS_LIMIT, min(local_lobe, 0.0f)) * saturate(kSharpness);

    // Noise removal: a pixel that stands out from its ring as far as the ring is wide is sharpened half as much.
    float noise = abs(0.25f * (b + d + f + h) - e);
    lobe *= 1.0f - 0.5f * saturate(noise / (high - low));

    float sharpened = ((b + d + f + h) * lobe + e) / (4.0f * lobe + 1.0f);
    out_texture[at] = float4(Clean(color * clamp(sharpened / e, 0.0f, 4.0f)), center.a);
}
