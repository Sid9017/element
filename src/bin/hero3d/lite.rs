//! The light tier for handhelds with a small graphics chip. What stays the same from frame to frame is worked
//! out once: the shader of the full tier paints every chunk of ground ahead of time, seen from above, sun, shade
//! and all. In the picture that painting only needs strokes of the brush laid over it, and everything else that
//! stands in the valley is lit per vertex.
use super::*;
use crate::{gouache::{GouachePipeline, Opening}, gpu::{grain, only_upper_sides, smoothly}};
use raylib_sys::Matrix;
use std::ffi::CStr;

/// Texels along one side of a painting.
const SIDE: i32 = 512;
/// A painting is done strip by strip, one in each frame, so that walking never falters.
const STRIPS: i32 = 16;
/// Things farther than this from a chunk throw no shadow into it.
pub const SHADE_REACH: f32 = 10.0;

const COMMON: &str = concat!(include_str!("lite_vert.glsl"), include_str!("meadow.glsl"));

/// One chunk of ground as the full tier shows it, seen from above.
pub struct Painting {
    pub id: u32,
    /// Steps done: first the shadows, then the strips.
    steps: i32,
    /// Whether it has been finished once. One that is painted over stays up meanwhile.
    ready: bool,
}

impl Painting {
    fn new() -> Self {
        let format = rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32;
        let id = unsafe { rl::rlLoadTexture(std::ptr::null(), SIDE, SIDE, format, 1) };
        assert!(id > 0, "no texture for a painting");
        smoothly(id, rl::RL_TEXTURE_FILTER_LINEAR, rl::RL_TEXTURE_WRAP_CLAMP);
        Self { id, steps: 0, ready: false }
    }

    /// The painting of a chunk that has changed.
    pub fn renewed(self) -> Self {
        let next = Self { id: self.id, steps: 0, ready: self.ready };
        std::mem::forget(self);
        next
    }

    fn is_done(&self) -> bool {
        self.steps > STRIPS
    }
}

impl Drop for Painting {
    fn drop(&mut self) {
        unsafe { rl::rlUnloadTexture(self.id) };
    }
}

pub struct Lite {
    /// The ground of `grove.frag`, laid out flat.
    easel: Material,
    /// Holds the painting at work.
    frame: u32,
    /// What the brush adds to the paintings: height and lightness of the painted blades, strokes on bare ground
    /// and on snow.
    strokes: u32,
    /// Each of these comes whole, and with an opening before Hero.
    ground: [Material; 2],
    far: [Material; 2],
    props: [Material; 2],
    water: Material,
}

/// Lays the carpet of `meadow.rs` and the strokes on bare ground into one texture.
const STROKES_FS: &str = r#"
in vec2 at;
uniform sampler2D uCarpet;
uniform sampler2D uTexMeadow;
uniform sampler2D uTexSnowIce;
out vec4 finalColor;
void main() {
    vec2 turned = mat2(0.80, -0.60, 0.60, 0.80) * at * 0.5 + vec2(0.37, 0.71);
    float brush = dot(mix(texture(uTexMeadow, at).rgb, texture(uTexMeadow, turned).rgb, 0.34), vec3(0.333));
    float mean = dot(textureLod(uTexMeadow, vec2(0.5), 20.0).rgb, vec3(0.333));
    float drift = 0.5 * texture(uTexSnowIce, at).r / textureLod(uTexSnowIce, vec2(0.5), 20.0).r;
    finalColor = vec4(texture(uCarpet, at).rg, 0.5 * (0.80 + 0.44 * brush) / (0.80 + 0.44 * mean), drift);
}
"#;

impl Lite {
    pub fn new(meadow: &Meadow, textures: &TerrainTextures) -> Self {
        let pair = |vertex: &str, fragment: &str| {
            let vertex = format!("{COMMON}{vertex}");
            ["", "#define CUT\n"].map(|cut| {
                Material::with(cut, &vertex, &format!("{}{}{fragment}", include_str!("meadow.glsl"), include_str!("lite_frag.glsl")))
            })
        };
        let mixer = Material::new(crate::meadow::COVER_VS, STROKES_FS);
        let strokes = crate::meadow::painted(512, || {
            mixer.bind_texture_slot(c"uCarpet", 1, meadow.carpet);
            mixer.bind_texture_slot(c"uTexMeadow", 2, textures.meadow.id);
            mixer.bind_texture_slot(c"uTexSnowIce", 3, textures.snow_ice.id);
            crate::meadow::cover(&mixer);
        });
        Self {
            easel: Material::with(
                "#define BAKE\n",
                concat!(include_str!("meadow.glsl"), include_str!("grove.vert")),
                concat!(include_str!("veil.glsl"), include_str!("meadow.glsl"), include_str!("grove.frag")),
            ),
            frame: unsafe { rl::rlLoadFramebuffer() },
            strokes,
            ground: pair(include_str!("lite_ground.vert"), include_str!("lite_ground.frag")),
            far: pair(include_str!("lite_far.vert"), include_str!("lite_far.frag")),
            props: pair(include_str!("lite_props.vert"), include_str!("lite_props.frag")),
            water: Material::new(&format!("{COMMON}{}", include_str!("lite_water.vert")), include_str!("lite_water.frag")),
        }
    }

    /// Takes the next step of the painting of `chunk`, whose corner is `(x, z)`.
    fn step(&self, chunk: &mut TerrainChunk, (x, z): (f32, f32), landmarks: &[Mesh], gouache: &GouachePipeline, meadow: &Meadow, textures: &TerrainTextures) {
        let painting = chunk.painting.get_or_insert_with(Painting::new);
        let sunlight = sunlight_on(chunk.ground.bounds);
        if painting.steps == 0 {
            let middle = (x + CHUNK_SIZE * 0.5, z + CHUNK_SIZE * 0.5);
            gouache.cast_shadows(sunlight, middle, CHUNK_SIZE * 0.71 + SHADE_REACH, true, |shadow, sight| {
                for mesh in chunk.casters.iter().chain(landmarks).filter(|mesh| sight.sees(mesh, 0.0)) {
                    shadow.draw(mesh);
                }
            });
        } else {
            let texture = rl::Texture2D { id: painting.id, width: SIDE, height: SIDE, mipmaps: 1, format: rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32 };
            unsafe {
                let (colour, plain) = (rl::rlFramebufferAttachType::RL_ATTACHMENT_COLOR_CHANNEL0 as i32, rl::rlFramebufferAttachTextureType::RL_ATTACHMENT_TEXTURE2D as i32);
                rl::rlFramebufferAttach(self.frame, painting.id, colour, plain, 0);
                rl::BeginTextureMode(rl::RenderTexture2D { id: self.frame, texture, depth: texture });
                rl::rlSetMatrixProjection(from_above(x, z));
                rl::rlSetMatrixModelview(Matrix::identity());
                rl::rlDisableDepthTest();
                rl::rlDisableBackfaceCulling();
                rl::rlDisableColorBlend();
                rl::rlEnableScissorTest();
                rl::rlScissor(0, SIDE / STRIPS * (painting.steps - 1), SIDE, SIDE / STRIPS);
                self.easel.set_mat(c"lightVP", sunlight);
                let paints = [
                    (c"uShadow", gouache.shadow_tex_id()),
                    (c"uTexMeadow", textures.meadow.id),
                    (c"uTexCliff", textures.cliff.id),
                    (c"uTexSnowIce", textures.snow_ice.id),
                    (c"uPlots", meadow.plots),
                    (c"uNoise", grain()),
                ];
                bind(&self.easel, &paints);
                self.easel.draw(&chunk.ground);
                rl::rlDisableScissorTest();
                rl::rlEnableColorBlend();
                rl::EndTextureMode();
            }
        }
        painting.steps += 1;
        if painting.is_done() {
            let mut mips = 1;
            unsafe { rl::rlGenTextureMipmaps(painting.id, SIDE, SIDE, rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32, &mut mips) };
            smoothly(painting.id, rl::RL_TEXTURE_FILTER_LINEAR_MIP_NEAREST, rl::RL_TEXTURE_WRAP_CLAMP);
            painting.ready = true;
            chunk.casters = None;
        }
    }
}

impl Drop for Lite {
    fn drop(&mut self) {
        unsafe {
            rl::rlUnloadFramebuffer(self.frame);
            rl::rlUnloadTexture(self.strokes);
        }
    }
}

fn bind(material: &Material, paints: &[(&'static CStr, u32)]) {
    for (slot, &(name, id)) in (1..).zip(paints) {
        material.bind_texture_slot(name, slot, id);
    }
}

/// Lays the chunk with the corner `(x, z)` over a whole painting. The middles of the outermost texels lie on the
/// border of the chunk, a hair inside it, so that neighbouring paintings meet in the same colours.
fn from_above(x: f32, z: f32) -> Matrix {
    let side = SIDE as f32;
    let scale = (side - 1.0 + 0.1) / CHUNK_SIZE / side * 2.0;
    let shift = |at: f32| 0.45 / side * 2.0 - 1.0 - at * scale;
    Matrix { m0: scale, m12: shift(x), m9: scale, m13: shift(z), m15: 1.0, ..Default::default() }
}

/// The view from the sun onto everything within `bounds`, with what stands on it.
fn sunlight_on((low, high): ([f32; 3], [f32; 3])) -> Matrix {
    let sun = sun_dir();
    let right = V::new(0.0, 1.0, 0.0).cross(sun).normalize();
    let over = sun.cross(right);
    let corners = [0, 1, 2, 3, 4, 5, 6, 7].map(|k| {
        let pick = |c: usize| if k >> c & 1 == 0 { low[c] } else { high[c] };
        V::new(pick(0), pick(1), pick(2))
    });
    let span = |axis: V| corners.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.dot(axis)), b.max(p.dot(axis))));
    let ((l, r), (b, t), (far, near)) = (span(right), span(over), span(sun));
    // Whatever throws a shadow stands less than this far before the ground.
    const TALL: f32 = 14.0;
    let eye = right * ((l + r) * 0.5) + over * ((b + t) * 0.5) + sun * (near + TALL + 1.0);
    let (wide, tall) = (((r - l) * 0.5 + 0.2) as f64, ((t - b) * 0.5 + 0.2) as f64);
    unsafe {
        let view = rl::MatrixLookAt(eye, eye - sun, V::new(0.0, 1.0, 0.0));
        rl::MatrixMultiply(view, rl::MatrixOrtho(-wide, wide, -tall, tall, 1.0, (near - far + TALL + 2.0) as f64))
    }
}

impl Garden {
    /// Goes on painting the ground around `focus`, nearest chunks first; those in the picture at once.
    pub fn paint(&mut self, gouache: &GouachePipeline, focus: V, everything: bool) {
        let Look::Lite(lite) = &self.look else { return };
        loop {
            let away = |&(kx, kz): &(i32, i32)| distance_to_chunk(focus, kx, kz);
            // The shadows of one chunk lie ready at a time, so what is begun gets finished first.
            let begun = |chunk: &TerrainChunk| chunk.painting.as_ref().is_some_and(|p| p.steps > 0);
            let waiting = self.chunks.iter().filter(|(_, chunk)| chunk.painting.as_ref().is_none_or(|p| !p.is_done()));
            let next = waiting.min_by(|(a, one), (b, other)| begun(other).cmp(&begun(one)).then(away(a).total_cmp(&away(b))));
            let Some(key) = next.map(|(&key, _)| key) else { return };
            let in_sight = |chunks: &HashMap<(i32, i32), TerrainChunk>| {
                chunks.iter().any(|(key, chunk)| away(key) <= IN_PICTURE && chunk.painting().is_none())
            };
            let hurry = everything || in_sight(&self.chunks);
            let chunk = self.chunks.get_mut(&key).expect("it was found above");
            let corner = (key.0 as f32 * CHUNK_SIZE, key.1 as f32 * CHUNK_SIZE);
            lite.step(chunk, corner, &self.props, gouache, &self.meadow, &self.textures);
            if !hurry {
                return;
            }
        }
    }

    /// The whole valley in the picture, but for what hides Hero.
    pub(super) fn draw_lite(&self, lite: &Lite, uniforms: &[(&'static CStr, [f32; 4])], focus: V, opening: &Opening) {
        let t = &self.textures;
        let paints = [
            (c"uPainting", 0),
            (c"uStrokes", lite.strokes),
            (c"uTexCliff", t.cliff.id),
            (c"uTexSnowIce", t.snow_ice.id),
            (c"uTexMeadow", t.meadow.id),
            (c"uTexStone", t.stone.id),
            (c"uTexWood", t.wood.id),
            (c"uFields", self.fields.id),
            (c"uPlots", self.meadow.plots),
            (c"uNoise", grain()),
        ];
        let ready = |material: &Material| {
            bind(material, &paints);
            uniforms.iter().for_each(|&(name, value)| material.set(name, value));
        };
        // What the opening may cut comes first: it stands before all the rest and hides most of it.
        let paint = |pair: &[Material; 2], meshes: &[&Mesh], prepare: &dyn Fn(&Material, &Mesh)| {
            for cut in [true, false] {
                let mut meshes = meshes.iter().filter(|mesh| opening.touches(mesh.bounds.0, mesh.bounds.1) == cut).peekable();
                let material = &pair[cut as usize];
                if meshes.peek().is_some() {
                    ready(material);
                }
                for mesh in meshes {
                    prepare(material, mesh);
                    material.draw(mesh);
                }
            }
        };
        let sight = Frustum::current();
        let standing: Vec<&Mesh> = self.props.iter().chain(self.verges_near(focus, VERGE_VIEW)).filter(|mesh| sight.sees(mesh, WAVES)).collect();
        paint(&lite.props, &standing, &|_, _| ());

        // Nearest first: what they hide is never painted.
        let mut chunks: Vec<_> = self.chunks_near(focus, GROUND_VIEW).filter(|chunk| sight.sees(&chunk.ground, 0.0)).collect();
        let depth = |chunk: &TerrainChunk| chunk.ground.bounds.1[2] + chunk.ground.bounds.1[0] * 0.33;
        chunks.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
        let painted: Vec<(&Mesh, u32)> = chunks.iter().filter_map(|chunk| Some((&chunk.ground, chunk.painting()?.id))).collect();
        let grounds: Vec<&Mesh> = painted.iter().map(|&(mesh, _)| mesh).collect();
        only_upper_sides(true);
        paint(&lite.ground, &grounds, &|material, mesh| {
            let id = painted.iter().find(|(other, _)| std::ptr::eq(*other, mesh)).expect("it is one of them").1;
            material.bind_texture_slot(c"uPainting", 1, id);
            let (low, _) = mesh.bounds;
            material.set(c"uChunk", [low[0], low[2], 0.0, 0.0]);
        });
        let unpainted = chunks.iter().filter(|chunk| chunk.painting().is_none()).map(|chunk| &chunk.ground);
        // The horizon runs on below the chunks. Where a chunk has chunks all around it nobody can look under it,
        // except through the wide opening: there the tile would only stand before the slope Hero walks on.
        let buried = |tile: &Mesh| {
            if !opening.is_wide() {
                return false;
            }
            let (low, _) = tile.bounds;
            let [kx, kz] = [low[0], low[2]].map(|v| (v / CHUNK_SIZE).round() as i32);
            let away = (low[0] + CHUNK_SIZE * 0.5 - focus.x).hypot(low[2] + CHUNK_SIZE * 0.5 - focus.z);
            away <= GROUND_VIEW - CHUNK_SIZE * 1.5 && (-1..=1).all(|z| (-1..=1).all(|x| self.chunks.contains_key(&(kx + x, kz + z))))
        };
        let horizon = self.far_horizon.iter().filter(|tile| sight.sees(tile, 0.0) && !buried(tile));
        let far: Vec<&Mesh> = unpainted.chain(horizon).collect();
        paint(&lite.far, &far, &|_, _| ());
        only_upper_sides(false);
        let waters: Vec<&Mesh> = chunks.iter().filter_map(|chunk| chunk.water.as_ref()).filter(|water| sight.sees(water, WAVES)).collect();
        if !waters.is_empty() {
            ready(&lite.water);
            waters.iter().for_each(|water| lite.water.draw(water));
        }
    }
}

impl TerrainChunk {
    /// Its painting, once that can be shown.
    pub fn painting(&self) -> Option<&Painting> {
        self.painting.as_ref().filter(|p| p.ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_painting_covers_its_chunk_and_no_more() {
        let m = from_above(-64.0, 32.0);
        // The texel under a spot of the ground, counted from the corner of the painting
        let texel = |x: f32, z: f32| ((m.m0 * x + m.m12 + 1.0) * 0.5 * SIDE as f32, (m.m9 * z + m.m13 + 1.0) * 0.5 * SIDE as f32);
        let (first, last) = (texel(-64.0, 32.0), texel(-32.0, 64.0));
        for v in [first.0, first.1] {
            assert!(v > 0.4 && v < 0.5, "the middle of the first texel is covered: {v}");
        }
        for v in [last.0, last.1] {
            assert!(v > 511.5 && v < 511.6, "and that of the last: {v}");
        }
    }

    #[test]
    fn the_sun_sees_all_ground_of_a_chunk_and_what_stands_on_it() {
        let (low, high) = ([96.0, 30.0, -64.0], [128.0, 58.0, -32.0]);
        let m = sunlight_on((low, high));
        for k in 0..16 {
            let pick = |c: usize| if k >> c & 1 == 0 { low[c] } else { high[c] };
            let p = V::new(pick(0), pick(1), pick(2)) + sun_dir() * if k > 7 { 12.0 } else { 0.0 };
            let seen = [
                m.m0 * p.x + m.m4 * p.y + m.m8 * p.z + m.m12,
                m.m1 * p.x + m.m5 * p.y + m.m9 * p.z + m.m13,
                m.m2 * p.x + m.m6 * p.y + m.m10 * p.z + m.m14,
            ];
            assert!(seen.iter().all(|v| v.abs() < 1.0), "{p:?} lies at {seen:?}");
        }
    }
}
