//! What each setting does, what it costs and whether it does anything at all: the launcher's pages, their
//! order and their explanations, and the marks of the raw engine settings in F10.
//!
//! Which engine fields nothing reads, and which levels do the same, was traced in the title's code by
//! Fidelity on Hustler (`crates/larp-game/src/settings.rs` there, build 1.0.2.1). Costs are 0 (none) to 3
//! (high) and estimates, unless `measured` says otherwise.

/// The launcher's page a setting stands on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Page {
    Upscaling,
    Shadows,
    Lighting,
    World,
    Effects,
    Display,
    Controls,
    Overlay,
    Game,
    Engine,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Works,
    /// Nothing in the game reads it: a change shows nothing.
    NoEffect,
    /// Some of its levels do the same, or it counts only under a condition.
    Partly,
    /// A wrong value damages the picture.
    Risky,
}

#[derive(Clone, Copy, Debug)]
pub struct Guide {
    pub key: &'static str,
    pub page: Page,
    pub group: &'static str,
    /// One line under the setting's name.
    pub short: &'static str,
    pub about: &'static str,
    pub gpu: u8,
    pub cpu: u8,
    pub vram: u8,
    /// A cost that was measured, with on what; empty for an estimate.
    pub measured: &'static str,
    pub state: State,
    /// Why the state is what it is.
    pub note: &'static str,
}

const fn g(
    page: Page,
    group: &'static str,
    key: &'static str,
    short: &'static str,
    about: &'static str,
    cost: [u8; 3],
) -> Guide {
    Guide {
        key,
        page,
        group,
        short,
        about,
        gpu: cost[0],
        cpu: cost[1],
        vram: cost[2],
        measured: "",
        state: State::Works,
        note: "",
    }
}

impl Guide {
    const fn measured(self, measured: &'static str) -> Self {
        Self { measured, ..self }
    }
    const fn partly(self, note: &'static str) -> Self {
        Self { state: State::Partly, note, ..self }
    }
    const fn risky(self, note: &'static str) -> Self {
        Self { state: State::Risky, note, ..self }
    }
    /// The mark a player reads.
    pub const fn mark(&self) -> &'static str {
        match self.state {
            State::Works => "",
            State::NoEffect => "Does nothing",
            State::Partly => "Good to know",
            State::Risky => "Careful",
        }
    }
    pub const fn free(&self) -> bool {
        self.gpu == 0 && self.cpu == 0 && self.vram == 0
    }
}

/// A field nothing in the title reads.
const fn dead(key: &'static str, short: &'static str) -> Guide {
    Guide {
        state: State::NoEffect,
        note: "No code of the game reads this value while it runs, so every choice looks and runs the same.",
        ..g(Page::Engine, DEAD, key, short, "It is in the game's settings, left over or never connected. It is only shown so that nobody has to wonder about it.", [0, 0, 0])
    }
}

const DEAD: &str = "Does nothing in this game";
const CARE: &str = "Careful: can break the picture";

use Page::*;

/// Every setting of the launcher, page by page, in the order shown.
pub const GUIDE: &[Guide] = &[
    // ---------------------------------------------------------------- Upscaling
    g(Upscaling, "Preset", "profile", "One click for all quality settings", "A ready-made set of all picture settings. Resolution, HDR, controls and add-ons stay as they are.", [0, 0, 0]),
    g(Upscaling, "Upscaler", "upscaler", "Builds the full picture from a smaller one", "DLSS looks best and needs an NVIDIA RTX card. FSR and XeSS run on every card. Off draws at the full size with the game's own smoothing, which costs far more.", [0, 0, 1]),
    g(Upscaling, "Upscaler", "upscaler_mode", "The size the game is drawn at", "Quality draws two thirds of the width and height (1440p for a 4K picture, what the consoles use), Balanced 58 %, Performance half. Smaller is faster and softer. With Ray Reconstruction the setting below counts instead.", [3, 0, 1])
        .measured("Against Quality: Balanced saves 2.5 ms, Performance 3.9 ms a frame (RTX 4070 SUPER, 1440p, Beer's figures)")
        .partly("Not used while Ray Reconstruction has a size of its own"),
    g(Upscaling, "Upscaler", "dlss_preset", "Which DLSS model is used", "The letters are NVIDIA's models. L and M are the newest and calmest in motion and cost a little more than K. Default takes NVIDIA's choice for the mode.", [1, 0, 0])
        .partly("Not used by Ray Reconstruction, which has models of its own"),
    g(Upscaling, "Ray Reconstruction", "ray_reconstruction", "NVIDIA's AI cleans up the ray tracing", "Takes the place of the game's own filters for ray-traced light, reflections and shadows: sharper and calmer. The consoles do not have it. Needs an RTX card and DLSS.", [2, 0, 1])
        .measured("3.5 ms a frame on an RTX 4070 SUPER at 1440p (Beer's figure)"),
    g(Upscaling, "Ray Reconstruction", "rr_mode", "The size drawn under Ray Reconstruction", "As Upscaling quality, for Ray Reconstruction. Default takes the mode above.", [3, 0, 1]),
    g(Upscaling, "Ray Reconstruction", "rr_raw", "Every pixel's own reflection ray", "Hands the reflections to Ray Reconstruction as they were traced, so mirrors, puddles and glass stay sharp. Rough surfaces keep the game's smoothing (our step 52). Turns on DLSS, Ray Reconstruction and Crisp with it.", [1, 0, 0])
        .partly("Needs an RTX card, DLSS and Ray Reconstruction"),
    g(Upscaling, "Ray Reconstruction", "rt_ultra", "How the traced light is prepared", "Crisp gives Ray Reconstruction fresher and sharper light and is what our build is tuned for. Max traces more and costs more. Off is the game's own way, right without Ray Reconstruction.", [2, 0, 0]),
    g(Upscaling, "Ray Reconstruction", "rr_finish_guide", "Tells it about water and car varnish", "On wet ground and lacquered cars Ray Reconstruction is told about the film on top, not the asphalt or paint below. Can make reflections there firmer. Off is steadier in our tests.", [0, 0, 1])
        .partly("Only with raw reflections"),
    g(Upscaling, "Ray Reconstruction", "rr_rt_blend", "Retired", "Retired by LMB; it stays off.", [0, 0, 0]),
    g(Upscaling, "Frame generation", "fg_multiplier", "Frames shown for each real one", "4x shows three made frames after each real one. The picture is smoother, the controls do not get faster. Start from 30 real frames or more. 3x and more need an RTX 50, or an RTX 40 with the MFG Unlocker.", [1, 0, 1]),
    g(Upscaling, "Frame generation", "fg_backend", "Who makes the extra frames", "Auto is right for nearly everyone: DLSS frame generation on RTX 40 and 50, FSR on other cards. OptiScaler listens to DLSS's and puts Intel's XeFG in its place; see the panel on this page.", [0, 0, 0]),
    g(Upscaling, "Frame generation", "fg_camera", "Camera data for the made frames", "Projection avoids ghosts while the camera turns. Synced reduces wobble around people. Real is LMB's old way.", [0, 0, 0]),
    g(Upscaling, "Frame generation", "mfg_unlocker", "3x and more on RTX 40", "Lets NVIDIA's frame generation make more than one frame on RTX 40 cards. RTX 50 cards do not need it.", [0, 0, 0]),
    g(Upscaling, "Frame generation", "frame_warp_with_fg", "Frame Warp together with it", "Moves finished frames after the newest mouse position while frames are generated as well. Experimental.", [1, 0, 0]),
    g(Upscaling, "Latency", "latency_mode", "Shorter way from input to picture", "Reflex keeps frames from piling up. Boost also holds the card at its highest clock. Frame Warp is experimental. Frame generation needs Reflex.", [0, 0, 0]),
    g(Upscaling, "Latency", "reflex_wait", "Holds the game back to cut the delay", "On: NVIDIA lets the game wait before each frame, which shortens the delay but leaves the card idle for part of the time. Off: more frames, a little more delay.", [2, 0, 0])
        .measured("Off gains 3 to 4 ms a frame (RTX 5090, 4K, DLSS Quality)"),
    g(Upscaling, "Sharpness", "sharpening", "Sharpens the finished picture", "0 is off. 0.2 to 0.4 is plenty; higher makes skin look rough and edges shimmer. Can be changed in F10 while playing.", [0, 0, 0]),
    g(Upscaling, "Sharpness", "sharpen_mode", "The filter used for it", "RCAS is the one RenoDX's mods have: it goes by the light around a pixel, and is gentle with noise and hard edges. NIS is NVIDIA's and stronger.", [0, 0, 0]),
    g(Upscaling, "Sharpness", "scaling_mode", "The game's own render size", "Used only with the upscaler off.", [3, 0, 1])
        .partly("Does nothing while DLSS, FSR or XeSS is on"),
    g(Upscaling, "Sharpness", "taa", "The game's own edge smoothing", "Leave it at Default. With an upscaler the game already takes another way.", [0, 0, 0])
        .risky("0 leaves every edge rough and lets fine things flicker"),
    g(Upscaling, "Experimental", "dlss_nr", "Neural Rendering on the finished picture", "DLSS 5 redraws the finished picture with an AI model. It changes faces and materials, and the model has to be installed.", [3, 0, 2])
        .risky("Experimental: can change faces and flicker"),
    g(Upscaling, "Experimental", "dlss_nr_intensity", "How much of it is used", "Only with DLSS 5 Neural Rendering on.", [0, 0, 0]),
    g(Upscaling, "Experimental", "dlss_nr_structure", "How much it changes shapes", "Only with DLSS 5 Neural Rendering on.", [0, 0, 0]),
    g(Upscaling, "Experimental", "dlss_nr_tone", "How much it changes light and colour", "Only with DLSS 5 Neural Rendering on.", [0, 0, 0]),
    g(Upscaling, "Experimental", "dlss_nr_skin", "How much it changes skin", "Only with DLSS 5 Neural Rendering on.", [0, 0, 0]),
    g(Upscaling, "Experimental", "dlss_nr_build", "Which model file is used", "FP8 is for RTX 50, FP16 for older cards. Auto picks the right one.", [0, 0, 0]),

    // ---------------------------------------------------------------- Shadows
    g(Shadows, "Sun", "rt_directional_shadows", "Real shadow edges instead of shadow maps", "The sun's shadows are traced: sharp at the foot of a thing and softer farther away, without the steps of shadow maps. Of the consoles only the PS5 Pro has this.", [3, 1, 1])
        .measured("2.6 to 2.9 ms a frame against Low (RTX 5090, 1440p drawn, 4 rays)")
        .partly("Low is off; Medium, High and Ultra are the same"),
    g(Shadows, "Sun", "sun_rays", "Rays for each pixel", "More rays make softer edges calmer. 4 is our best picture. Console traces only every second pixel and smooths it with the game's filter, as the PS5 Pro does; use it without Ray Reconstruction.", [3, 0, 0])
        .partly("Only with ray-traced sun shadows"),
    g(Shadows, "Sun", "sun_full_rate", "Every pixel is traced under trees", "Off lets the game trace fewer rays under trees, as on the console; leaf shadows can then lag behind their trees.", [2, 0, 0])
        .partly("Only with ray-traced sun shadows"),
    g(Shadows, "Sun", "sun_leaf_alpha", "Leaves cast leaves, not cards", "Leaves, fences and gratings are tested against their texture, so that the shadow has the real shape. Off gives solid shapes, as in the game.", [2, 0, 0])
        .partly("Only with ray-traced sun shadows"),
    g(Shadows, "Sun", "hair_sun_shadows", "No bald heads in the sun", "The game leaves hair out of its ray-traced sun shadows. On, hair casts shadows on the ground, on skin and on itself.", [1, 0, 0])
        .partly("Only with ray-traced sun shadows"),
    g(Shadows, "Lamps", "rt_local_shadows", "Traced shadows of lamps and headlights", "As the sun's, for street lamps, shop lights and headlights: no blocky edges and no light through walls. Of the consoles only the PS5 Pro has this.", [3, 1, 1])
        .partly("Low is off; Medium, High and Ultra are the same"),
    g(Shadows, "Lamps", "lamp_rays", "Rays for each pixel at lamps", "Every pixel: own rays for each pixel, four at a soft edge, cleaned by Ray Reconstruction. Console: the game's rates (a half, a quarter or an eighth) and its filter. Auto takes the first with Ray Reconstruction, the second without.", [2, 0, 0])
        .partly("Only with ray-traced lamp shadows"),
    g(Shadows, "Lamps", "hair_lamp_shadows", "No bald heads under lamps", "On, hair casts shadows from lamps and headlights. The game leaves it out.", [1, 0, 0])
        .partly("Only with ray-traced lamp shadows"),
    g(Shadows, "Lamps", "light_shadows", "Neon, spots and boat lights too", "Some lights have no shadow in the game's own data and shine through walls and cars. On, those that light up enough cast shadows like the others.", [1, 0, 0])
        .partly("Only with ray-traced lamp shadows"),
    g(Shadows, "Lamps", "light_shadows_reach", "From how many metres of light on", "Smaller takes in more small lights, such as neon strips, and costs more. In busy streets about 6 more lights at 4 m, 15 at 3 m and 33 at 2 m.", [2, 0, 0])
        .partly("Only with Shadows for every light"),
    g(Shadows, "Lamps", "rt_lod_light_shadows", "Traced shadows of far lamps", "Lamps far away cast traced shadows too. The PS5 Pro has it on.", [1, 0, 0]),
    g(Shadows, "Reach and detail", "bvh_quality", "How exact the world is for rays", "The shapes the rays meet, in shadows and in reflections. Ultra+ is above the game's own Ultra and has twice the room for moving and new things, so fence shadows do not flicker in busy places.", [2, 2, 2])
        .measured("Ultra+ takes 700 MB more than Ultra and about 1 ms a frame (RTX 5090; the time is not certain)")
        .partly("Below Ultra+ thin shadows can flicker in full streets"),
    g(Shadows, "Reach and detail", "rt_smallest", "How small a thing may look and still count", "In degrees of what you see. The game drops cars, signs and street furniture from its rays early, so their shadows and mirror images pop in close by. 0.5 reaches two to three times as far. Smaller reaches farther.", [2, 2, 1]),
    g(Shadows, "Reach and detail", "rt_dynamic_shadows", "Moving things in traced shadows", "People and vehicles cast ray-traced shadows as they move.", [1, 1, 0]),
    g(Shadows, "Reach and detail", "rt_positions_mb", "Memory for the shapes rays meet", "In MB. It is only filled as far as it is needed. Raise it with Ultra+ and a card of 16 GB or more.", [0, 0, 1]),
    g(Shadows, "Shadow maps", "directional_shadow_quality", "The sun's shadow map", "Used where the sun is not ray traced. High is the size chosen below. With ray-traced sun shadows keep it at Low, for the map is drawn but hardly seen.", [2, 2, 2])
        .partly("Medium (1280) is smaller than Low (1536)"),
    g(Shadows, "Shadow maps", "csm_res", "Its size at High", "Pixels a side of the sun's shadow map at High; the game has 2048. More is sharper and takes card memory.", [2, 0, 2])
        .partly("Only with Sun shadow quality at High and without ray-traced sun shadows"),
    g(Shadows, "Shadow maps", "csm_full_frustum", "The sharp part over the whole screen", "The game keeps its sharpest shadow map around the character only. On, it covers everything you see.", [1, 2, 0])
        .partly("Only without ray-traced sun shadows"),
    g(Shadows, "Shadow maps", "local_shadow_quality", "Shadow maps of lamps", "Used where lamps are not ray traced. With ray-traced lamp shadows keep it at Low.", [2, 1, 2]),
    g(Shadows, "Shadow maps", "soft_shadows", "Softness of shadow map edges", "Higher is softer, not sharper. Low gives the sharpest edges with our larger sun map.", [1, 0, 0]),
    g(Shadows, "Shadow maps", "directional_screen_space_shadow_quality", "Small contact shadows from the picture", "Dark lines where things touch, found in the picture itself. With ray-traced sun shadows set it to 0.", [1, 0, 0])
        .partly("0 is off; 1, 2 and 3 are the same"),
    g(Shadows, "Details", "hair_tile_shadows", "Shadow maps on hair", "Keeps hair from glowing in the sun where the maps are used.", [1, 0, 0]),
    g(Shadows, "Details", "shadow_grass_shadows", "Shadows of grass", "The consoles have Medium.", [1, 1, 0])
        .partly("Medium, High and Ultra are the same"),
    g(Shadows, "Details", "shadow_alpha_shadow_quality", "Shadows of glass and leaves in maps", "How fine the shadows of see-through things are. High is the full size.", [1, 0, 1])
        .risky("Ultra is only half the size of High: take High"),
    g(Shadows, "Details", "shadow_alpha_tinted_shadows", "Coloured shadows of glass", "Stained glass and tinted windows colour their shadow.", [1, 0, 0]),
    g(Shadows, "Details", "shadow_particle_shadows", "Shadows of smoke and dust", "Smoke, dust and spray cast shadows.", [1, 0, 0]),
    g(Shadows, "Details", "world_height_shadow_quality", "Broad shadows of the far land", "Shadows of hills and far buildings from a height map.", [1, 0, 0])
        .partly("A strength from 0 to 1; 2 and 3 are the same as 1"),

    // ---------------------------------------------------------------- Light and reflections
    g(Lighting, "Bounced light", "global_illumination_quality", "Light that comes back from surfaces", "The biggest part of the lighting, in shade and indoors. The PS5 Pro has High, the other consoles Medium. Higher has four times High's light probes, Ultra sixteen times: finer light in corners and under things, for the fastest cards.", [3, 0, 2]),
    g(Lighting, "Bounced light", "rt_gi_ultra", "Old switch for Ultra", "Not needed any more: Higher and Ultra above bring it along.", [0, 0, 0]),
    g(Lighting, "Bounced light", "gi_history", "How long the light is remembered", "Long is calm but leaves trails behind people, short answers at once but boils on leaves and in the shade. 0.98 lies between them. Game is the longest.", [0, 0, 0])
        .partly("Only with Ray tracing quality at Crisp or Raw"),
    g(Lighting, "Bounced light", "gi_steady", "A longer memory on like surfaces", "Calmer light on still surfaces, at the price of trails behind what moves.", [0, 0, 0]),
    g(Lighting, "Bounced light", "ambient_lighting_quality", "Light in the shade", "Fineness of the light where neither sun nor lamps reach. The consoles have Medium.", [1, 0, 0]),
    g(Lighting, "Direct light", "lighting_quality", "Light of the sun and lamps", "The light itself, without its shadows.", [1, 0, 0])
        .partly("Medium, High and Ultra are the same"),
    g(Lighting, "Direct light", "alpha_transmission", "Light through leaves and cloth", "Leaves, curtains and thin cloth let light through.", [1, 0, 0])
        .partly("Medium, High and Ultra are the same"),
    g(Lighting, "Direct light", "subsurface_scatter_quality", "Light inside skin", "Softens skin the way light does inside it. Low makes faces look like plaster.", [1, 0, 0])
        .partly("Low and Medium are the same, and so are High and Ultra"),
    g(Lighting, "Reflections", "reflection_quality", "Reflections on every surface", "Fineness of the ray-traced reflections. Raw reflections hold it at the top by themselves.", [2, 0, 0])
        .partly("Medium, High and Ultra are the same"),
    g(Lighting, "Reflections", "mirror_quality", "Mirrors", "Size of the picture in real mirrors, for example in bathrooms and shops.", [1, 0, 0]),
    g(Lighting, "Reflections", "water_lighting_quality", "Light on water", "Light and glitter on the water.", [1, 0, 0])
        .partly("Medium, High and Ultra are the same"),
    g(Lighting, "Reflections", "water_reflection_res_x", "Width of the water's mirror image", "In pixels, for the plain reflection under the traced one. Set both sizes together, two to one.", [1, 0, 1]),
    g(Lighting, "Reflections", "water_reflection_res_y", "Height of the water's mirror image", "In pixels; half of the width.", [1, 0, 1]),

    // ---------------------------------------------------------------- World detail
    g(World, "Trees and plants", "tree_reach", "Full trees before flat pictures", "How many times as far a tree is a real model before the game puts a flat picture in its place. At 1x palms turn into blobs from 70 to 140 m on. The number of real trees grows with the square: 2x is four times as many.", [2, 3, 1]),
    g(World, "Trees and plants", "tree_detail", "How far trees stay detailed", "Large trees and palms, from about 6 m tall, spring into full detail, with moving leaves, 10 to 20 m in front of you. This moves that point out, as many times as you choose. It sets Tree quality with it, which F10 can change while you play.", [2, 2, 1]),
    g(World, "Trees and plants", "small_tree_detail", "How far small trees stay detailed", "The same for small trees and palms of about 3 to 6 m, as they stand along streets. Never farther than large trees.", [2, 1, 1]),
    g(World, "Trees and plants", "plant_detail", "How far bushes and plants stay detailed", "The same for bushes and plants under about 3 m. Raise it if bushes still change close to you; lower it first if dense green, such as the swamp, gets slow.", [2, 1, 1]),
    g(World, "Trees and plants", "tree_quality", "The engine's own tree level", "Ultra uses the distance above in full, High half of it, Medium is the game's (and the consoles'). F10 changes it while you play.", [2, 2, 0]),
    g(World, "Trees and plants", "imposter_quality", "The flat pictures of far trees", "Fineness of the flat pictures that stand in for far trees.", [1, 0, 1])
        .partly("Low and Medium are the same"),
    g(World, "Trees and plants", "tree_tessellation", "Rounder trunks", "Rounds off trunks and branches close by.", [3, 0, 0])
        .risky("Trees flicker and it costs a lot; LMB turned it off for that"),
    g(World, "Distance", "lod_scale", "How far everything keeps its detail", "One factor for the distance at which all things turn simpler, trees included. 1.5 is a good step up. 2 and more cost a lot of the processor's time.", [2, 3, 1]),
    g(World, "Distance", "view_distance", "The same, in LMB's words", "LMB's older setting for the same thing.", [2, 3, 1])
        .partly("Not used while Object detail distance is set"),
    g(World, "Distance", "real_houses", "Real buildings before plain ones", "How many times as far real buildings stand before the game puts plain ones with coarse walls in their place.", [2, 2, 2]),
    g(World, "Distance", "small_cull_threshold", "Small things left out", "Things that look smaller than this are not drawn. 0 draws everything, higher saves work.", [1, 2, 0])
        .risky("High values make litter, signs and railings vanish close by"),
    g(World, "Textures", "textures_finer", "How far fine textures reach", "The game loads textures for the size it draws at and forgets that an upscaler needs finer ones, so walls stay blurred from some way off. This lets each level reach that many times as far. Gives way by itself when card memory runs short.", [0, 0, 3]),
    g(World, "Textures", "texture_ask", "Sharp roads and walls around you", "Within how many metres every road, wall and roof asks for its fine textures. The game stops at 5 to 25 m for most.", [0, 1, 2]),
    g(World, "Textures", "texture_hold", "No walls that go sharp and blurred again", "How long a texture stays after it was last needed. The game drops it after half a second, which makes signs and walls pulse.", [0, 0, 2]),
    g(World, "Textures", "textures_for_output", "Goes by the size shown, not the one drawn", "With an upscaler the game picks textures for the small picture. On, it picks them for the one you see.", [0, 0, 2]),
    g(World, "Textures", "stream_budget", "Card memory for textures and shapes", "In MB; 0 lets the game decide. 16384 is for cards with 24 GB and more, 8000 is a good value for 16 GB. Too much makes the card run over, and everything stutters.", [0, 0, 3])
        .risky("Above half of the card's memory everything stutters"),
    g(World, "Textures", "texture_detail", "Coarser textures to save memory", "One level down takes about three quarters off the nearest textures. For cards with 8 GB.", [0, 0, 3]),
    g(World, "Textures", "texture_bias", "How fine textures are drawn", "Auto fits the upscaler. Higher is softer and calms dark lines on clothes and grilles.", [0, 0, 0]),
    g(World, "Textures", "aniso_16", "Sharp ground at a slant", "Roads and floors stay sharp into the distance.", [1, 0, 0]),
    g(World, "Textures", "texture_streaming_quality", "Room for loading textures", "How much the game loads ahead. The consoles have Medium.", [0, 1, 2]),
    g(World, "Textures", "max_tex_upgrades_per_frame", "Textures made finer in one frame", "More brings sharp textures sooner after a fast drive, and can cost a hitch.", [0, 1, 0]),
    g(World, "Textures", "decoration_resolution_shift", "Size of decoration textures", "0 is the full size; each step halves it.", [0, 0, 1]),
    g(World, "People and vehicles", "vehicle_hd_count", "Cars in full detail at once", "How many cars show every part and their interior. The PS5 Pro has 2.", [1, 2, 1]),
    g(World, "People and vehicles", "vehicle_max_texture_quality", "Finest textures of cars", "The consoles have Ultra.", [0, 0, 1]),
    g(World, "People and vehicles", "vehicle_lod_bias", "Detail of cars farther away", "Below 0 cars keep their detail longer, above 0 they lose it sooner.", [1, 1, 0]),
    g(World, "People and vehicles", "ped_prop_max_texture_quality", "Textures of what people carry", "Bags, phones, cups and the like.", [0, 0, 1]),
    g(World, "People and vehicles", "weapon_max_texture_quality", "Finest textures of weapons", "The consoles have Medium.", [0, 0, 1]),
    g(World, "People and vehicles", "damage_models_enabled", "Dents and broken parts", "Cars and things show damage.", [0, 1, 1]),

    // ---------------------------------------------------------------- Effects
    g(Effects, "Screen effects", "motion_blur", "Blur of what moves", "The game's motion blur. A matter of taste.", [1, 0, 0]),
    g(Effects, "Screen effects", "motion_blur_scale", "How strong it is", "1 is the game's; the PS5 Pro has 1.5.", [0, 0, 0]),
    g(Effects, "Screen effects", "motion_blur_limit", "The longest blur", "The most a pixel is drawn out. 16 on all consoles.", [0, 0, 0]),
    g(Effects, "Screen effects", "depth_of_field", "Blur of what is out of focus", "Mostly in cutscenes and while aiming.", [1, 0, 0]),
    g(Effects, "Screen effects", "vignette", "Dark edges of the picture", "Off takes out the round vignette and the dark edges of ordinary play.", [0, 0, 0]),
    g(Effects, "Screen effects", "aim_vignette", "Darker edges while aiming", "Also while driving fast.", [0, 0, 0]),
    g(Effects, "Screen effects", "heatwave", "Shimmer over hot ground", "The air over roads and roofs shimmers on hot days.", [1, 0, 0]),
    g(Effects, "Screen effects", "lens_flares_screen_res_div_exponent", "Size of lens flares", "0 is the full size; each step halves it.", [1, 0, 0]),
    g(Effects, "Fog, smoke and weather", "volumetrics_raymarch_quality", "Fog and light shafts", "How finely fog and light shafts are traced. The consoles have Medium.", [2, 0, 0]),
    g(Effects, "Fog, smoke and weather", "volumetrics_raymarch_resolution_unclamped", "Fog at its full size", "Off draws fog coarser on large pictures.", [2, 0, 1]),
    g(Effects, "Fog, smoke and weather", "volumetrics_lighting_quality", "Light inside fog", "Lamps and headlights in fog and smoke. The consoles have Medium.", [2, 0, 0]),
    g(Effects, "Fog, smoke and weather", "particle_quality", "Smoke, sparks and dust", "How many and how fine.", [1, 1, 0]),
    g(Effects, "Fog, smoke and weather", "particle_lighting_quality", "Light on smoke and dust", "The consoles have High.", [1, 0, 0]),
    g(Effects, "Fog, smoke and weather", "weather_fix", "Weather by the season's tables", "Repairs the weather, which otherwise gets stuck.", [0, 0, 0]),
    g(Effects, "Fog, smoke and weather", "rain_fix", "Rain between missions", "Lets it rain again outside missions.", [0, 0, 0]),
    g(Effects, "Fog, smoke and weather", "timecycle_quality", "Changes of light over the day", "How finely sky and light change with the hour. The consoles have Medium.", [0, 1, 0]),
    g(Effects, "Water", "water_simulation_quality", "Movement of the water", "Waves around boats and swimmers. The consoles have High.", [1, 1, 0]),
    g(Effects, "Water", "water_surface_wave_sim_quality", "Waves on the surface", "Fineness of the open water's waves. The consoles have High.", [1, 1, 0]),
    g(Effects, "Water", "water_tessellation_quality", "Shape of the waves", "How finely the surface is shaped.", [1, 0, 0]),
    g(Effects, "Water", "water_disturber_order", "Ripples without flicker", "Keeps ripples in a fixed order. Leave it on.", [0, 0, 0]),
    g(Effects, "Surfaces and hair", "tessellation", "Real bumps on near surfaces", "Rocks, bark and walls get real shape close by. The consoles have High.", [2, 0, 0]),
    g(Effects, "Surfaces and hair", "decal_quality", "Dirt, posters and tyre marks", "Fineness of what lies on surfaces.", [1, 0, 0])
        .partly("Low and Medium are the same, and so are High and Ultra"),
    g(Effects, "Surfaces and hair", "deepsurface_quality", "Sand and mud that give way", "Footprints and tyre tracks in sand and mud.", [1, 0, 1])
        .risky("Ultra can flicker on sand and mud; High is safe"),
    g(Effects, "Surfaces and hair", "fur_display_quality", "Fur of animals", "Fineness of fur.", [1, 0, 0])
        .partly("Low and Medium are the same, and so are High and Ultra"),
    g(Effects, "Surfaces and hair", "hair_simulation_quality", "Movement of hair", "How finely hair moves. The consoles have High.", [1, 1, 0]),
    g(Effects, "Surfaces and hair", "hair_gpu_memory_budget", "Memory for hair", "Room for strands on the card, set as the game starts. The consoles have High.", [1, 0, 1]),

    // ---------------------------------------------------------------- Display and HDR
    g(Display, "Screen", "monitor", "The screen the game opens on", "Only with more than one screen.", [0, 0, 0]),
    g(Display, "Screen", "resolution", "Size of the finished picture", "Match monitor is right for nearly everyone. What is drawn is set by the upscaler.", [3, 0, 2]),
    g(Display, "Screen", "window_mode", "Borderless, fullscreen or window", "Borderless is as fast as fullscreen and switches at once.", [0, 0, 0]),
    g(Display, "Screen", "frame_rate", "The most real frames a second", "Made frames come on top. 0 is no cap.", [0, 0, 0]),
    g(Display, "Screen", "frame_pacing", "Evenly spaced frames", "Auto VRR holds the frames just under what a G-Sync or FreeSync screen shows.", [0, 0, 0]),
    g(Display, "Screen", "vsync", "Waits for the screen", "No torn picture. With Auto VRR it hardly adds delay.", [0, 0, 0]),
    g(Display, "Screen", "no_tearing", "Never shows a torn picture", "Forbids it entirely. Leave it off with G-Sync or FreeSync.", [0, 0, 0]),
    g(Display, "Screen", "sync_interval", "Screen refreshes for one frame", "0 follows VSync. 2 halves the frame rate.", [0, 0, 0])
        .partly("Counts only without a frame rate cap"),
    g(Display, "Screen", "background_fps", "Frames while you are elsewhere", "Saves power while another window is in front.", [0, 0, 0]),
    g(Display, "Screen", "gamma", "Brightness of an SDR picture", "15 is the game's.", [0, 0, 0])
        .partly("Not used with HDR"),
    g(Display, "HDR", "hdr", "HDR picture", "Needs an HDR screen with HDR switched on in Windows.", [0, 0, 0]),
    g(Display, "HDR", "hdr_auto", "Notices the screen's HDR", "Goes by what Windows says of the screen.", [0, 0, 0]),
    g(Display, "HDR", "hdr_tonemap", "Musa's RenoDX picture", "PhotopicDRT is the mod's own look. Vanilla is the game's picture, Vanilla+ its SDR look taken up to your screen's peak, PsychoV another look of the mod's.", [0, 0, 0]),
    g(Display, "HDR", "hdr_peak_nits", "The brightest your screen can show", "0 takes what Windows says. Run the Windows HDR Calibration app for a right value.", [0, 0, 0])
        .partly("Not used by the tone mappers Vanilla and SDR"),
    g(Display, "HDR", "hdr_paper_white", "How bright white is in the game", "The brightness of the picture itself, not of the HUD. 203 is the reference; more is brighter overall.", [0, 0, 0])
        .partly("Not used by the tone mapper Vanilla"),
    g(Display, "HDR", "renodx_ui_nits", "How bright white is in HUD and menus", "The brightness of the HUD, the map, the menus and the F10 menu. The picture stays as it is.", [0, 0, 0])
        .partly("Not used by the tone mapper Vanilla"),
    g(Display, "HDR", "renodx_gamut", "How strong colours may get", "Auto goes by your screen. DCI-P3 and BT.2020 are for screens that report nothing.", [0, 0, 0])
        .partly("PhotopicDRT only"),
    g(Display, "HDR picture", "renodx_exposure", "Brightness before tone mapping", "1 is the game's.", [0, 0, 0]),
    g(Display, "HDR picture", "renodx_highlights", "Bright parts", "50 changes nothing.", [0, 0, 0]).partly("PhotopicDRT and PsychoV"),
    g(Display, "HDR picture", "renodx_shadows", "Dark parts", "50 changes nothing.", [0, 0, 0]).partly("PhotopicDRT and PsychoV"),
    g(Display, "HDR picture", "renodx_contrast", "Contrast around mid grey", "50 changes nothing.", [0, 0, 0]).partly("PhotopicDRT and PsychoV"),
    g(Display, "HDR picture", "renodx_saturation", "Strength of colours", "50 changes nothing.", [0, 0, 0]).partly("PhotopicDRT and PsychoV"),
    g(Display, "HDR picture", "renodx_blowout", "Brightest parts go white", "0 is off.", [0, 0, 0]).partly("PhotopicDRT only"),
    g(Display, "HDR picture", "renodx_flare", "Deeper blacks", "0 is off.", [0, 0, 0]).partly("PhotopicDRT only"),
    g(Display, "HDR picture", "renodx_scene_grading", "The game's colour mood", "100 % is the game's; less takes its tint and contrast back.", [0, 0, 0]),
    g(Display, "HDR picture", "renodx_scotopic_shift", "Bluish darkness", "100 % is the game's. Shows at night only.", [0, 0, 0]),
    g(Display, "HDR picture", "renodx_bloom", "Glow around lights", "100 % is the game's.", [0, 0, 0]),
    g(Display, "HDR picture", "renodx_lens_flares", "Flares and stars around lamps", "100 % is the game's.", [0, 0, 0]),
    g(Display, "HDR picture", "renodx_dynamic_gradient", "Dark and tinted edges", "100 % is the game's.", [0, 0, 0]).partly("Off while Screen vignette is off"),
    g(Display, "HDR picture", "renodx_vignette", "Round dark corners", "100 % is the game's.", [0, 0, 0]).partly("Off while Screen vignette is off"),
    g(Display, "HDR picture", "renodx_film_grain", "Fine moving grain, as on film", "RenoDX's own grain by ShortFuse, the same as its ReShade effect. Strongest in dark and middle tones, none in bright ones, and not on the HUD. 0 is off, 50 is the usual strength. Turn the grain in ReShade off, or you see both.", [0, 0, 0])
        .partly("Not used by the tone mapper Vanilla"),
    g(Display, "HDR picture", "renodx_shadow_contrast", "Local contrast in dark parts", "100 % is the game's.", [0, 0, 0]).partly("Shows only in scenes where the game itself uses local contrast; most of the time it does not"),
    g(Display, "HDR picture", "renodx_highlight_contrast", "Local contrast in bright parts", "100 % is the game's.", [0, 0, 0]).partly("Shows only in scenes where the game itself uses local contrast; most of the time it does not"),
    g(Display, "HDR picture", "renodx_detail_contrast", "Local contrast of fine detail", "100 % is the game's.", [0, 0, 0]).partly("Shows only in scenes where the game itself uses local contrast; most of the time it does not"),

    // ---------------------------------------------------------------- Controls
    g(Controls, "Mouse and keyboard", "kbm_enabled", "Play with mouse and keyboard", "Off leaves the game to the controller alone.", [0, 0, 0]),
    g(Controls, "Mouse and keyboard", "preset", "Key layout", "Custom keys are set in F10, Controls.", [0, 0, 0]),
    g(Controls, "Mouse and keyboard", "keyboard_driving", "Steer with the keys", "Smooths the steering of A and D.", [0, 0, 0]),
    g(Controls, "Mouse and keyboard", "mixed_input", "Mouse and controller at once", "For gyro aiming and Steam Input.", [0, 0, 0]),
    g(Controls, "Mouse and keyboard", "prompts", "Button pictures in the game", "Auto follows what you use.", [0, 0, 0]),
    g(Controls, "First person", "first_person", "The view from the character's eyes", "F7 switches it while you play.", [0, 0, 0]),
    g(Controls, "First person", "first_person_fov", "Width of that view", "In degrees. Default is the game's.", [0, 0, 0]),
    g(Controls, "First person", "pad_first_person", "Controller shortcut for it", "Which buttons switch the view.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_haptics", "Fine vibration", "The PS5's haptics, by cable or Bluetooth.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_ps5_feel", "Vibration tuned as on the PS5", "For PlayStation controllers only. Auto leaves Xbox controllers alone.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_haptics_gain", "Strength of the vibration", "In decibels.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_triggers", "Triggers that push back", "For weapons, brakes and the throttle.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_trigger_strength", "How hard they push", "In percent.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_trigger_rumble", "Vibration in the triggers", "For example when a wheel slips.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_speaker", "Sound from the controller", "The phone and other small sounds.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_speaker_gain", "Its volume", "In decibels.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_police_radio", "Police radio from the controller", "Needs the speaker.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_lightbar", "Colours of the light bar", "Police lights and other signals.", [0, 0, 0]),
    g(Controls, "DualSense", "ds_touchpad_map", "Move the map with the touchpad", "One finger moves it, two zoom.", [0, 0, 0]),

    // ---------------------------------------------------------------- Overlay
    g(Overlay, "Frame rate display", "perf_overlay", "The panel of F9", "How much it shows from the start.", [0, 0, 0]),
    g(Overlay, "Frame rate display", "perf_overlay_style", "Its look", "Modern or classic.", [0, 0, 0]),
    g(Overlay, "Frame rate display", "panel_corner", "Where it sits", "The corner of the screen.", [0, 0, 0]),
    g(Overlay, "Frame rate display", "hud_specs", "Names of your card and processor", "Shown in the panel.", [0, 0, 0]),
    g(Overlay, "Menus and notices", "ui_half", "Size of the HUD's picture", "Default is the full size. Off keeps every step of it at the full size.", [1, 0, 1]),
    g(Overlay, "Menus and notices", "shader_toast", "Notice while shaders are made", "Says when a stutter comes from that.", [0, 0, 0]),
    g(Overlay, "Menus and notices", "reduce_motion", "Fewer moving menus", "In the launcher and in F10.", [0, 0, 0]),
    g(Overlay, "Menus and notices", "boot_hint", "Reminder of F10 at the start", "A line as the game starts.", [0, 0, 0]),
    g(Overlay, "Menus and notices", "pad_chord", "Open F10 with the controller", "View and Menu together.", [0, 0, 0]),
    g(Overlay, "Menus and notices", "enabled", "Trophies", "LMB's own trophies for the game.", [0, 0, 0]),

    // ---------------------------------------------------------------- Game and sound
    g(Game, "Start", "console", "The console settings underneath", "Whose settings count where you choose nothing. Series X is right for cards with 10 GB and more.", [2, 1, 2]),
    g(Game, "Start", "movies", "Films at the start", "Intro skips the logos only.", [0, 0, 0])
        .risky("Off also leaves the televisions in the game black"),
    g(Game, "Start", "ultimate_edition", "Its extras, if you own it", "Turns on what the Ultimate Edition adds.", [0, 0, 0]),
    g(Game, "Start", "vice_city_pack", "Its extras, if you own it", "Turns on what the Vice City Pack adds.", [0, 0, 0]),
    g(Game, "Start", "extra_ids", "Other add-ons by number", "For add-ons that have no switch here.", [0, 0, 0]),
    g(Game, "Sound", "sound_sphere", "Sound from all around", "With headphones and DTS Headphone:X, Dolby Atmos or Windows Sonic on: the game mixes for sixteen speakers around, above and below you. Without one of those nothing changes.", [0, 1, 0]),
    g(Game, "Sound", "sound_tone", "Fuller, less sharp sound with DTS", "Evens out what DTS Headphone:X does to the sound: more warmth, less hiss. dtsx is the measured strength. Leave it off with other formats.", [0, 0, 0])
        .partly("Only for DTS Headphone:X"),
    g(Game, "Memory", "vram_limit", "The most card memory used", "Leaves room for a browser or a recording.", [0, 0, 2]),
    g(Game, "Memory", "card_budget", "The same, in MB", "0 lets the game decide.", [0, 0, 2]),
    g(Game, "Memory", "low_memory", "For PCs with 16 GB of memory", "On keeps less in memory and loads more often. Auto decides by your PC.", [0, 1, 0]),
    g(Game, "Shaders", "prewarm_tier", "Shaders made before you play", "Full takes longer once and stutters least. Essential starts sooner.", [0, 1, 0]),
    g(Game, "Shaders", "shader_replace", "Our own shaders", "The smooth shadow edges, hair shadows and calmer light come from here. Leave it at Auto.", [0, 0, 0])
        .risky("Off takes most of LMB Smoove's shadow work out"),
    g(Game, "Other programs", "reshade", "Loads ReShade by itself", "For ReShade beside the game without OptiScaler. Turn it off if OptiScaler loads ReShade, or it runs twice.", [1, 0, 0]),
    g(Game, "Updates", "check_on_startup", "Look for official LMB versions", "Only tells you. An official version would take LMB Smoove's place, so nothing is installed from here.", [0, 0, 0]),
    g(Game, "Updates", "channel", "Which versions it looks for", "Stable or experimental.", [0, 0, 0]),

    // ---------------------------------------------------------------- Advanced engine
    g(Engine, "Texture distances by kind", "tex_lod_scale_global", "A factor on all of them", "All texture distances at once. 4 loads fine textures far out.", [0, 0, 3]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_buildings", "Buildings", "Multiplies with the one for all.", [0, 0, 2]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_objects", "Objects", "Multiplies with the one for all.", [0, 0, 2]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_hd", "Detailed models", "Multiplies with the one for all.", [0, 0, 2]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_orphan_hd", "Detailed models without a far version", "Multiplies with the one for all.", [0, 0, 1]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_lod", "Far models", "Multiplies with the one for all.", [0, 0, 1]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_slod1", "Very far models, first step", "Multiplies with the one for all.", [0, 0, 1]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_slod2", "Very far models, second step", "Multiplies with the one for all.", [0, 0, 1]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_slod3", "Very far models, third step", "Multiplies with the one for all.", [0, 0, 1]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_slod4", "Very far models, last step", "Multiplies with the one for all.", [0, 0, 1]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_mat_high", "Finest layer of materials", "Multiplies with the one for all.", [0, 0, 2]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_mat_med", "Middle layer of materials", "Multiplies with the one for all.", [0, 0, 1]),
    g(Engine, "Texture distances by kind", "tex_lod_scale_mat_low", "Coarsest layer of materials", "Multiplies with the one for all.", [0, 0, 1]),
    g(Engine, CARE, "manual_mip_bias", "Moves all textures sharper or softer", "Below 0 is sharper than the picture can show, above 0 is blurred. The upscaler sets the right value by itself.", [0, 0, 1])
        .risky("Below 0 textures shimmer and crawl; above 0 all of them blur"),
    g(Engine, CARE, "vrs_enabled", "Draws parts of the picture coarser", "Saves work by shading four pixels as one. Upscalers and Ray Reconstruction see the blocks.", [0, 0, 0])
        .risky("Blocky, smeared places, most of all with DLSS"),
    dead("water_quality", "Water quality"),
    dead("volumetrics_quality", "Fog quality"),
    dead("texture_quality", "Texture quality"),
    dead("pom_quality", "Depth in flat surfaces"),
    dead("ped_max_texture_quality", "Finest textures of people"),
    dead("grass_lod", "Distance of grass detail"),
    dead("shadow_long_shadows", "Long shadows"),
    dead("ssro_sample_count", "Samples of screen-space light"),
    dead("water_reflection_ssr", "Screen-space reflections on water"),
    dead("map_msaa", "Smoother lines on the map"),
    dead("async_compute_enabled", "Work beside the drawing"),
    dead("transfer_queues_enabled", "Copies beside the drawing"),
    dead("desired_fps", "Wished frame rate"),
    dead("graphics_quality_preset", "The game's own preset number"),
    dead("sharpen_intensity", "A second sharpening"),
];

pub fn of(key: &str) -> Option<&'static Guide> {
    GUIDE.iter().find(|guide| guide.key == key)
}
