// Far water and the sun's ray-traced shadows (`LARP_WATER_SUN_RAYS`).
//
// CS_Classification_Water (0e366d15868e17bd) works out how much sun the surface of the water has: PS_ResolveDeferred_1 to
// _3 multiply the sun's glint by it. CS_TransmissionVolumetrics, four forms, work out the light in the water. Beyond the
// sun's shadow maps all five ask one bit (bit 0 of the constant at +228) whether the sun is ray traced. If it is not, far
// water has all of the sun. If it is, they take the number that stands in the rays' picture at that pixel. But that picture
// is of what lies BEHIND the water, the ground of the sea or nothing at all, for the rays do not know the water. A tile of
// 16 x 16 pixels with something solid in it (a post, a boat, a far shore) is worked out, its neighbours are not: the water in
// it lost its sun and stood there as a flat, dark square.
//
// Here the bit reads as not set, so these five do what they do with the sun's rays off: the maps near by, all of the sun
// behind them. Everything solid keeps its ray-traced shadow. Each: `s_and_b32 sN, <the word>, 1` with 0 for the 1.
&[
    // CS_Classification_Water 0e366d15868e17bd: s_and_b32 s2, s6, 0
    Code { len: 8960, fnv: 0x14ca_2bea_b8ad_8071, from: 0x1754, to: 0x1758, every_host: true, words: &[0x8702_8006] },
    // CS_TransmissionVolumetrics_Tiled 5dc3b25986622949: s_and_b32 s0, s6, 0
    Code { len: 14528, fnv: 0xdd96_a4a9_16a1_62b7, from: 0x1c0c, to: 0x1c10, every_host: true, words: &[0x8700_8006] },
    // CS_TransmissionVolumetrics_Tiled_LocalLights 6f225b641c5b0708: s_and_b32 s0, s6, 0
    Code { len: 22592, fnv: 0x8ea4_3934_218a_8a8f, from: 0x1c30, to: 0x1c34, every_host: true, words: &[0x8700_8006] },
    // CS_TransmissionVolumetrics 6871d6e4b3ac9a10, two copies: s_and_b32 s12, 0, s24; s_and_b32 s0, 0, s16
    Code { len: 44800, fnv: 0x19f9_5310_bb6c_3a94, from: 0x1c28, to: 0x1c2c, every_host: true, words: &[0x870c_1880] },
    Code { len: 44800, fnv: 0x19f9_5310_bb6c_3a94, from: 0x72ec, to: 0x72f0, every_host: true, words: &[0x8700_1080] },
    // CS_TransmissionVolumetrics_VolumePortalsOnly a10179ab7eda0dc3, two copies: the same
    Code { len: 44032, fnv: 0x3167_8bb5_96b1_579e, from: 0x1ae8, to: 0x1aec, every_host: true, words: &[0x870c_1880] },
    Code { len: 44032, fnv: 0x3167_8bb5_96b1_579e, from: 0x6fbc, to: 0x6fc0, every_host: true, words: &[0x8700_1080] },
]
