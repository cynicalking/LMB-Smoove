# Changelog

LMB Smoove is our own build of LarpMoreBetter (LMB) 0.8.1, everything added and fixed since the original. Version 1.0.4, 31 December 2026.

## New in 1.0.4

A hotfix for one fault.

- No more flat, dark squares on the sea with ray-traced sun shadows on. They stood round posts and boats and on the line of the horizon, in the sun's glint and beside it. Far water took the sunlight of what lies behind it, the ground of the sea or nothing at all; that is worked out in tiles of 16 x 16 pixels, and a dark one took the sun from the water in it.

**What it gives up:** water beyond the sun's shadow maps, some 75 m away, has all of the sun now, as with ray-traced sun shadows off. Where that sunlight was right, near piers and in shallow water by a far shore, a ray-traced shadow on the water is gone with the squares. Everything solid keeps its ray-traced shadows, and near water its usual ones. `LARP_WATER_SUN_RAYS = "1"` under `[overrides]` in `lmb.toml` brings the old way back, squares and all. Sun rays of the water's own would be the better mend; they are not made yet.

**How sure we are:** looked at in play, the squares are gone. **The first start builds all shaders anew**, which takes some minutes.

Correction to 1.0.3: it said that about one reading in seven of large trees is a detail step off. That was the measurement, not the trees. What stays open is that now and then a tree changes to its finest model only a few metres away.

## New in 1.0.3

- Trees no longer vanish and come back while you drive. Their models are to reach two and a half times as far since step 76, but the game wrote its own distance over that again: models faded out far too soon, and their flat pictures came too late. The longer distance really holds now, so more trees are drawn.
- Small trees, palms and bushes keep their detail farther out, each with a setting of its own in the launcher: **Small tree detail distance** (4 times, was 1.5) and **Bush and plant detail distance** (2.5 times, was 1.5).
- Bounced light has two levels above High: **Higher**, with four times as many light probes, and **Ultra**, with sixteen times. Both are for the fastest cards. **`ultra` in `lmb.toml` was held at High before unless a second switch was on. It is really Ultra now, and dearer.**
- Without a frame-rate limit the game told its scripts that it runs at 1,000 frames a second. They hear 60 now. A script that counts frames would have waited many times too long.
- Raw reflections ask Windows about memory once and not before every read. This is meant to save processor time.

**What it costs:** roughly 1 to 2 ms a frame at 4K on an RTX 5090, before frame generation, read from two sessions at different places. If green places get slow, set **3D tree distance** in the launcher to 2 or 1.5.

**How sure we are:** the trees were looked at and measured in play. Higher and Ultra have only been tested outside the game so far, and nobody has judged how they look or what they cost. **Still open:** now and then a tree changes to its finest model only a few metres in front of you.

## New in 1.0.2

- Glass faces of towers no longer turn light for single moments.
- Lit windows and rooms of far flats no longer all come on for a few frames at night.
- Roads in reflections on glass are no longer covered by white sheets. Lines, arrows and crossings stay readable. This costs about 0.6 ms a frame at 4K on an RTX 5090; `LARP_DECAL_BLEND = "0"` under `[overrides]` in `lmb.toml` switches it off.
- Glass and water keep their data for Ray Reconstruction in every frame. It was lost in many frames before, at some places in most of them.

All of it was compared on film, frame by frame, with and without each change, at a few places only. Hardly any of it has been judged in ordinary play yet. `larp-launcher.exe` is the same as in 1.0.1.

## New in 1.0.1

- Houses that are one building with their string of lights cast shadows, and are in reflections and bounced light. The sun shone straight through some of them.
- Trees and bushes in the water have gaps between their leaves again, and no longer come and go as you move.
- Strip lights on boats and cars cast real shadows.
- Sharpening is RCAS, the one RenoDX's mods have, in place of FidelityFX CAS. It is a little softer at the same number.
- Textures are read at the right level where materials blend: fewer specks, less shimmer. **The first start builds all shaders anew**, which takes some minutes.
- In F10 the rows Upscaler and Ray Reconstruction say that they need a restart while raw reflections are on.
- The download is built for AMD Zen 5 only; `larp.exe` for other processors is no longer in it. The README says how to build one.

Most of it has been played for one evening only, some of it not at all: see the column *State*.

## How to read this

- **#** is the number of the step, in the order they were made.
- **Kind:** *New* is something LMB did not have. *Fixed* is a fault that is gone or should be. *Better* goes further than before.
- **State** says how sure it is:
  - **Confirmed:** looked at in the game and right.
  - **Measured:** the effect was read out in the running game or on the graphics card, not judged by eye.
  - **Not judged:** in the build and tested by itself, but nobody has reported on it, good or bad.
  - **Off:** in the build, switched off by a setting.

## The short version

- Smooth ray-traced shadow edges, hair that casts proper shadows, and fence shadows that no longer flicker.
- Many lights that shone through walls and cars now cast shadows.
- Near buildings and roads load their sharp textures from 300 m on. Trees are full models two and a half times as far out.
- Rough surfaces no longer reflect like polished ones, and Ray Reconstruction loses its picture less often.
- Musa Haji's RenoDX mod is built in for HDR.
- Real 3D sound on headphones with DTS Headphone:X, Dolby Atmos or Windows Sonic.
- Most engine settings change without a restart.
- A launcher made for this build: clear pages, what every setting does and costs, and presets for the strongest PCs and for the PS5 Pro.
- Several crashes are fixed, and so is the drop to single-digit frames in crowded places.

## Shadows

| # | Kind | What changed | State |
|---|---|---|---|
| 6 | Fixed | Stair-stepped shadow edges in motion. The programs for ray-traced sun and lamp shadows were replaced; the sun has four rays per pixel at full rate | Confirmed |
| 5 | Fixed | LMB held ray-traced sun and lamp shadows below the level chosen in the settings. They run at that level now | Confirmed |
| 7 | New | Characters' hair casts shadows from lamps | Confirmed |
| 11 | Fixed | Bald shadows in sunlight, and sunlight shining through hair | Confirmed |
| 51 | Fixed | Fence shadows that flicker, with whole pieces gone from one frame to the next. The game has room for twice as many ray-traced objects per frame now. Works at `bvh_quality = "ultra+"` only | Confirmed |
| 50 | Better | Cars, signs and street furniture stay in ray-traced shadows and reflections much farther out: by the code about twice as far in reflections, two and a half to three times for the sun | Measured |
| 4 | Fixed | Grainy lamp shadows, solid shadows under leaves and fences, tree shadows that lag behind | Not judged |
| 32 | Fixed | Dots in the sun shadow of a fence while the camera moves | Not judged |
| 56 | Fixed | Lamp shadows traced in every second pixel wrote the filled pixels to the wrong column | Not judged |
| 110 | Fixed | Flat, dark squares of 16 x 16 pixels on the sea with ray-traced sun shadows on, round posts and boats, on the horizon and in the sun's glint. Far water took the sunlight of what lies behind it. It has all of the sun now, as with ray-traced sun shadows off; near water keeps its shadows, and so does everything solid | Confirmed |
| 57 | Fixed | Square holes of 16 x 16 pixels that were possible in the sun's shadow | Not judged |
| 66 | Better | Every pixel has its own rays for lamp shadows, four at soft edges, and Ray Reconstruction alone smooths them | Not judged |
| 2 | Fixed | Blurry or flickering sun shadow maps. Only matters when ray-traced sun shadows are on Low | Not judged; partly off here |
| 12 | Fixed | A fault of step 2 (extra draws, objects popping in), and the small sharp area of lamp shadow maps at night. LMB's faster occlusion culling is on again. Two new sliders in F10: Local Shadow Bubble and Sun Cascade Lambda | Not judged |

## Lights

| # | Kind | What changed | State |
|---|---|---|---|
| 1 | Fixed | Dark lamp globes and windows at night | Not judged |
| 18 | Fixed | Lamps near the camera that blink at night. The game's list holds 384 lights; its own now come first | Not judged |
| 20 | Fixed | Lights that shine through cars and walls: neon tubes, some coloured spots and some lamps have no shadow in the game's own data. They cast ray-traced shadows now | Not judged |
| 87 | Fixed | A dark hook beside the shoes of people on a boat's deck at night. The strip lights of boats and cars cast real ray-traced shadows now | Not judged |
| 88 | Fixed | Trees and bushes no longer drop out of reflections in dense woods; swaying plants cost the rays less there | Not judged |
| 89 | Fixed | Distant things no longer load and unload every 0.4 seconds for some scripts | Not judged |
| 90 | Fixed | Room for twice as many detailed objects before the game ends itself | Not judged |
| 91 | Better | Small plants use less detail far away; trees and palms keep theirs. It held back small trees and palms as well; replaced by step 106 | Replaced |
| 92 | Fixed | Textures are read at the right level where materials blend: fewer specks and less shimmer | Not judged |
| 94 | Fixed | Houses whose string of lights is part of the same building cast shadows and are in reflections and bounced light; the sun shone through them | Measured; by lamps and a flashlight looked at and right |
| 95 | New | Sharpening is RCAS, the one RenoDX's mods have, in place of CAS | Measured |
| 100 | Fixed | The lit windows of far buildings all came on for three frames whenever a far building was wanted before it was loaded | Measured on film |
| 25 | Better | The same for lights on boats, cars and other moving things. Small floor lights no longer shine through furniture above them | Not judged |
| 35 | Fixed | A station hall that was black under its own ceiling lamps | Not judged |
| 36 | Fixed | Squares without a lamp's light where many lamps stand together, such as a petrol station at night. The game gave rays to the first 16 lamps of a tile only | Measured |
| - | Better | Setting, 28 December: lights from 2.5 m reach cast shadows, 4 m before (`LARP_LIGHT_SHADOWS_REACH`). Meant for the blue neon strips in the strip club | Not judged |

## Reflections and Ray Reconstruction

| # | Kind | What changed | State |
|---|---|---|---|
| 52 | Fixed | Reflections too sharp on every material. Rough surfaces use the game's own smoothed reflections again; mirrors, puddles and glass keep their own rays | Not judged |
| 71 | Fixed | White specks on glossy white surfaces, which came with step 52 | Not judged |
| 53 | Fixed | Ray Reconstruction was told the wrong material. It now takes bumps smaller than a pixel into account; the part for wet roads and car lacquer is switched off | Not judged; partly off |
| 26 | Fixed | Ray Reconstruction could lose its guide pictures when a mirror or a second view was drawn in the same frame | Not judged |
| 62 | Fixed | Ray Reconstruction dropping out for single frames | Not judged |
| 29 | Fixed | Black patches in glass, lost data for glass and water, flicker behind fences and leaves in reflections | Not judged |
| 54 | Fixed | 24 light and ray passes asked for more than Direct3D runs at once, and the rest got lost. They run in parts now | Not judged |
| 85 | Fixed | Trees and bushes stood in the water as flat, solid plates. Their leaves have gaps there again | Not judged |
| 86 | Fixed | Whole bushes and trees missing in reflections from some 60 m on, coming and going as one moves. All of them are in now | Not judged |
| 98 | Fixed | Whole glass faces of towers that turn light for single frames. LMB recorded the lighting in several parts at once; it is one part now (`LARP_LIGHTING_SPLIT=1` brings the parts back) | Measured on film |
| 96, 99 | Fixed | Glass and water lost their data for Ray Reconstruction in many frames. It is kept in textures of our own now | Measured |
| 101 | Fixed | White sheets over the road in reflections on glass. Wear and tyre marks counted there as solid and far too light; the rays now stop at paint and only seldom at wear | Measured on film, at one crossing by day and night |
| 55 | Fixed | Car paint far too bright for single frames | Not judged |
| 65 | Fixed | Glass that is black when seen from under water | Not judged |
| 3 | New | A limit for single, far too bright reflection pixels, with a slider in F10 (RR Firefly Clamp) | Not judged |

## Bounced light

| # | Kind | What changed | State |
|---|---|---|---|
| 78 | New | How long bounced light is remembered can be set freely. It stands between LMB's short memory, which boils on fine things, and the game's long one, which leaves trails behind people | Not judged |
| 60 | Fixed | Bounced light that boils on leaves and in the shade, by the game's full memory. Replaced by the middle value of step 78 because of the trails | Off |
| 61 | Better | A steadier version of the same light. Suspected of trails behind people | Off |
| 4 | Fixed | The light probes of the Ultra level of global illumination | Not judged |
| 102 | New | Two levels above High: Higher, with a light probe every 16 pixels, and Ultra, every 8 (High: 32). The programs that send the probes' rays run in as many parts as they need, or the bottom of the picture would keep old light | Tested on the card, not in the game |

## Textures

| # | Kind | What changed | State |
|---|---|---|---|
| 74 | Fixed | Buildings and roads that stay coarse until one is close or zooms in. Everything within 300 m asks for its textures now. Replaces steps 67 and 72, which only did part of it | Confirmed for near buildings |
| 70 | Fixed | A crash after two minutes, caused by our steps 67 to 69: the game's room for texture requests ran out. There is far more room now, and a brake before it is used up | Confirmed |
| 58 | Fixed | Far textures became coarse too early, because the game went by the size it draws at and not the one it shows | Not judged |
| 59 | Fixed | Textures popping in: they were read at low disk priority, up to 20 times slower beside other reads | Not judged |
| 68 | Fixed | Walls and signs that pulse. The game dropped a texture half a second after it was last asked for; now it is ten seconds | Not judged |
| 69 | Better | The game could use only 42 % of its own texture memory. Now it is two thirds | Not judged |
| 77 | Better | Every texture level reaches two and a half times as far. Meant for tall buildings at 150 to 200 m that were blocky | Not judged |
| 64 | Fixed | Volume textures loaded from a coarser level kept the wrong depth | Not judged |

Steps 58, 67, 68, 74 and 77 give way by themselves while memory is short.

## Trees, buildings and objects

| # | Kind | What changed | State |
|---|---|---|---|
| 76 | Better | Trees are full models two and a half times as far out before a flat picture takes their place. At one spot that was 268 full trees instead of 138. For most trees it did not hold until step 105 | Measured |
| 105 | Fixed | Trees that vanish and come back while driving, and trees that did not keep to the longer distance of step 76. As it puts the map together, the game wrote its own distance over ours. In 35 seconds of driving, groups of trees went to or from nothing 1,044 times while their flat pictures were held back | Confirmed in play; measured: none in two samples of 30 seconds, 694 in one before |
| 73 | Fixed | `tree_quality` works on all 801 kinds of trees and plants (403 before). High moves their detail twice as far out, Ultra four times | Measured for large trees |
| 106 | Better | Small trees and bushes changed their models 15 to 45 m in front of the player, for step 91 held them back. Three sizes now, each with a setting: trees 4 times as far, small trees 4, bushes 2.5. And a model that has nothing to draw in a pass is no longer replaced by a coarser one | Measured: at 20 to 40 m small plants are in full detail in 88 % of readings, 27 % before. Some trees still change close by |
| 75 | Better | Real buildings stand twice as far out before a plain version takes their place. It did not help the blocky tower it was made for | Measured |
| 17 | Fixed | Hair and parts of the world vanishing for a frame in full scenes | Not judged |
| 8 | Fixed | Objects vanishing for single frames, and a jump in brightness when the phone comes up | Not judged |
| 32 | Fixed | Far trees and plants missing for a frame | Not judged |

## People

| # | Kind | What changed | State |
|---|---|---|---|
| 28 | Fixed | Hair that flashes in another colour for a moment | Confirmed: none seen since |
| 79 | Fixed | Skin and clothes with the pattern of something else, in crowded places. See Stability and speed | Confirmed by day; a full night is still to be seen |

## HDR and picture

| # | Kind | What changed | State |
|---|---|---|---|
| 14 | New | Musa Haji's RenoDX mod for the game, in place of LMB's own tone mappers. Its settings are in F10, in the launcher and in `lmb.toml`. The game's own HDR stays available | Not judged |
| 27 | Better | A newer version of it: better default saturation, no black blocks from a single broken pixel, and film footage and filters that look right in HDR | Not judged |
| 34 | Fixed | Vignette off really takes the dark screen edges out | Not judged |
| 82 | New | Film grain, RenoDX's own by ShortFuse, which Musa's mod leaves out: a slider in the launcher and in F10, 0 to 100, off at first. The same formula as the ReShade effect, but not on the HUD, and without ReShade | Tested on the graphics card, not seen in play |
| 80 | Fixed | The RenoDX slider for UI brightness did nothing where the game shows its HUD as a picture of its own (Series S settings), and never moved the F10 menu. A value written without quotation marks in `lmb.toml` was ignored. All 21 sliders of the mod were checked against Musa's code: ranges, defaults and the shaders that use them are right | Checked in the code, not seen in play |
| 30 | New | Frame generation should get the picture without the HUD in HDR too. By the log it does not work in play yet | Does not work yet |

## Sound

| # | Kind | What changed | State |
|---|---|---|---|
| 43 | New | With DTS Headphone:X, Dolby Atmos or Windows Sonic on, the game mixes for sixteen speakers all around, above and below. Before, it was stereo only | Confirmed |
| 45 | Fixed | Volumes that fit those speakers. Without this, sounds in front were up to 4.5 dB too loud | Confirmed |
| 47 | New | Evens out the thin bass and sharp treble of DTS Headphone:X. Has to be switched on (`LARP_SOUND_TONE = "dtsx"`) | Settled by ear; the effect behind DTS is not measured |

## Settings and menu

| # | Kind | What changed | State |
|---|---|---|---|
| 81 | New | The build is called LMB Smoove, in the launcher and in F10. The launcher has its own look, icon and side menu, with pages by what a setting does | Looked at in pictures of every page |
| 81 | New | Every setting says what it does and what it costs. Warning labels only where a wrong value does harm. The engine settings are no longer hidden, and the 15 that nothing in the game reads are gone, from F10 too (found by Fidelity) | As above |
| 81 | New | 26 settings for what this build adds, among them full trees, tree and plant detail, buildings, textures, shadow rays, small lights, bounced light and sound. They were switches in a text file before. And the RenoDX sliders in the launcher | The same switches reach the engine as before |
| 81 | New | Presets: *It's Over (High End PC)* is the build's own settings. *PS5 Pro* follows the console's settings as they were read out of the game's files, with its ray-traced shadows at its own ray counts. *PS5 Pro Lite* has large, repaired shadow maps instead | Not played yet |
| 81 | Better | LMB's own XeSS frame generation is gone. The launcher says when OptiScaler puts Intel's XeFG in the place of DLSS, and how to go back | Reads OptiScaler's file |
| 83 | Better | The launcher looks for updates of LMB Smoove only, in its own repository, and never at the original LMB, whose update would replace this build | Tested |
| 9 | New | 58 of the 76 engine settings change without a restart | Not judged |
| 26 | Fixed | The Graphics tab was missing in F10 while the game's pause menu was open | Not judged |
| 15 | New | A ReShade add-on with tabs for all game settings and for RenoDX. F10 also opens faster (1 ms instead of 11 to read the settings) | Not judged; the add-on has to be built from the source |
| 16 | New | The engine can load ReShade itself, which costs fewer frames | Only used where ReShade is installed |

## Stability and speed

| # | Kind | What changed | State |
|---|---|---|---|
| 79 | Fixed | Drops to 4 to 20 frames in crowded places, such as the strip club. The game's room for material settings (18 MB) was full, and it searched all of it again and again. Now it is 64 MB, and running full does no more damage. In a close-up 19.5 MB were in use, at a steady 34 frames | Confirmed by day; a full night is still to be seen |
| 33 | Fixed | Explosions that could hang the graphics card, saves lost while another program reads the file, and three known crashes | Not judged |
| 103 | Fixed | Without a frame-rate limit the game's scripts were told 1,000 frames a second; 60 now. A limit that is set is told as it is | Tested, which scripts ask is not known |
| 104 | Better | Raw reflections ask Windows about the game's memory once for each stretch, not before every read | Tested, the gain is not measured |
| 63 | Better | Less work for the processor: data still in use is no longer thrown away and made again | Not judged |
| 31 | Better | Frame generation no longer holds up the game's next frame. The price: two or three frames a minute reach the screen late | In use, a known trade |

## In the build, but not used

- **13, 22, 23, 24:** our own waits in place of NVIDIA's Reflex wait. They made stutter worse and only run if a setting asks for them.

## Tried and taken out again

| # | What | Why |
|---|---|---|
| 19, 21 | Hair shadows from the lamps' shadow maps | Did not stop the hair flashing. Step 28 did |
| 37 to 42 | Six changes at once: disk priority, reflection lighting, room for rebuilt objects, a shorter log, fewer sun rays, held glass textures | No more frames, and a stutter came at the same time |
| 44, 46 | People drawn with the finest loaded model | Nothing to see |
| 48, 49 | Higher priority for the queue of frame generation | No effect |

## Known and still open

- Now and then a tree that changes to its finest model only a few metres away. The cause is not known.
- A mirror whose picture flashes, and stutters while one walks.
- Trails behind people, and construction mesh that boils: step 78 is meant to settle both.
- White parts of clouds that vanish when the camera turns.
- Wear and tyre marks on roads are faint in reflections on glass (step 101).
- A ladder's sun shadow that is whole only from close by.
- Undersides of balconies that pulse at night, and a power cable that pulsed for a while.
- A single freeze of about 0.4 seconds now and then while driving at night; seen twice, cause unknown.
- A lamp that shines through a head.
- People who lose detail close by.
- The man at the desk in the club's studio, who looks unlit.
- Skin scattering: the game's own pass has known flaws. We have not changed anything there yet.
- Now and then a frame that is shown late (step 31).

## Settings that belong to this build

Since step 81 they are in the program: choose the preset **It's Over (High End PC)** in the launcher. What a preset leaves alone, because it is a matter of taste or of the PC, has to be set by hand:

| Setting | Where | What for |
|---|---|---|
| Tone mapper PhotopicDRT, HUD and menu brightness, peak brightness | Display & HDR | RenoDX |
| Screen vignette off | Effects | No dark edges |
| DTS Headphone:X tone on | Game & sound | Step 47, only for DTS |
| Film grain | Display & HDR | 50 is the usual strength |
| Load ReShade off | Game & sound | Only if ReShade is there and OptiScaler loads it |

## By date

| Date | Steps | In short |
|---|---|---|
| 23 December 2026 | 1 to 13 | Night lights, shadow edges, hair shadows, live settings |
| 24 December 2026 | 14 to 24 | RenoDX, ReShade, blinking lamps, lights without shadows |
| 25 December 2026 | 25 to 47 | Vehicle lights, hair flashing, glass, stability, 3D sound |
| 26 December 2026 | 48 to 50 | Shadows and reflections reach farther |
| 27 December 2026 | 51 to 79 | Fence shadows, reflections, textures, trees, the strip club |
| 28 December 2026 | 80 to 84 | Shadows for lights from 2.5 m reach, UI brightness, LMB Smoove with its launcher, film grain, updates of its own (1.0.0) |
| 28 December 2026 | 85 to 95 | Trees and bushes in the water, strip lights on boats and cars, room for plants and objects, textures at the right level, houses with strings of lights, RCAS (1.0.1) |
| 29 December 2026 | 96 to 101 | Glass towers and rooms that flash, white roads in reflections, data of glass and water (1.0.2) |
| 30 December 2026 | 102 to 106 | Trees that vanish while driving, detail of small trees and bushes, two more levels of bounced light, the frame rate scripts hear, less work for raw reflections (1.0.3) |
| 31 December 2026 | 110 | The squares on the sea (1.0.4). 107 to 109 were tried and taken out again |

Step 10 is documentation only.

## Where it comes from

Much of this was found or written by others and brought together here. LMB itself is the base. `CREDITS.md` in the source has the full list with licences.

| Source | Steps |
|---|---|
| crsN, Nightlight Fix | 1 |
| lmb-sun-shadow-fix | 2, 3, 12 |
| Fidelity and Fidelity on Hustler | 4, 6, 51, 56, 66; the two levels of 102; the reflection program that 101 changes; the way for 8, 57 and 65; in 81 the settings nothing reads, and the model for the launcher's layout |
| Beer 0.15.5 and 0.15.6 | 104; in 81 some measured costs |
| Coroq, by way of Suspect 3.2.0 | 103 |
| PengVIn | 8 |
| Musa Haji, RenoDX and his LMB build | 14, 26, 27 |
| Suspect 2.2.1 | 53, parts of 29, 33 and 58; the way for 28 to 33 |
| VODKA | 28, part of 33 |
| Bionov, ZakME | 29 |
| Kelvaroq, larp-frontier | 30, part of 33 |
| Amelo32 | 31 |
| Legend (FiXaFAiL) | the light probes in 4 |
| manupa14 | 32 |
| Beer 0.15.5 | 52, 54, 55, 59 to 64 |
| Whiskey, Coroq | 57, 65 |
| LarpSandwich Native | 75, 76, 105, part of 79 |
| Ours | 5, 7, 9, 11, 15 to 18, 20, 25, 34 to 36, 43, 45, 47, 50, 58, 67 to 74, 77, 78, most of 79 |
