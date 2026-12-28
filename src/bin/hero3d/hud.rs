//! Hand-Painted Matte-Gouache Storybook HUD & Illustrated Fast-Travel Valley Map:
//! - Dynamic dry-brush ink element bar
//! - Frameless screen top-center hand-painted timed-trial countdown gauge (dewdrop rings / ice slalom)
//! - Frameless screen top-right hand-painted watercolor water-droplet counter (`x/15`, hidden at 0,
//!   zero background box, zero `DrawText`, hand-brushed calligraphy digits & glowing watercolor orbs)
//! - Hand-painted organic storybook cloud speech bubbles (`💧`) above nearby unbloomed Burr-Buds
//! - Key prompts (`prompts.rs`): a row of paper key caps at the bottom right and a paper slip above
//!   whatever Hero can use, each key with a pictogram of what it does
//! - Hand-painted sumi-ink stone seal while paused
//! - Hand-painted deckled parchment botanical valley map for Stone Lantern fast travel, with a mark where Hero is
//! - The painted clouds of that map, which close over the whole picture while the view leaps (`crossing.rs`)
use super::{
    assets::Pictures,
    atlas::{world_to_map_uv, MAP_LANTERN_UV},
    encounters::{EAST_SLALOM_DURATION, WEST_RINGS_DURATION},
    garden::rgb,
    gpu::{flush, Material, Mesh, Triangles},
    scene::LANTERN_COUNT,
    sim::{Form, Hero, FORMS, SCALE},
    prompts::{self, Prompts},
    story::{InteractivePrompt, Story, MAP_FOG_H, MAP_FOG_LEN, MAP_FOG_W},
    world_spec::{SPRITE_GOAL, SPRITE_TOTAL},
};
use raylib_sys::{self as rl, Camera3D, Color, Rectangle, Texture2D, Vector2 as P, Vector3 as V};
use std::cell::Cell;
use std::f32::consts::{PI, TAU};

const MAP_FOG_VS: &str = r#"
in vec3 vertexPosition;
in vec2 vertexTexCoord;
uniform vec4 uRect; // x0, y0 (left, top NDC), x1, y1 (right, bottom NDC)
uniform vec4 uTime; // x = elapsed seconds
out vec2 vUv;
out vec4 vDrift;    // places in two gently parallax-drifting layers of hand-painted antique parchment mist clouds
void main() {
    vUv = vertexTexCoord;
    vDrift = vUv.xyxy * vec4(2.45, 1.48, 3.75, 2.30) + vec4(0.0, 0.0, 0.41, 0.63) + uTime.x * vec4(0.0085, -0.0032, -0.0055, -0.0024);
    float nx = mix(uRect.x, uRect.z, vertexPosition.x);
    float ny = mix(uRect.y, uRect.w, vertexPosition.y);
    gl_Position = vec4(nx, ny, 0.0, 1.0);
}
"#;

pub const MAP_FOG_FS: &str = r#"
in vec2 vUv;
in vec4 vDrift;
uniform sampler2D uMapTex;    // Illustrated deckled parchment map (RGBA)
uniform sampler2D uFogClouds; // Seamless hand-painted swirling parchment mist clouds (RGB)
uniform sampler2D uFogMask;   // Live 32x18 exploration visibility mask (R: 0=fog, 1=revealed)
out vec4 finalColor;

void main() {
    vec4 mapCol = texture(uMapTex, vUv);
    if (mapCol.a <= 0.01) {
        discard;
    }

    vec3 cloudA = texture(uFogClouds, vDrift.xy).rgb;
    vec3 cloudB = texture(uFogClouds, vDrift.zw).rgb;
    vec3 cloudCol = mix(cloudA, cloudB, 0.28);

    // Organic cloud-billow edge perturbation so fog parts along curling hand-drawn cloud contours (zero geometric circles!)
    float puff = smoothstep(0.60, 0.90, dot(cloudA, vec3(0.30, 0.50, 0.20)));
    float puff2 = smoothstep(0.55, 0.88, dot(cloudB, vec3(0.30, 0.50, 0.20)));
    float cloudNoise = puff * 0.68 + puff2 * 0.32;

    float rawVis = texture(uFogMask, vUv).r;
    // Keep the outer deckled parchment paper frame (~4.5% rim) naturally blended into warm aged paper
    vec2 edgeDist = min(vUv, 1.0 - vUv);
    float innerMap = smoothstep(0.025, 0.068, min(edgeDist.x * 1.45, edgeDist.y));

    float organicVis = smoothstep(0.20, 0.82, rawVis + (cloudNoise - 0.50) * 0.34);
    float fogAmt = (1.0 - organicVis) * innerMap;

    // Soft warm sunlit clearing rim where mist parts over newly discovered lands
    float rim = smoothstep(0.06, 0.44, fogAmt) * (1.0 - smoothstep(0.44, 0.92, fogAmt));
    vec3 mistEdge = vec3(0.97, 0.93, 0.82) * rim * 0.18;
    vec3 veiledCloud = cloudCol * vec3(0.95, 0.94, 0.90);
    vec3 finalRgb = mix(mapCol.rgb, veiledCloud, fogAmt * 0.97) + mistEdge;

    finalColor = vec4(finalRgb, mapCol.a);
}
"#;

const CLOUDS_VS: &str = r#"
in vec3 vertexPosition;
in vec2 vertexTexCoord;
uniform vec4 uSky; // how far the clouds have closed, width of the picture by its height, elapsed seconds
out vec2 vFrom;    // from the middle of the picture, in its height
out vec4 vDrift;   // places in two layers of clouds, which drift past each other
void main() {
    vFrom = (vertexTexCoord - 0.5) * vec2(uSky.y, 1.0);
    vec2 at = vertexTexCoord * vec2(uSky.y, 1.0);
    // While they close the clouds draw together towards the middle.
    vec2 drawn = vFrom * (1.0 - uSky.x) * 0.16;
    vDrift = vec4((at - drawn) * 1.22 + uSky.z * vec2(0.012, -0.004), (at - drawn * 1.8) * 0.83 + vec2(0.37, 0.61) - uSky.z * vec2(0.009, 0.003));
    gl_Position = vec4(vertexPosition.xy * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
}
"#;

/// The clouds come in from the rim, billow by billow. Hero in the middle goes last and comes back first.
pub const CLOUDS_FS: &str = r#"
in vec2 vFrom;
in vec4 vDrift;
uniform sampler2D uFogClouds;
uniform vec4 uSky;
out vec4 finalColor;
void main() {
    vec3 near = texture(uFogClouds, vDrift.xy).rgb;
    vec3 far = texture(uFogClouds, vDrift.zw).rgb;
    float billow = dot(near * 0.62 + far * 0.38, vec3(0.30, 0.50, 0.20));
    float grown = length(vFrom) * 0.95 + billow * 1.25 + uSky.x * 2.55 - 2.45;
    float cloud = max(smoothstep(0.0, 0.24, grown), step(1.0, uSky.x));
    // Thin where they begin
    finalColor = vec4(mix(near, far, 0.24) * vec3(1.0, 0.99, 0.955) + (1.0 - cloud) * 0.06, cloud);
}
"#;

fn build_unit_quad() -> Mesh {
    let mut quad = Triangles::default();
    for [u, v] in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
        quad.vertex(V::new(u, v, 0.0), Color::WHITE, [u, v]);
    }
    quad.upload()
}

fn create_fog_mask_texture() -> Texture2D {
    let mut zeros = vec![0u8; MAP_FOG_LEN * 4];
    unsafe {
        let tex = rl::LoadTextureFromImage(rl::Image {
            width: MAP_FOG_W as i32,
            height: MAP_FOG_H as i32,
            mipmaps: 1,
            data: zeros.as_mut_ptr().cast(),
            format: rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
        });
        if tex.id > 0 {
            rl::SetTextureFilter(tex, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            rl::SetTextureWrap(tex, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
        }
        tex
    }
}

pub struct HudAssets {
    pub map_scroll: Texture2D,
    pub fog_clouds: Texture2D,
    pub fog_mask: Texture2D,
    mat_map_fog: Material,
    mat_clouds: Material,
    map_quad: Mesh,
    uploaded_fog_version: Cell<u64>,
    pub droplet: Texture2D,
    pub droplet_gold: Texture2D,
    pub droplet_empty: Texture2D,
    pub bud_bubble: Texture2D,
    pub lantern_lit: Texture2D,
    pub lantern_unlit: Texture2D,
    pub lantern_hub: Texture2D,
    pub cursor_ring: Texture2D,
    pub keys: Texture2D,
    pub pause_seal: Texture2D,
    pub pause_menu: Texture2D,
    pub settings_ui: Texture2D,
    pub digits: [Texture2D; 10],
    pub digit_slash: Texture2D,
    pub flying_orb: Texture2D,
}

/// Incremental main-thread builder for `HudAssets`: uploads UI textures within a frame budget
/// and compiles at most 1 HUD shader per frame so the loading Hero never stutters.
pub struct HudBuilder {
    art: Pictures,
    digits: [Option<Texture2D>; 10],
    pics: [Option<Texture2D>; 16],
    next_tex: usize,
    mat_map_fog: Option<Material>,
    mat_clouds: Option<Material>,
}

impl HudBuilder {
    const PIC_FLAGS: [(bool, bool); 16] = [
        (false, false), // map_scroll
        (true, false),  // fog_clouds
        (false, false), // droplet
        (false, false), // droplet_gold
        (false, false), // droplet_empty
        (false, false), // bud_bubble
        (false, false), // lantern_lit
        (false, false), // lantern_unlit
        (false, false), // lantern_hub
        (false, false), // cursor_ring
        (false, true),  // keys
        (false, false), // pause_seal
        (false, true),  // pause_menu
        (false, true),  // settings_ui
        (false, false), // digit_slash
        (false, false), // flying_orb
    ];

    pub fn new(art: Pictures) -> Self {
        Self {
            art,
            digits: [None; 10],
            pics: [None; 16],
            next_tex: 0,
            mat_map_fog: None,
            mat_clouds: None,
        }
    }

    pub fn step(mut self, budget_ms: f32) -> Result<HudAssets, Self> {
        let start = std::time::Instant::now();
        let over = || start.elapsed().as_secs_f32() * 1000.0 >= budget_ms;
        if self.next_tex < 26 {
            let mut uploaded = 0usize;
            while self.next_tex < 26 {
                let idx = self.next_tex;
                if idx < 10 {
                    self.digits[idx] = Some(self.art.texture(HudAssets::DIGITS[idx], false, false));
                } else {
                    let p = idx - 10;
                    let (rep, mips) = Self::PIC_FLAGS[p];
                    self.pics[p] = Some(self.art.texture(HudAssets::PICTURES[p], rep, mips));
                }
                self.next_tex += 1;
                uploaded += 1;
                crate::gpu::begin();
                let cap = if crate::quality::lite() { 2 } else { 6 };
                if uploaded >= cap || over() {
                    break;
                }
            }
            return Err(self);
        }
        if self.mat_map_fog.is_none() {
            self.mat_map_fog = Some(Material::new(MAP_FOG_VS, MAP_FOG_FS));
            crate::gpu::begin();
            return Err(self);
        }
        if self.mat_clouds.is_none() {
            self.mat_clouds = Some(Material::new(CLOUDS_VS, CLOUDS_FS));
            crate::gpu::begin();
            return Err(self);
        }
        let digits = self.digits.map(|t| t.unwrap());
        let [
            map_scroll,
            fog_clouds,
            droplet,
            droplet_gold,
            droplet_empty,
            bud_bubble,
            lantern_lit,
            lantern_unlit,
            lantern_hub,
            cursor_ring,
            keys,
            pause_seal,
            pause_menu,
            settings_ui,
            digit_slash,
            flying_orb,
        ] = self.pics.map(|t| t.unwrap());
        Ok(HudAssets {
            map_scroll,
            fog_clouds,
            fog_mask: create_fog_mask_texture(),
            mat_map_fog: self.mat_map_fog.take().unwrap(),
            mat_clouds: self.mat_clouds.take().unwrap(),
            map_quad: build_unit_quad(),
            uploaded_fog_version: Cell::new(0),
            droplet,
            droplet_gold,
            droplet_empty,
            bud_bubble,
            lantern_lit,
            lantern_unlit,
            lantern_hub,
            cursor_ring,
            keys,
            pause_seal,
            pause_menu,
            settings_ui,
            digits,
            digit_slash,
            flying_orb,
        })
    }
}

impl HudAssets {
    const DIGITS: [&'static str; 10] = [
        "ui/digit_0.png", "ui/digit_1.png", "ui/digit_2.png", "ui/digit_3.png", "ui/digit_4.png",
        "ui/digit_5.png", "ui/digit_6.png", "ui/digit_7.png", "ui/digit_8.png", "ui/digit_9.png",
    ];
    const PICTURES: [&'static str; 16] = [
        "ui/ch1_fast_travel_map.png",
        "ui/map_fog_clouds.png",
        "ui/hud_droplet.png",
        "ui/hud_droplet_gold.png",
        "ui/hud_droplet_empty.png",
        "ui/bud_speech_bubble.png",
        "ui/map_lantern_lit.png",
        "ui/map_lantern_unlit.png",
        "ui/map_lantern_hub.png",
        "ui/map_cursor_ring.png",
        "ui/hud_keys.png",
        "ui/hud_pause_seal.png",
        "ui/pause_menu.png",
        "ui/settings_ui.png",
        "ui/digit_slash.png",
        "ui/hud_flying_orb.png",
    ];

    /// Pure-CPU PNG decode safe to run on a background thread.
    pub fn decode() -> Pictures {
        Pictures::read(&[&Self::DIGITS[..], &Self::PICTURES].concat())
    }

    pub fn begin_build(art: Pictures) -> HudBuilder {
        HudBuilder::new(art)
    }

    pub fn from_pictures(art: Pictures) -> Self {
        let mut builder = Self::begin_build(art);
        loop {
            match builder.step(10_000.0) {
                Ok(h) => return h,
                Err(next) => builder = next,
            }
        }
    }

    pub fn load() -> Self {
        Self::from_pictures(Self::decode())
    }
}

impl Drop for HudAssets {
    fn drop(&mut self) {
        let unload = |t: Texture2D| {
            if t.id > 0 {
                unsafe { rl::UnloadTexture(t) };
            }
        };
        unload(self.map_scroll);
        unload(self.fog_clouds);
        unload(self.fog_mask);
        unload(self.droplet);
        unload(self.droplet_gold);
        unload(self.droplet_empty);
        unload(self.bud_bubble);
        unload(self.lantern_lit);
        unload(self.lantern_unlit);
        unload(self.lantern_hub);
        unload(self.cursor_ring);
        unload(self.keys);
        unload(self.pause_seal);
        unload(self.pause_menu);
        unload(self.settings_ui);
        for d in self.digits {
            unload(d);
        }
        unload(self.digit_slash);
        unload(self.flying_orb);
    }
}

fn draw_tex_centered(tex: Texture2D, center: P, w: f32, h: f32, rot_deg: f32, tint: Color) {
    if tex.id == 0 || w <= 0.2 || h <= 0.2 || tint.a == 0 {
        return;
    }
    let src = Rectangle {
        x: 0.0,
        y: 0.0,
        width: tex.width as f32,
        height: tex.height as f32,
    };
    let dst = Rectangle {
        x: center.x,
        y: center.y,
        width: w,
        height: h,
    };
    unsafe {
        rl::DrawTexturePro(tex, src, dst, P::new(w * 0.5, h * 0.5), rot_deg, tint);
    }
}

fn circle(center: P, radius: f32, c: Color) {
    unsafe {
        rl::DrawCircleV(center, radius, c);
    }
}
fn line(a: P, b: P, r: f32, c: Color) {
    unsafe {
        rl::DrawLineEx(a, b, r, c);
    }
}
fn tri(a: P, b: P, c: P, color: Color) {
    let (b, c) = if (b - a).cross(c - a) > 0. { (c, b) } else { (b, c) };
    unsafe {
        rl::DrawTriangle(a, b, c, color);
    }
}
fn diamond(p: P, r: f32, c: Color) {
    let x = P::new(r, 0.);
    let y = P::new(0., r);
    tri(p - x, p - y, p + x, c);
    tri(p - x, p + y, p + x, c);
}

fn glyph(p: P, size: f32, form: Form, c: Color) {
    if size < 0.5 {
        return;
    }
    let at = |x, y| p + P::new(x, y) * size;
    let ink = rgb(0x172433);
    match form {
        Form::Ink => {
            circle(at(0.1, -0.05), size * 0.79, c);
            tri(at(-0.95, 0.82), at(-0.68, -0.11), at(0.2, 0.72), c);
            circle(at(-1.01, 1.), size * 0.105, c);
            for x in [-0.10, 0.37] {
                line(at(x, -0.22), at(x, -0.01), 0.187 * size, ink);
                for y in [-0.22, -0.01] {
                    circle(at(x, y), 0.094 * size, ink);
                }
            }
        }
        Form::Water => {
            circle(at(0., 0.22), size * 0.71, c);
            tri(at(0., -1.08), at(-0.63, -0.1), at(0.63, -0.1), c);
            circle(at(0.10, 0.37), size * 0.38, ink);
            circle(at(0., 0.19), size * 0.425, c);
        }
        Form::Wind => {
            for (x, y, s) in [(0.24, -0.46, 1.), (-0.16, 0.49, -1.)] {
                let curve = |u: f32| {
                    let (sin, cos) = (u * TAU * 0.91).sin_cos();
                    let r = 0.46 - 0.29 * u;
                    at((x + r * sin) * s, y + s * r * cos)
                };
                line(at(-s * 0.94, y + s * 0.46), curve(0.), size * 0.168, c);
                for i in 0..26 {
                    let u = i as f32 / 26.;
                    line(curve(u), curve(u + 1. / 26.), size * (0.216 - 0.145 * u), c);
                }
            }
        }
        Form::Fire => {
            circle(at(0., 0.18), size * 0.78, c);
            tri(at(-0.08, -1.18), at(-0.61, -0.15), at(0.53, 0.03), c);
            tri(at(0.67, -0.62), at(-0.11, 0.08), at(0.77, 0.22), c);
            tri(at(-0.79, -0.48), at(-0.76, 0.32), at(-0.20, 0.05), c);
            circle(at(0., 0.57), size * 0.34, ink);
            tri(at(-0.1, -0.14), at(-0.32, 0.53), at(0.32, 0.58), ink);
        }
        Form::Earth => {
            tri(at(-1.09, 0.69), at(-0.15, -0.92), at(0.76, 0.69), c);
            tri(at(-0.26, 0.69), at(0.56, -0.49), at(1.12, 0.69), c);
            tri(at(-0.41, 0.70), at(0.10, -0.14), at(0.03, 0.70), ink);
            line(at(-0.88, 0.89), at(0.85, 0.89), 0.09 * size, c);
        }
    }
}

/// Dry-brush ink band scaled smoothly by `span` (1.0 = short Origin-only brush -> 5.0 = full band).
fn brush(span: f32) {
    let ink = rgb(0x14202c);
    let right_end = 99. + (span.clamp(1.0, 5.0) - 1.0) * 49.;
    let bristle_start = (right_end - 44.).max(44.);
    for i in -26..=26 {
        let y = i as f32;
        let jitter = (y * 34.32).cos() + (y * 5.64).sin();
        let a = P::new(28. + 1.7 * jitter, 56. + y);
        let b = P::new(right_end - 0.058 * y * y + jitter * 8.2, 53. + y * 0.77);
        let alpha = if y.abs() < 22. { 0.91 } else { 0.4 + jitter * 0.18 };
        line(a, b, 1.45, ink.alpha(alpha));
    }
    for i in 0..13 {
        let t = i as f32;
        let y = 34. + t * 3.31;
        line(
            P::new(bristle_start, y),
            P::new(right_end + 8. + 12. * (t * 4.).sin(), y + 1.4),
            0.78,
            ink.alpha(0.72),
        );
    }
}

/// Elastic pop scale (0 -> 1.24 -> 1.0) for newly unlocked skill reveal!
fn unlock_pop(u: f32) -> f32 {
    let t = u.clamp(0., 1.);
    if t < 0.62 {
        let s = t / 0.62;
        1.24 * (1. - (1. - s).powi(3))
    } else {
        let s = (t - 0.62) / 0.38;
        1.24 - 0.24 * (s * s * (3. - 2. * s))
    }
}

/// Key prompts grow a little on the few lines of a handheld, so that their letters stay readable.
fn prompt_size(lines: f32) -> f32 {
    (900.0 / lines).clamp(1.0, 1.22)
}

pub fn draw(
    hero: &Hero,
    story: &Story,
    assets: &HudAssets,
    prompts: &Prompts,
    pause_menu: &crate::welcome::PauseMenu,
    bgm_enabled: bool,
    bgm_volume: f32,
    cam: Camera3D,
    w: f32,
    h: f32,
    dpi_scale: f32,
) {
    // Let the illustrated botanical parchment map own the full viewport cleanly while open!
    if story.fast_travel_open {
        return;
    }
    let scale = (h / 720.).min(w / 765.).max(0.46);
    let gold = rgb(0xffdc93);
    let ivory = rgb(0xfffae4);
    let ink = rgb(0x14202c);
    unsafe {
        rl::BeginMode2D(rl::Camera2D {
            zoom: scale,
            ..Default::default()
        });
    }
    if hero.paused {
        pause_menu.draw_overlay(
            assets.pause_seal,
            assets.pause_menu,
            assets.settings_ui,
            bgm_enabled,
            bgm_volume,
            w / scale,
            h / scale,
        );
        pause_menu.draw_white_fade(w / scale, h / scale);
        unsafe {
            rl::EndMode2D();
        }
        return;
    }
    let span = hero.hud_brush_span.clamp(1.0, 5.0);
    brush(span);

    let unlocked = hero.unlocked_forms.clamp(1, 5);
    let unlock_t = hero.hud_unlock_timer;
    let colors = [ivory, rgb(0x79deff), rgb(0x98ebc7), rgb(0xff7756), rgb(0xf4bc6d)];

    for (i, form) in FORMS.into_iter().enumerate().take(unlocked) {
        let is_newest = i + 1 == unlocked && unlock_t > 0. && unlock_t < 0.78;
        let reveal_u = if is_newest {
            ((unlock_t - 0.24) / 0.44).clamp(0., 1.)
        } else {
            1.0
        };
        let p = P::new(54. + i as f32 * 49., 55.);

        if i > 0 {
            let sep_a = if is_newest {
                ((unlock_t - 0.10) / 0.22).clamp(0., 1.)
            } else {
                1.0
            };
            if sep_a > 0.02 {
                diamond(p - P::new(24.5, 0.), 1.75, gold.alpha(sep_a));
            }
        }

        if is_newest && reveal_u > 0. && reveal_u < 1. {
            let rip_s = 32. + reveal_u * 48.;
            let rip_a = ((1. - reveal_u) * 215.0) as u8;
            draw_tex_centered(assets.cursor_ring, p, rip_s, rip_s, reveal_u * 45.0, Color::new(255, 226, 156, rip_a));
        }

        let active = hero.form == form;
        if active {
            let radius = 28.5 + hero.turn * 4.;
            circle(p, radius + 2., ink);
            draw_tex_centered(assets.cursor_ring, p, radius * 2.18, radius * 2.18, hero.time * 8.0, Color::WHITE);
            diamond(p - P::new(0., radius), 3.2, ivory);
        }

        let pop = if is_newest { unlock_pop(reveal_u) } else { 1.0 };
        let base_sz = if active { 16.5 } else { 12.8 };
        if form == Form::Water && assets.droplet.id > 0 {
            let ds = base_sz * 2.25 * pop;
            draw_tex_centered(assets.droplet, p, ds, ds, 0.0, Color::new(255, 255, 255, (reveal_u.min(1.) * 255.0) as u8));
        } else {
            glyph(p, base_sz * pop, form, colors[i].alpha(reveal_u.min(1.)));
        }
    }

    if hero.wind_ring_alpha > 0.01 || hero.stamina_ring_alpha > 0.01 {
        draw_stamina_ring(hero, cam, w / scale, h / scale, dpi_scale / scale);
    }
    draw_bud_droplet_bubbles(hero, story, assets, cam, w / scale, h / scale, dpi_scale / scale);
    if story.prompt.alpha > 0.01 {
        draw_interact_prompt(story.prompt, assets, prompts, prompt_size(h), cam, w / scale, h / scale, dpi_scale / scale);
    }
    draw_top_center_countdown_hud(hero, story, assets, w / scale);
    draw_top_right_droplet_hud(hero, story, assets, cam, w / scale, h / scale, dpi_scale / scale);
    draw_top_right_mote_hud(hero, story, assets, w / scale);
    prompts.draw_row(assets.keys, w / scale, h / scale, prompt_size(h));
    unsafe {
        rl::EndMode2D();
    }
}

/// Screen top-center hand-painted matte-gouache countdown indicator triggered when Hero jumps
/// through Ring 0 (West 8-Ring Dewdrop Dash) or starts the East 6-Gate Ice Slalom.
/// Pure storybook brush stroke + watercolor bar + ring-jump pips + hand-brushed calligraphy digits (zero `DrawText`).
fn draw_top_center_countdown_hud(hero: &Hero, story: &Story, assets: &HudAssets, vw: f32) {
    let enc = &story.encounters;
    let raw_a = enc.hud_trial_alpha.clamp(0.0, 1.0);
    if raw_a <= 0.005 {
        return;
    }
    let is_west = enc.west_rings_active
        || enc.west_rings_fail_flash > 0.0
        || enc.west_rings_win_flash > 0.0
        || (!enc.east_slalom_active && enc.east_slalom_fail_flash <= 0.0 && enc.east_slalom_win_flash <= 0.0);
    let (active, timer, duration, passed, total, win_flash, fail_flash, pass_pulse) = if is_west {
        (
            enc.west_rings_active,
            enc.west_rings_timer,
            WEST_RINGS_DURATION,
            enc.west_rings_passed as usize,
            8usize,
            enc.west_rings_win_flash,
            enc.west_rings_fail_flash,
            enc.west_rings_pass_pulse,
        )
    } else {
        (
            enc.east_slalom_active,
            enc.east_slalom_timer,
            EAST_SLALOM_DURATION,
            enc.east_slalom_gates_passed as usize,
            6usize,
            enc.east_slalom_win_flash,
            enc.east_slalom_fail_flash,
            enc.east_slalom_pass_pulse,
        )
    };

    let a = raw_a * raw_a * (3.0 - 2.0 * raw_a);
    let shake = if fail_flash > 0.0 {
        (fail_flash * 38.0).sin() * fail_flash * 4.5
    } else {
        0.0
    };
    let cx = vw * 0.5 + shake;
    let cy = 44.0 - (1.0 - a) * 10.0;
    let ink = rgb(0x14202c);
    let gold = rgb(0xffdc93);
    let urgent = active && timer <= 5.0;
    let frac = if win_flash > 0.0 {
        1.0
    } else if fail_flash > 0.0 {
        0.0
    } else {
        (timer / duration).clamp(0.0, 1.0)
    };

    // 1. Tapered horizontal dry-brush sumi-ink backdrop centered at screen top
    let half_w = 124.0;
    for i in -19..=19 {
        let y = i as f32;
        let taper = 1.0 - (y / 21.0).powi(2) * 0.24;
        let jitter = (y * 23.7).cos() * 4.8 + (y * 7.1).sin() * 3.1;
        let x0 = cx - half_w * taper - jitter;
        let x1 = cx + half_w * taper + jitter * 0.85;
        let alpha = if y.abs() < 14.5 { 0.86 } else { (0.44 + 0.14 * (y * 9.0).sin()).max(0.12) };
        line(P::new(x0, cy + y), P::new(x1, cy + y * 0.92), 1.45, ink.alpha(alpha * a));
    }
    for i in 0..7 {
        let t = i as f32;
        let y = cy - 13.0 + t * 4.3;
        let reach = 14.0 + 7.0 * (t * 2.7).sin();
        line(P::new(cx - half_w + 18.0, y), P::new(cx - half_w - reach, y + 0.8), 0.85, ink.alpha(0.58 * a));
        line(P::new(cx + half_w - 18.0, y), P::new(cx + half_w + reach, y - 0.8), 0.85, ink.alpha(0.58 * a));
    }

    // 2. Left watercolor emblem: rotating golden calligraphy ring + crown/droplet icon
    let emblem = P::new(cx - 94.0, cy);
    let emblem_pop = 1.0 + pass_pulse * 0.18 + if win_flash > 0.0 { 0.12 } else { 0.0 };
    circle(emblem, 17.5 * emblem_pop, ink.alpha(0.92 * a));
    let ring_tint = if fail_flash > 0.0 {
        Color::new(238, 92, 86, (a * 255.0) as u8)
    } else if win_flash > 0.0 {
        Color::new(255, 232, 146, (a * 255.0) as u8)
    } else if urgent {
        let p = 0.5 + 0.5 * (hero.time * 10.0).sin();
        Color::new(255, (118.0 + 90.0 * p) as u8, 102, (a * 255.0) as u8)
    } else {
        Color::new(178, 244, 255, (a * 255.0) as u8)
    };
    draw_tex_centered(assets.cursor_ring, emblem, 39.0 * emblem_pop, 39.0 * emblem_pop, hero.time * 32.0, ring_tint);
    let icon_tex = if is_west { assets.droplet_gold } else { assets.droplet };
    draw_tex_centered(
        icon_tex,
        emblem,
        22.0 * emblem_pop,
        22.0 * emblem_pop,
        0.0,
        Color::new(255, 255, 255, (a * 255.0) as u8),
    );
    if win_flash > 0.0 {
        let u = (1.0 - win_flash / 0.95).clamp(0.0, 1.0);
        let rip = 34.0 + u * 48.0;
        let ra = ((1.0 - u).powi(2) * a * 230.0) as u8;
        draw_tex_centered(assets.cursor_ring, emblem, rip, rip, u * 60.0, Color::new(255, 226, 134, ra));
    }

    // 3. Center depleting watercolor countdown bar + ring/gate jump progress pips
    let bar_x0 = cx - 64.0;
    let bar_x1 = cx + 48.0;
    let bar_y = cy - 6.5;
    let bar_w = bar_x1 - bar_x0;
    circle(P::new(bar_x0, bar_y), 3.6, rgb(0x0b131b).alpha(0.92 * a));
    circle(P::new(bar_x1, bar_y), 3.6, rgb(0x0b131b).alpha(0.92 * a));
    line(P::new(bar_x0, bar_y), P::new(bar_x1, bar_y), 7.2, rgb(0x0b131b).alpha(0.92 * a));
    line(P::new(bar_x0, bar_y + 3.8), P::new(bar_x1, bar_y + 3.8), 0.9, gold.alpha(0.45 * a));

    let fill_col = if win_flash > 0.0 {
        rgb(0xffe79c)
    } else if fail_flash > 0.0 {
        rgb(0xe84c4c)
    } else if urgent {
        let p = 0.5 + 0.5 * (hero.time * 12.0).sin();
        rgb(0xff5e4d).lerp(rgb(0xff9f68), p)
    } else if frac < 0.45 {
        rgb(0xffd272)
    } else if is_west {
        rgb(0x6de8ff)
    } else {
        rgb(0x88f4ff)
    };
    if frac > 0.005 {
        let tip_x = bar_x0 + bar_w * frac;
        circle(P::new(bar_x0, bar_y), 2.3, fill_col.alpha(0.96 * a));
        circle(P::new(tip_x, bar_y), 2.3, fill_col.alpha(0.96 * a));
        line(P::new(bar_x0, bar_y), P::new(tip_x, bar_y), 4.6, fill_col.alpha(0.96 * a));
        // Soft luminous highlight along the upper edge of the liquid bar
        line(P::new(bar_x0, bar_y - 1.1), P::new(tip_x, bar_y - 1.1), 1.4, rgb(0xfffae8).alpha(0.55 * a));
        diamond(P::new(tip_x, bar_y), 4.0 + if urgent { 1.0 } else { 0.0 }, rgb(0xfffae8).alpha(0.95 * a));
    }

    // Ring/gate progress pips (`1..8` or `1..6`) right beneath the countdown bar
    let pip_y = cy + 9.5;
    let step = if total > 1 { bar_w / (total - 1) as f32 } else { 0.0 };
    for i in 0..total {
        let px = bar_x0 + i as f32 * step;
        let center = P::new(px, pip_y);
        let done = win_flash > 0.0 || i < passed;
        let is_next = active && i == passed;
        if done {
            let pop = if i + 1 == passed { 1.0 + pass_pulse * 0.45 } else { 1.0 };
            let col = if win_flash > 0.0 { rgb(0xffe79c) } else { rgb(0x74eeff) };
            circle(center, 4.3 * pop, col.alpha(0.95 * a));
            circle(center - P::new(0.8, 0.9), 1.5 * pop, rgb(0xfffae8).alpha(0.92 * a));
        } else if is_next {
            let pulse = 0.5 + 0.5 * (hero.time * 7.5).sin();
            unsafe {
                rl::DrawRing(center, 3.0, 5.2 + pulse * 1.0, 0.0, 360.0, 20, gold.alpha((0.75 + 0.25 * pulse) * a));
            }
            circle(center, 1.8, rgb(0xfffae8).alpha(0.85 * a));
        } else {
            unsafe {
                rl::DrawRing(center, 2.2, 3.6, 0.0, 360.0, 16, rgb(0xc4d4dc).alpha(0.45 * a));
            }
        }
    }

    // 4. Right hand-brushed calligraphy countdown digits (`20` -> `1`, `0` on timeout)
    let secs = if fail_flash > 0.0 {
        0u32
    } else if win_flash > 0.0 {
        timer.ceil().clamp(0.0, 99.0) as u32
    } else {
        timer.ceil().clamp(1.0, 99.0) as u32
    };
    let text = secs.to_string();
    let sec_pop = if urgent {
        (1.0 - timer.fract()).powi(4) * 0.22
    } else {
        pass_pulse * 0.12
    };
    let digit_h = 28.0 * (1.0 + sec_pop);
    let digit_col = if win_flash > 0.0 {
        rgb(0xffe79c).alpha(a)
    } else if fail_flash > 0.0 {
        rgb(0xff6b63).alpha(a)
    } else if urgent {
        rgb(0xff7763).alpha(a)
    } else {
        Color::new(255, 251, 238, (a * 255.0) as u8)
    };
    let num_x = if secs >= 10 { cx + 61.0 } else { cx + 70.0 };
    draw_brush_digits(assets, num_x, cy + 0.5, &text, digit_h, digit_col, a);
}

/// Draw hand-brushed storybook calligraphy numeral string (`"0".."15"`, `"/15"`) with soft ink drop-shadow.
fn draw_brush_digits(
    assets: &HudAssets,
    mut pos_x: f32,
    center_y: f32,
    text: &str,
    height: f32,
    tint: Color,
    shadow_alpha: f32,
) -> f32 {
    let start_x = pos_x;
    let sh_col = Color::new(10, 18, 28, (shadow_alpha * 150.0) as u8);
    let sh_off = P::new(1.8, 2.2);
    for ch in text.chars() {
        let (tex, w_ratio, adv_ratio) = match ch {
            '0'..='9' => {
                let d = (ch as u8 - b'0') as usize;
                let (wr, ar) = if d == 1 { (0.60, 0.50) } else { (0.76, 0.64) };
                (assets.digits[d], wr, ar)
            }
            '/' => (assets.digit_slash, 0.56, 0.44),
            _ => continue,
        };
        let gw = height * w_ratio;
        let adv = height * adv_ratio;
        let c = P::new(pos_x + adv * 0.5, center_y);
        draw_tex_centered(tex, c + sh_off, gw, height, 0.0, sh_col);
        draw_tex_centered(tex, c, gw, height, 0.0, tint);
        pos_x += adv;
    }
    pos_x - start_x
}

/// Screen top-right frameless hand-painted matte-gouache water-droplet counter (`💧 x/15`, hidden at 0,
/// zero background box, zero geometric piecing) + hand-painted flying watercolor spirit light orbs!
fn draw_top_right_droplet_hud(
    hero: &Hero,
    story: &Story,
    assets: &HudAssets,
    cam: Camera3D,
    vw: f32,
    vh: f32,
    to_hud: f32,
) {
    let hd = &story.hud_droplet;
    if hd.visible_alpha <= 0.004 && hd.flying.is_empty() {
        return;
    }

    let icon_pos = P::new(vw - 128.0, 50.0);
    let a = hd.visible_alpha.clamp(0.0, 1.0);
    let smooth_a = a * a * (3.0 - 2.0 * a);
    let count = hd.displayed_count.min(SPRITE_TOTAL);
    let goal_met = count >= SPRITE_GOAL;
    let all_found = count >= SPRITE_TOTAL;

    // 1. Hand-painted glowing watercolor water-spirit orbs arcing along quadratic Bézier curves to `icon_pos`
    for orb in &hd.flying {
        let start_s = unsafe {
            rl::GetWorldToScreen(
                V::new(orb.start_world[0], orb.start_world[1] + 0.55, orb.start_world[2]),
                cam,
            )
        };
        let p0 = P::new(
            (start_s.x * to_hud).clamp(24.0, vw - 24.0),
            (start_s.y * to_hud).clamp(24.0, vh - 24.0),
        );
        let p2 = icon_pos;
        let mid = (p0 + p2) * 0.5;
        let p1 = P::new(
            (mid.x - 54.0).clamp(32.0, vw - 32.0),
            (mid.y - 108.0).clamp(18.0, vh - 32.0),
        );
        let bez = |t: f32| -> P {
            let u = t.clamp(0.0, 1.0);
            let e = if u < 0.5 {
                2.0 * u * u
            } else {
                1.0 - (-2.0 * u + 2.0).powi(2) * 0.5
            };
            let inv = 1.0 - e;
            p0 * (inv * inv) + p1 * (2.0 * inv * e) + p2 * (e * e)
        };
        let tint_base = if orb.gold_crown { rgb(0xffe89a) } else { Color::WHITE };
        for k in (1..=4).rev() {
            let kt = orb.t - k as f32 * 0.045;
            if kt > 0.0 && kt < 1.0 {
                let kp = bez(kt);
                let ka = (1.0 - k as f32 * 0.21).max(0.14)
                    * (1.0 - (orb.t - 0.86).max(0.0) * 4.5).clamp(0.0, 1.0);
                let sz = 28.0 - k as f32 * 4.2;
                draw_tex_centered(
                    assets.flying_orb,
                    kp,
                    sz,
                    sz,
                    (hero.time * 120.0 + k as f32 * 28.0) % 360.0,
                    Color::new(tint_base.r, tint_base.g, tint_base.b, (ka * 215.0) as u8),
                );
            }
        }
        let cur = bez(orb.t);
        let next = bez((orb.t + 0.02).min(1.0));
        let rot = (next.y - cur.y).atan2(next.x - cur.x).to_degrees() + 90.0;
        draw_tex_centered(assets.flying_orb, cur, 44.0, 44.0, rot, tint_base);
    }

    if smooth_a <= 0.005 {
        return;
    }

    // 2. Hand-painted brush water-ripple ring expanding cleanly on every droplet impact
    if hd.ripple_age < 0.99 {
        let sz = 36.0 + hd.ripple_age * 54.0;
        let ra = ((1.0 - hd.ripple_age).powi(2) * smooth_a * 220.0) as u8;
        let rc = if all_found {
            Color::new(255, 224, 130, ra)
        } else {
            Color::new(118, 240, 255, ra)
        };
        draw_tex_centered(assets.cursor_ring, icon_pos, sz, sz, hd.ripple_age * 55.0, rc);
    }

    // 3. Hand-painted matte-gouache water-droplet sprite with organic squash-and-stretch bounce
    let b = hd.icon_bounce;
    let osc = (b * PI * 2.2).sin() * b;
    let sx = 1.0 + 0.24 * osc;
    let sy = 1.0 - 0.16 * osc + 0.14 * b;
    let drop_tex = if all_found { assets.droplet_gold } else { assets.droplet };
    let base_w = if all_found { 44.0 } else { 40.0 };
    let base_h = if all_found { 44.0 } else { 40.0 };
    let sh_a = (smooth_a * 110.0) as u8;
    draw_tex_centered(
        drop_tex,
        icon_pos + P::new(1.8, 2.6),
        base_w * sx,
        base_h * sy,
        0.0,
        Color::new(10, 20, 30, sh_a),
    );
    draw_tex_centered(
        drop_tex,
        icon_pos,
        base_w * sx,
        base_h * sy,
        0.0,
        Color::new(255, 255, 255, (smooth_a * 255.0) as u8),
    );

    // 4. Hand-brushed storybook calligraphy digits `x/15` (completely frameless, zero background box!)
    let num_bump = hd.num_bump;
    let num_h = 30.0 * (1.0 + num_bump * 0.20);
    let num_cy = icon_pos.y + 1.0 - num_bump * 4.5;
    let num_str = count.to_string();
    let num_col = if all_found {
        rgb(0xffe79c).alpha(smooth_a)
    } else if goal_met || num_bump > 0.15 {
        rgb(0x9cf5ff).alpha(smooth_a)
    } else {
        Color::new(255, 251, 238, (smooth_a * 255.0) as u8)
    };
    let mut cur_x = icon_pos.x + 21.0;
    let adv_num = draw_brush_digits(assets, cur_x, num_cy, &num_str, num_h, num_col, smooth_a);
    cur_x += adv_num + 1.0;

    let denom_str = format!("/{}", SPRITE_TOTAL);
    let denom_col = Color::new(236, 246, 252, (smooth_a * 220.0) as u8);
    draw_brush_digits(assets, cur_x, icon_pos.y + 2.5, &denom_str, 24.0, denom_col, smooth_a * 0.88);
}

/// Hand-painted organic storybook cloud speech bubble with watercolor water droplet (`💧`)
/// hovering smoothly above nearby unbloomed Burr-Buds!
fn draw_bud_droplet_bubbles(
    hero: &Hero,
    story: &Story,
    assets: &HudAssets,
    cam: Camera3D,
    vw: f32,
    vh: f32,
    to_hud: f32,
) {
    for (i, bud) in story.encounters.burr_buds.iter().enumerate() {
        if story.encounters.bud_bloomed[i] {
            continue;
        }
        let raw = story.encounters.bud_near_hero[i].clamp(0.0, 1.0);
        if raw <= 0.01 {
            continue;
        }
        let a = raw * raw * (3.0 - 2.0 * raw);
        let anchor = V::new(bud.x, bud.y + 1.08, bud.z);
        let screen = unsafe { rl::GetWorldToScreen(anchor, cam) };
        let bob = (hero.time * 3.6 + i as f32 * 1.4).sin() * 2.8;
        let pulse = 1.0 + 0.03 * (hero.time * 4.5 + i as f32).sin();
        let s = (0.84 + 0.16 * a) * pulse;
        let bw = 64.0 * s;
        let bh = 55.0 * s;
        let cx = (screen.x * to_hud).clamp(bw * 0.55 + 10.0, vw - bw * 0.55 - 10.0);
        let cy = (screen.y * to_hud - 28.0 * s + bob + (1.0 - a) * 8.0)
            .clamp(bh * 0.55 + 10.0, vh - bh - 14.0);
        let c = P::new(cx, cy);
        draw_tex_centered(
            assets.bud_bubble,
            c + P::new(1.5, 2.6),
            bw,
            bh,
            0.0,
            Color::new(12, 22, 30, (a * 82.0) as u8),
        );
        draw_tex_centered(
            assets.bud_bubble,
            c,
            bw,
            bh,
            0.0,
            Color::new(255, 255, 255, (a * 255.0) as u8),
        );
    }
}

/// The paper slip with the key and what it does, fading in above something Hero can use.
fn draw_interact_prompt(
    prompt: InteractivePrompt,
    assets: &HudAssets,
    prompts: &Prompts,
    size: f32,
    cam: Camera3D,
    vw: f32,
    vh: f32,
    to_hud: f32,
) {
    let raw = prompt.alpha.clamp(0.0, 1.0);
    let a = raw * raw * (3.0 - 2.0 * raw);
    if a < 0.005 {
        return;
    }
    let anchor = V::new(prompt.world_pos[0], prompt.world_pos[1], prompt.world_pos[2]);
    let screen = unsafe { rl::GetWorldToScreen(anchor, cam) };
    let cx = (screen.x * to_hud).clamp(70.0, vw - 70.0);
    let cy = (screen.y * to_hud + (1.0 - a) * 6.0).clamp(40.0, vh - 40.0);
    prompts.draw_slip(assets.keys, prompt.act, P::new(cx, cy), (0.88 + 0.12 * a) * size, a);
}

fn draw_stamina_ring(hero: &Hero, cam: Camera3D, vw: f32, vh: f32, to_hud: f32) {
    let wind_mode = hero.wind_ring_alpha >= hero.stamina_ring_alpha && hero.wind_ring_alpha > 0.01;
    let raw_a = if wind_mode { hero.wind_ring_alpha } else { hero.stamina_ring_alpha }.clamp(0.0, 1.0);
    let alpha = raw_a * raw_a * (3.0 - 2.0 * raw_a);
    let fwd = (cam.target - cam.position).normalize();
    let cam_right = fwd.cross(cam.up).normalize();
    let anchor = V::new(
        hero.x,
        hero.floor() + hero.height + SCALE * 1.25,
        hero.z,
    ) + cam_right * (SCALE * 1.28);
    let screen = unsafe { rl::GetWorldToScreen(anchor, cam) };
    let r_inner = 11.0;
    let r_outer = 17.5;
    let cx = (screen.x * to_hud + 10.).clamp(r_outer + 20., vw - r_outer - 20.);
    let cy = (screen.y * to_hud - 6.).clamp(r_outer + 20., vh - r_outer - 20.);
    let center = P::new(cx, cy);

    if wind_mode {
        let frac = hero.wind_stamina.clamp(0., 1.);
        let tail = hero.wind_drain_tail.clamp(frac, 1.);
        let low = frac < 0.28;
        unsafe {
            rl::DrawRing(center, r_inner, r_outer, 0., 360., 48, Color::new(14, 20, 28, (alpha * 78.) as u8));
            if tail > frac + 0.004 && frac > 0.005 {
                let drain_col = if low {
                    Color::new(232, 46, 46, (alpha * 115.) as u8)
                } else {
                    Color::new(14, 20, 28, (alpha * 120.) as u8)
                };
                rl::DrawRing(center, r_inner, r_outer, -90. + frac * 360., -90. + tail * 360., 32, drain_col);
            }
            if frac > 0.004 {
                let active_col = if low {
                    let pulse = 0.5 + 0.5 * (hero.time * 11.).sin();
                    Color::new(
                        (228. + 24. * pulse * 0.45) as u8,
                        (38. + 44. * pulse * 0.45) as u8,
                        (38. + 28. * pulse * 0.45) as u8,
                        (alpha * 245.) as u8,
                    )
                } else {
                    Color::new(14, 18, 24, (alpha * 238.) as u8)
                };
                rl::DrawRing(center, r_inner, r_outer, -90., -90. + frac * 360., 48, active_col);
            }
        }
        return;
    }

    // Unified Zelda-inspired R1 Sprint Stamina Wheel (inner 1.0 ring + outer golden 100-mote bonus arc!)
    let max_s = hero.max_stamina();
    let cur = hero.stamina.clamp(0.0, max_s);
    let tail = hero.stamina_drain_tail.clamp(cur, max_s);
    let base_frac = cur.min(1.0);
    let base_tail = tail.min(1.0);
    let bonus_cap = (max_s - 1.0).max(0.0);
    let bonus_cur = (cur - 1.0).max(0.0);
    let bonus_tail = (tail - 1.0).max(0.0);
    let low = hero.stamina_exhausted || cur < 0.30;
    let pulse = 0.5 + 0.5 * (hero.time * 11.0).sin();

    unsafe {
        // Dark ink backing ring for crisp contrast against both sunlit grass and bright snow
        rl::DrawRing(center, r_inner - 1.5, r_outer + 1.5, 0.0, 360.0, 48, Color::new(14, 22, 28, (alpha * 118.0) as u8));
        if base_tail > base_frac + 0.004 && base_frac > 0.004 {
            rl::DrawRing(
                center,
                r_inner,
                r_outer,
                -90.0 + base_frac * 360.0,
                -90.0 + base_tail * 360.0,
                32,
                Color::new(255, 244, 200, (alpha * 145.0) as u8),
            );
        }
        if base_frac > 0.004 {
            let col = if hero.stamina_exhausted {
                Color::new(236, (62.0 + 38.0 * pulse) as u8, 56, (alpha * 245.0) as u8)
            } else if low {
                Color::new(248, (186.0 + 34.0 * pulse) as u8, 72, (alpha * 245.0) as u8)
            } else {
                Color::new(98, 232, 178, (alpha * 245.0) as u8)
            };
            rl::DrawRing(center, r_inner, r_outer, -90.0, -90.0 + base_frac * 360.0, 48, col);
        }

        // Permanent 100-mote expansion: luminous golden outer arc extending past 1.0!
        if bonus_cap > 0.005 {
            let ext_in = r_outer + 2.2;
            let ext_out = r_outer + 5.8;
            let max_deg = (bonus_cap * 360.0).min(360.0);
            rl::DrawRing(center, ext_in - 0.8, ext_out + 0.8, -90.0, -90.0 + max_deg, 36, Color::new(14, 22, 28, (alpha * 112.0) as u8));
            if bonus_tail > bonus_cur + 0.004 {
                rl::DrawRing(
                    center,
                    ext_in,
                    ext_out,
                    -90.0 + bonus_cur * 360.0,
                    -90.0 + bonus_tail * 360.0,
                    24,
                    Color::new(255, 248, 215, (alpha * 140.0) as u8),
                );
            }
            if bonus_cur > 0.004 {
                rl::DrawRing(
                    center,
                    ext_in,
                    ext_out,
                    -90.0,
                    -90.0 + (bonus_cur * 360.0).min(360.0),
                    36,
                    Color::new(255, 216, 102, (alpha * 248.0) as u8),
                );
            }
        }

        // Celebratory expanding golden ring wave on hitting every 100-mote milestone!
        if hero.stamina_upgrade_flash > 0.01 {
            let u = (1.0 - hero.stamina_upgrade_flash / 1.45).clamp(0.0, 1.0);
            let wave_r = r_outer + 4.0 + u * 26.0;
            let wa = ((1.0 - u).powi(2) * 235.0) as u8;
            rl::DrawRing(center, wave_r - 2.2, wave_r + 1.2, 0.0, 360.0, 48, Color::new(255, 224, 122, wa));
        }
    }
}

/// Frameless top-right roadside spirit-mote progress indicator (fades in smoothly on pickup,
/// zero background box, zero `DrawText`: glowing orb + 0..100 ring gauge + hand-brushed digits).
fn draw_top_right_mote_hud(hero: &Hero, story: &Story, assets: &HudAssets, vw: f32) {
    let a = story.motes.hud_alpha.clamp(0.0, 1.0);
    if a <= 0.005 {
        return;
    }
    let smooth_a = a * a * (3.0 - 2.0 * a);
    let bump = story.motes.hud_bump;
    let pop = 1.0 + bump * 0.22 * (bump * PI).sin();
    let count = story.motes.collected_count;
    let celebrating = hero.stamina_upgrade_flash > 0.05 && count > 0 && count % 100 == 0;
    let rem = if celebrating { 100 } else { count % 100 };
    let frac = (rem as f32 / 100.0).clamp(0.0, 1.0);

    let icon_pos = P::new(vw - 128.0, 96.0);
    unsafe {
        rl::DrawRing(icon_pos, 13.5, 17.8, 0.0, 360.0, 36, Color::new(14, 22, 28, (smooth_a * 115.0) as u8));
        if frac > 0.004 {
            let ring_col = if celebrating {
                Color::new(255, 224, 112, (smooth_a * 250.0) as u8)
            } else {
                Color::new(124, 240, 206, (smooth_a * 245.0) as u8)
            };
            rl::DrawRing(icon_pos, 14.0, 17.2, -90.0, -90.0 + frac * 360.0, 36, ring_col);
        }
    }
    let orb_sz = 26.0 * pop;
    let orb_tint = if celebrating {
        Color::new(255, 232, 136, (smooth_a * 255.0) as u8)
    } else {
        Color::new(170, 250, 228, (smooth_a * 255.0) as u8)
    };
    draw_tex_centered(assets.flying_orb, icon_pos, orb_sz, orb_sz, hero.time * 24.0, orb_tint);

    let text = format!("{rem}/100");
    let digit_col = if celebrating {
        rgb(0xffe696).alpha(smooth_a)
    } else {
        Color::new(244, 252, 248, (smooth_a * 255.0) as u8)
    };
    draw_brush_digits(assets, icon_pos.x + 24.0, icon_pos.y + 1.0, &text, 22.0 * (1.0 + bump * 0.14), digit_col, smooth_a);
}

/// Hand-painted illustrated matte-gouache parchment map for Stone Lantern fast travel!
/// Zero geometric boxes/lines/dots: real botanical scroll illustration + hand-painted lantern badges,
/// rotating gold calligraphy selection halo, and 15 miniature hand-painted water droplets along the bottom!
pub fn draw_fast_travel(hero: &Hero, story: &Story, assets: &HudAssets, prompts: &Prompts, w: f32, h: f32) {
    if !story.fast_travel_open {
        return;
    }
    let time = hero.time;
    let scale = (h / 720.).min(w / 765.).max(0.46);
    let sw = w / scale;
    let sh_v = h / scale;
    let cx = sw * 0.5;
    let cy = sh_v * 0.5;

    // Fit 16:9 deckled parchment scroll generously inside viewport with breathing room
    let max_w = sw * 0.88;
    let max_h = sh_v * 0.84;
    let aspect = 16.0 / 9.0;
    let (map_w, map_h) = if max_w / max_h > aspect {
        (max_h * aspect, max_h)
    } else {
        (max_w, max_w / aspect)
    };
    let map_left = cx - map_w * 0.5;
    let map_top = cy - map_h * 0.5 - 8.0;

    unsafe {
        rl::BeginMode2D(rl::Camera2D {
            zoom: scale,
            ..Default::default()
        });
        rl::DrawRectangle(0, 0, sw as i32 + 2, sh_v as i32 + 2, Color::new(14, 24, 34, 152));
    }

    // 1. Hand-painted botanical parchment scroll map veiled with live drifting hand-painted Fog of War!
    let map_center = P::new(cx, map_top + map_h * 0.5);
    draw_tex_centered(
        assets.map_scroll,
        map_center + P::new(4.0, 8.0),
        map_w,
        map_h,
        0.0,
        Color::new(12, 18, 26, 115),
    );
    // Sync GPU exploration fog mask (`RGBA`) only when exploration changes
    if assets.fog_mask.id > 0 && assets.uploaded_fog_version.get() != story.map_fog_version {
        let mut rgba = [0u8; MAP_FOG_LEN * 4];
        for (i, &v) in story.map_fog.iter().enumerate() {
            let k = i * 4;
            rgba[k] = v;
            rgba[k + 1] = v;
            rgba[k + 2] = v;
            rgba[k + 3] = 255;
        }
        unsafe {
            rl::UpdateTexture(assets.fog_mask, rgba.as_ptr().cast());
        }
        assets.uploaded_fog_version.set(story.map_fog_version);
    }
    let use_fog_shader = assets.fog_clouds.id > 0 && assets.fog_mask.id > 0 && assets.map_scroll.id > 0;
    if use_fog_shader {
        // Compute exact NDC screen rect `[left, top, right, bottom]` matching virtual `(map_left, map_top, map_w, map_h)`!
        let ndc_x0 = (map_left / sw) * 2.0 - 1.0;
        let ndc_x1 = ((map_left + map_w) / sw) * 2.0 - 1.0;
        let ndc_y0 = 1.0 - (map_top / sh_v) * 2.0;
        let ndc_y1 = 1.0 - ((map_top + map_h) / sh_v) * 2.0;
        let veil = &assets.mat_map_fog;
        unsafe {
            flush();
            rl::rlDisableDepthTest();
            rl::rlDisableBackfaceCulling();
            rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
            veil.set(c"uRect", [ndc_x0, ndc_y0, ndc_x1, ndc_y1]);
            veil.set(c"uTime", [time, 0.0, 0.0, 0.0]);
            for (slot, (name, texture)) in (1..).zip([(c"uMapTex", assets.map_scroll), (c"uFogClouds", assets.fog_clouds), (c"uFogMask", assets.fog_mask)]) {
                veil.bind_texture_slot(name, slot, texture.id);
            }
            veil.draw(&assets.map_quad);
            flush();
            rl::EndBlendMode();
        }
    } else {
        draw_tex_centered(assets.map_scroll, map_center, map_w, map_h, 0.0, Color::WHITE);
    }

    // 2. All 5 Stone Lantern waypoints positioned right on their illustrated landmarks on the parchment!
    //    Unlit lanterns buried in unexplored fog stay hidden under the mist until discovered!
    for i in 0..LANTERN_COUNT {
        let (u, v) = MAP_LANTERN_UV[i];
        let p = P::new(map_left + u * map_w, map_top + v * map_h);
        let lit = story.lanterns_lit[i];
        let vis = story.map_visibility_at_uv(u, v);
        if !lit && vis < 0.34 {
            continue;
        }
        let selected = story.fast_travel_cursor == i;
        let current = story.near_lit_lantern == Some(i);

        // Pulsing aqua-gold beacon ring on the Central Hub whenever awakened Mother is calling Hero home!
        if i == 0 && story.encounters.water_mother_awakened && !story.encounters.water_blessing_received {
            let wave = (time * 1.15).fract();
            let ring_sz = 52.0 + wave * 54.0;
            let ring_a = ((1.0 - wave).powi(2) * 235.0) as u8;
            draw_tex_centered(
                assets.cursor_ring,
                p,
                ring_sz,
                ring_sz,
                (time * 36.0) % 360.0,
                Color::new(118, 244, 255, ring_a),
            );
        }

        // Rotating hand-painted brush-gold calligraphy ring around selected teleport destination
        if selected {
            let pulse = 1.0 + 0.05 * (time * 3.8).sin();
            draw_tex_centered(
                assets.cursor_ring,
                p,
                74.0 * pulse,
                74.0 * pulse,
                (time * 24.0) % 360.0,
                Color::WHITE,
            );
        }
        // Subtle aqua brush halo marking player's current Stone Lantern
        if current && !selected {
            draw_tex_centered(
                assets.cursor_ring,
                p,
                56.0,
                56.0,
                (-time * 14.0) % 360.0,
                Color::new(112, 232, 250, 210),
            );
        }

        let lantern_tex = if !lit {
            assets.lantern_unlit
        } else if i == 0 {
            assets.lantern_hub
        } else {
            assets.lantern_lit
        };
        let sz = if selected { 54.0 } else if lit { 46.0 } else { 38.0 };
        let alpha_f = if lit { 1.0 } else { ((vis - 0.30) / 0.45).clamp(0.0, 0.85) };
        let tint = if lit {
            Color::WHITE
        } else {
            Color::new(230, 232, 236, (alpha_f * 255.0) as u8)
        };
        draw_tex_centered(lantern_tex, p + P::new(1.5, 3.0), sz, sz, 0.0, Color::new(18, 22, 26, (alpha_f * 95.0) as u8));
        draw_tex_centered(lantern_tex, p, sz, sz, 0.0, tint);
    }

    // Hero himself, hopping a little where he stands
    let (u, v) = world_to_map_uv(hero.x, hero.floor(), hero.z);
    let foot = P::new(map_left + u * map_w, map_top + v * map_h);
    let hop = (time * 3.4).sin().abs();
    let ring = 44.0 + 5.0 * (1.0 - hop);
    draw_tex_centered(assets.cursor_ring, foot, ring, ring * 0.62, 0.0, Color::new(20, 28, 34, 150));
    prompts::draw_hero_mark(assets.keys, foot - P::new(0.0, 13.0 + 7.0 * hop), 40.0);

    // 3. 15 Hand-painted miniature water droplets along the bottom parchment margin (ZERO raw dots!)
    let ribbon_y = map_top + map_h - 26.0;
    let step_x = (map_w * 0.56) / (SPRITE_TOTAL as f32);
    let start_x = cx - ((SPRITE_TOTAL as f32 - 1.0) * 0.5) * step_x;
    for (i, sp) in story.encounters.sprites.iter().enumerate() {
        let p = P::new(start_x + i as f32 * step_x, ribbon_y);
        let (tex, tint, sz) = if sp.rescued {
            if sp.bonus_crown {
                (assets.droplet_gold, Color::WHITE, 26.0)
            } else {
                (assets.droplet, Color::WHITE, 23.0)
            }
        } else if sp.bonus_crown {
            (assets.droplet_empty, rgb(0xffe09c).alpha(0.88), 22.0)
        } else {
            (assets.droplet_empty, Color::new(255, 255, 255, 195), 21.0)
        };
        draw_tex_centered(tex, p + P::new(1.0, 1.5), sz, sz, 0.0, Color::new(24, 28, 32, 65));
        draw_tex_centered(tex, p, sz, sz, 0.0, tint);
    }
    prompts.draw_row(assets.keys, sw, sh_v, prompt_size(h));

    unsafe {
        rl::EndMode2D();
    }
}

/// The clouds or pure-white fade over everything else while the view leaps across the valley.
pub fn draw_clouds(story: &Story, assets: &HudAssets, time: f32, w: f32, h: f32) {
    let cover = story.crossing.cover();
    if cover <= 0.0 {
        return;
    }
    // They gather way and come to rest softly.
    let closed = if cover < 1.0 { cover * cover * (3.0 - 2.0 * cover) } else { 1.0 };
    if story.crossing.style() == crate::crossing::VeilStyle::WhiteFade {
        unsafe {
            let vw = rl::GetScreenWidth().max(rl::GetRenderWidth());
            let vh = rl::GetScreenHeight().max(rl::GetRenderHeight());
            rl::DrawRectangle(0, 0, vw, vh, rl::Color::new(255, 255, 255, (closed * 255.0).round() as u8));
        }
        return;
    }
    let clouds = &assets.mat_clouds;
    unsafe {
        flush();
        rl::rlDisableDepthTest();
        rl::rlDisableBackfaceCulling();
        rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
        clouds.set(c"uSky", [closed, w / h, time, 0.0]);
        clouds.bind_texture_slot(c"uFogClouds", 1, assets.fog_clouds.id);
        clouds.draw(&assets.map_quad);
        flush();
        rl::EndBlendMode();
    }
}
