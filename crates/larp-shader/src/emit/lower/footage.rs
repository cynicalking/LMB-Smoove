//! The blend of the title's footage programs for the RenoDX mod's tone mappers ([`super::super::footage`]),
//! after Musa Haji's LMB build (`emit/lower/hdr.rs`, GPL-3.0-or-later).
//!
//! [`Lower::footage_after`] makes the switch where the program reads its mode: the layer says that such a tone
//! mapper draws, and the program itself that it blends into an HDR picture. With it on, the program's own path
//! for SDR gives the footage's colours, and [`Lower::footage_blend`] puts the blend in place of the title's.
//! With it off, every value is the title's.

use super::*;

impl Lower<'_> {
    /// Whether the layer's constants ask for the blend: row 3 `.w`, over 0.5 for yes.
    fn footage_wanted(&mut self) -> V {
        let c = self.cur;
        let constants = self.s.layer_constants_handle();
        let row = self.s.m.i32(3);
        let r = self.s.op(c, "cbufferLoadLegacy.i32", Attr::ReadOnly, self.s.t.cbuf_ret, 59, &[constants, row]);
        let asked = self.s.m.extract(c, r, 3);
        let asked = self.as_float(asked);
        let half = self.s.m.f32(0.5f32.to_bits());
        self.s.m.cmp(c, pred::OGT, asked, half)
    }

    /// The dword the instruction at a place loads, made where it is asked for.
    fn footage_dword(&mut self, (fb, fi): (usize, usize)) -> Result<V, Why> {
        let x = self.x;
        let flag_inst = &x.p.blocks[fb].insts[fi];
        let before = self.capture.replace(Vec::new());
        let loaded = self.smem_lowered(flag_inst, (fb, fi));
        let taken = std::mem::replace(&mut self.capture, before).unwrap_or_default();
        loaded?;
        match taken[..] {
            [flag] => Ok(flag),
            _ => Err("footage: the white is not one dword"),
        }
    }

    fn footage_blend(
        &mut self,
        ft: &crate::emit::footage::Footage,
        vanilla_rgb: [V; 3],
        on: V,
    ) -> Result<[V; 3], Why> {
        let fg = [
            self.float_of(ft.fg_rgb[0])?,
            self.float_of(ft.fg_rgb[1])?,
            self.float_of(ft.fg_rgb[2])?,
        ];
        let bg = [
            self.float_of(ft.bg_rgb[0])?,
            self.float_of(ft.bg_rgb[1])?,
            self.float_of(ft.bg_rgb[2])?,
        ];
        let alpha = self.float_of(ft.blend_alpha)?;
        let mode = self.s.m.i32(u32::from(ft.mode));
        let start = self.cur;
        let custom_block = self.s.m.new_block();
        let vanilla_block = self.s.m.new_block();
        let merge_block = self.s.m.new_block();
        let constants = self.s.layer_constants_handle();
        let args = crate::emit::join::Args {
            inputs: vec![fg.to_vec(), bg.to_vec(), vec![alpha], vec![mode]],
            constants,
        };
        let (custom_exit, out) =
            crate::emit::join::emit(&mut self.s, custom_block, crate::emit::join::FOOTAGE, &args)
                .map_err(|why| {
                    eprintln!(
                        "footage {:016x}: the blend: {why}",
                        crate::emit::by_hash::current_hash()
                    );
                    "the footage blend could not be joined"
                })?;
        self.s.m.terminate(custom_exit, Term::Br(merge_block));
        self.s.m.terminate(vanilla_block, Term::Br(merge_block));
        self.s
            .m
            .terminate(start, Term::CondBr(on, custom_block, vanilla_block));
        let f32t = self.s.t.f32;
        let mut merged = [out[0]; 3];
        for c in 0..3 {
            let phi = self.s.m.phi(merge_block, f32t);
            self.s
                .m
                .set_phi(phi, vec![(out[c], custom_exit), (vanilla_rgb[c], vanilla_block)]);
            merged[c] = phi;
        }
        self.cur = merge_block;
        Ok(merged)
    }

    pub(super) fn footage_before(&mut self, b: usize, i: usize) -> Result<(), Why> {
        let Some(ft) = self.footage else {
            return Ok(());
        };
        let Some((_, blended_vals)) = ft.entity_mask.filter(|&(p, _)| p == (b, i)) else {
            return Ok(());
        };
        let on = self.footage_on.ok_or("footage: the mask comes before the mode")?;
        let vanilla_rgb = [
            self.float_of(blended_vals[0])?,
            self.float_of(blended_vals[1])?,
            self.float_of(blended_vals[2])?,
        ];
        let merged = self.footage_blend(&ft, vanilla_rgb, on)?;
        for c in 0..3 {
            let dw = self.as_int(merged[c]);
            self.vals.insert(blended_vals[c], Val::I32(dw));
            self.floats.insert(blended_vals[c], merged[c]);
        }
        Ok(())
    }

    pub(super) fn footage_after(&mut self, b: usize, i: usize) -> Result<(), Why> {
        let Some(ft) = self.footage else {
            return Ok(());
        };
        if ft.mode_samplers.0 == (b, i) {
            let is_hdr_val = self.x.p.blocks[b].insts[i]
                .write(Reg::S(ft.mode_samplers.1))
                .ok_or("footage: the mode has no register")?;
            let orig_is_hdr = self.i32_of(is_hdr_val)?;
            let white_bits = self.footage_dword(ft.white_load)?;
            let white_f = self.as_float(white_bits);
            let on = self.footage_wanted();
            let c = self.cur;
            let zero_i = self.s.m.i32(0);
            let one_f = self.s.m.f32(1.0f32.to_bits());
            let is_hdr_nz = self.s.m.cmp(c, pred::NE, orig_is_hdr, zero_i);
            let white_gt1 = self.s.m.cmp(c, pred::OGT, white_f, one_f);
            let use_sdr = self.s.m.bin(c, Bin::And, on, is_hdr_nz);
            let use_sdr = self.s.m.bin(c, Bin::And, use_sdr, white_gt1);
            self.footage_on = Some(use_sdr);
            if ft.tex_set != 4 {
                let eff_is_hdr = self.s.m.select(c, use_sdr, zero_i, orig_is_hdr);
                self.vals.insert(is_hdr_val, Val::I32(eff_is_hdr));
                self.floats.remove(&is_hdr_val);
            }
        }
        if let Some(((g22_place, g22_reg), exps)) = ft.gamma22 {
            if g22_place == (b, i) {
                let on = self.footage_on.ok_or("footage: the gamma comes before the mode")?;
                let g22_val = self.x.p.blocks[b].insts[i]
                    .write(Reg::S(g22_reg))
                    .ok_or("footage: the gamma has no register")?;
                let orig_g22 = self.i32_of(g22_val)?;
                let one_i = self.s.m.i32(1);
                let eff_g22 = self.s.m.select(self.cur, on, one_i, orig_g22);
                self.vals.insert(g22_val, Val::I32(eff_g22));
                self.floats.remove(&g22_val);
            }
            if let Some((_, dst_reg, pre_log_src)) =
                exps.into_iter().find(|&(place, _, _)| place == (b, i))
            {
                let on = self.footage_on.ok_or("footage: the gamma curve comes before the mode")?;
                let dst_val = self.x.p.blocks[b].insts[i]
                    .write(Reg::V(dst_reg))
                    .ok_or("footage: the gamma curve has no register")?;
                let exp_f = self.float_of(dst_val)?;
                let src_f = self.float_of(pre_log_src)?;
                let c = self.cur;
                let zero_f = self.s.m.f32(0.0f32.to_bits());
                let le_zero = self.s.m.cmp(c, pred::OLE, src_f, zero_f);
                let zero_it = self.s.m.bin(c, Bin::And, on, le_zero);
                let safe_exp = self.s.m.select(c, zero_it, zero_f, exp_f);
                let dw = self.as_int(safe_exp);
                self.vals.insert(dst_val, Val::I32(dw));
                self.floats.insert(dst_val, safe_exp);
            }
        }
        if let Some((last_place, muls)) = ft.ictcp_scale
            && last_place == (b, i)
        {
            let on = self.footage_on.ok_or("footage: the colours come before the mode")?;
            let pre_rgb = [
                self.float_of(muls[0].1)?,
                self.float_of(muls[1].1)?,
                self.float_of(muls[2].1)?,
            ];
            let post_rgb = [
                self.float_of(muls[0].2)?,
                self.float_of(muls[1].2)?,
                self.float_of(muls[2].2)?,
            ];
            let start = self.cur;
            let custom_block = self.s.m.new_block();
            let vanilla_block = self.s.m.new_block();
            let merge_block = self.s.m.new_block();
            let constants = self.s.layer_constants_handle();
            let args = crate::emit::join::Args {
                inputs: vec![pre_rgb.to_vec()],
                constants,
            };
            let (custom_exit, out) = crate::emit::join::emit(
                &mut self.s,
                custom_block,
                crate::emit::join::FOOTAGE_ICTCP,
                &args,
            )
            .map_err(|why| {
                eprintln!(
                    "footage {:016x}: its colours: {why}",
                    crate::emit::by_hash::current_hash()
                );
                "the footage colours could not be joined"
            })?;
            self.s.m.terminate(custom_exit, Term::Br(merge_block));
            self.s.m.terminate(vanilla_block, Term::Br(merge_block));
            self.s
                .m
                .terminate(start, Term::CondBr(on, custom_block, vanilla_block));
            let f32t = self.s.t.f32;
            self.cur = merge_block;
            for c in 0..3 {
                let phi = self.s.m.phi(merge_block, f32t);
                self.s.m.set_phi(
                    phi,
                    vec![(out[c], custom_exit), (post_rgb[c], vanilla_block)],
                );
                let dw = self.as_int(phi);
                self.vals.insert(muls[c].2, Val::I32(dw));
                self.floats.insert(muls[c].2, phi);
            }
        }
        Ok(())
    }

    /// The colours the program exports at a place, blended; `None` where they stay its own.
    pub(super) fn footage_export(
        &mut self,
        target: Target,
        (b, i): (usize, usize),
        stores: &[(usize, u8, Value, Option<bool>)],
    ) -> Result<Option<[V; 3]>, Why> {
        let Some(ft) = self.footage.filter(|f| target == Target::Color(0) && f.export == Some((b, i))) else {
            return Ok(None);
        };
        let mut own = [None; 3];
        for &(_, col, value, half) in stores {
            if col < 3 && half.is_none() {
                own[usize::from(col)] = Some(self.float_of(value)?);
            }
        }
        let [Some(red), Some(green), Some(blue)] = own else { return Ok(None) };
        let on = self.footage_on.ok_or("footage: the export comes before the mode")?;
        self.footage_blend(&ft, [red, green, blue], on).map(Some)
    }
}
