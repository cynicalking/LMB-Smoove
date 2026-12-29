// Decals in what mirrors show, by their painted strength.
//
// What lies on a road (lines, patches, wear, stains) is parts of their own laid over it. How strong each is, the title keeps in the fourth value of its
// corners' colours: 1 for a line, 0.05 to 0.4 for the veils over a whole road, falling to 0 at every edge. The ray programs of the title look at the
// texture's opacity alone and stop at 0.1. So a veil hid the road, as a pale sheet with hard edges.
//
// A part without a program of its own for rays gets a record whose first word is a common program's number and nothing below it (title+0x4EE0C78). In the
// main scene the see-through ones among these are the decals. The second word of a part's corner data says where its colours are (kind 6, four bytes).
//
// Many of them never came to that test: their triangles count as solid, and the ray stopped at the bare part, right to its edges. The trace that uses
// this file (6d7fe7745ab9c6d8) therefore asks about every triangle (RAY_FLAG_FORCE_NON_OPAQUE). What has no limit for its opacity (record +84 is 0) is
// solid and stops the ray at once, as before; far buildings are among these, with nothing in the first word's low bits either. Only what has a limit
// and nothing in those bits is a decal.
//
// A ray cannot blend, but it can stop as often as a decal is strong, against a random number of its own. Ray Reconstruction makes the mean of it, which
// is the blend. Two kinds, told apart by the second value of the corners' colours (read at the crossing at South Vice Ave, 2026-12-29):
// - 0: painted lines, arrows, words. Taken by their texture's opacity they all but vanish (seen on film), so the title's own test stays: from the limit on, paint.
// - 8 to 52 of 255: wear, stains and tyre marks. What rays shade of them is their bare pale texture, far too light, and it lay over the lines: only a
//   trace of it is left (WEAR), by opacity times strength.
#ifndef DECAL_STRENGTH_HLSLI
#define DECAL_STRENGTH_HLSLI

// Wear, by the second value of the corners' colours, and how much of it is left.
#define WEAR_FROM 4.0f
#define WEAR_TO 100.0f
#define WEAR 0.12f

// Any raw buffer of the view heap, each ray its own.
uint decal_word(uint view, uint at)
{
    ByteAddressBuffer b = ResourceDescriptorHeap[NonUniformResourceIndex(view)];
    return b.Load<uint>(at);
}

uint decal_at(uint shift, uint at)
{
    uint to = at + shift;
    return min((to < shift) ? at : to, 2147483584u) & ~3u;
}

// The first word of the candidate's record.
#define DECAL_WORD(buffer, shift, at) (buffer).Load<uint>(decal_at(shift, at))

// The candidate's strength, or less than 0 for all that is no decal. Wear has 2 more. `at`: where the three corners' texture places are, from `offset` on in steps of
// `stride`; `weight`: how much of each corner.
float decal_strength(uint view, uint shift, uint word, uint3 at, uint offset, uint stride, float3 weight)
{
    if ((word & 0x3FFFFFu) != 0u || stride == 0u)
        return -1.0f;
    uint colours = decal_word(view, decal_at(shift, 4u));
    if ((colours & 15u) != 6u)
        return -1.0f;
    uint3 to = (at - offset) / stride * ((colours >> 3u) & 60u) + ((colours >> 7u) & 0x1FFFFFCu);
    uint3 c = uint3(decal_word(view, decal_at(shift, to.x)), decal_word(view, decal_at(shift, to.y)), decal_word(view, decal_at(shift, to.z)));
    float strength = saturate(dot(float3(c >> 24u), weight) / 255.0f);
    float second = dot(float3((c >> 8u) & 255u), weight);
    return (second >= WEAR_FROM && second < WEAR_TO) ? 2.0f + strength : strength;
}

// Another number for each ray and each frame: where in the triangle it meets the decal, to the last bit.
float decal_random(float2 where, float t)
{
    uint3 v = asuint(float3(where, t)) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> 16u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return float(v.x >> 8u) * (1.0f / 16777216.0f);
}

bool decal_stops(float opacity, float limit, float strength, float random)
{
    if (strength >= 2.0f)
        return opacity * (strength - 2.0f) * WEAR > random;
    return opacity >= limit && (strength < 0.0f || strength > random);
}

#endif
