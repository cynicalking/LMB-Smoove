#ifndef LARP_RT_FACE_INCLUDED
#define LARP_RT_FACE_INCLUDED

// Read-only positions pool (crates/larp-gpu/src/rt.rs, Range and TRIANGLES).
// The zero tag makes older readers see no geometries. Reject old position
// copies here too. Root UAVs have no bounds, so test before each load.
RWByteAddressBuffer rt_pool : register(u254, space1);
#define RT_NONE 4294967295u

uint rt_triangle(uint copy, uint geometry, uint primitive)
{
    if (copy == RT_NONE)
        return RT_NONE;
    uint2 header = rt_pool.Load2(copy);
    uint geometries = header.y;
    if (header.x != 0u || geometry >= geometries)
        return RT_NONE;
    uint2 first = rt_pool.Load2(copy + 8u + 4u * geometry);
    if (primitive >= first.y - first.x)
        return RT_NONE;
    return copy + 4u * (geometries + 3u) + 12u * (first.x + primitive);
}

// Only for a valid rt_triangle result. These replacements use fixed metadata
// (8355711 or 9, both <= 0xFFFFFF), so their per-axis vertex scaling is never
// selected. The build pass can take the cross once for every instance. Keep
// the full unnormalized value for sites that also use a raw component.
float3 rt_face(uint at)
{
    return asfloat(rt_pool.Load3(at));
}

#endif
