//! The light tier for handhelds with a small graphics chip. What stays the same from frame to frame is worked
//! out once: the shader of the full tier paints every chunk of ground ahead of time, seen from above, sun, shade
//! and all. In the picture that painting only needs strokes of the brush laid over it, and everything else that
//! stands in the valley is lit per vertex.
use super::*;
use crate::{gouache::{GouachePipeline, Opening}, depot::Corners, gpu::{canvas, grain, lay_copy, mean, only_upper_sides, smoothly}};
use raylib_sys::Matrix;
use std::{ffi::CStr, ops::Range};

/// Texels along one side of a painting.
const SIDE: i32 = 512;
/// A painting is done strip by strip, a few in each frame, so that walking never falters.
const STRIPS: i32 = 32;
/// Smaller copies for ground seen from afar, where a pixel covers up to eight texels each way.
const COPIES: i32 = 3;
/// How many strips a frame paints: of ground that is still far off, of ground within `SOON` metres, and while clouds
/// hide the valley.
const AT_LEISURE: i32 = 1;
const BRISKLY: i32 = 2;
const UNSEEN: i32 = 16;
/// The picture shows ground from `IN_PICTURE` metres on. Between here and there one walks for more than a second.
const SOON: f32 = 24.0;
/// Things farther than this from a chunk throw no shadow into it.
pub const SHADE_REACH: f32 = 10.0;

const COMMON: &str = concat!(include_str!("lite_vert.glsl"), include_str!("meadow.glsl"));
const CREEK: &str = include_str!("creek.glsl");

/// One chunk of ground as the full tier shows it, seen from above.
pub struct Painting {
    pub id: u32,
    /// Steps done: first the shadows, then the strips, then the smaller copies for ground seen from afar.
    steps: i32,
    /// Whether it has been finished once. One that is painted over stays up meanwhile.
    ready: bool,
}

impl Painting {
    fn new() -> Self {
        let id = canvas(SIDE, COPIES);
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
        self.steps > STRIPS + COPIES
    }
}

/// How many strips the step after `steps` others weighs as much as. The shadows fill a frame.
fn weight(steps: i32) -> i32 {
    if steps == 0 { BRISKLY } else { 1 }
}

/// Whether a frame that has painted as much as `done` strips takes on the step after `steps` others as well, if it
/// has time for `strips` of them.
fn goes_on(done: i32, steps: i32, strips: i32) -> bool {
    done == 0 || done + weight(steps) <= strips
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
    /// For every `Kind` of ground.
    ground: [Material; 4],
    /// Each of these comes whole, and with an opening before Hero.
    far: [Material; 2],
    props: [Material; 2],
    water: Material,
}

/// What ground needs of `lite_ground.frag`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// The opening before Hero may cut it.
    Cut,
    /// He stands on it, or close to it.
    Near,
    Snowy,
    Plain,
}

impl Kind {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Cut, "#define CUT\n#define NEAR\n#define SNOWY\n"),
        (Self::Near, "#define NEAR\n#define SNOWY\n"),
        (Self::Snowy, "#define SNOWY\n"),
        (Self::Plain, ""),
    ];

    /// For a chunk within `bounds` but for what is cut, with Hero at `player`: x, z, how high he is above the ground.
    fn of((low, high): ([f32; 3], [f32; 3]), player: [f32; 3]) -> Self {
        // His shade falls aside when he jumps, and the ground remembers what he did to it as far as the grid of
        // `physics.rs` reaches.
        let reach = (N as f32 * DX * 0.5 + SNAP).max(1.5 + 1.1 * player[2]);
        let beside = |c: usize, at: f32| (low[c] - at).max(at - high[c]);
        match () {
            _ if beside(0, player[0]).max(beside(2, player[1])) < reach => Self::Near,
            _ if high[1] > 72.0 => Self::Snowy,
            _ => Self::Plain,
        }
    }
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

pub struct LiteBuilder {
    known: String,
    stage: u8,
    strokes: u32,
    easel: Option<Material>,
    ground: Vec<Material>,
    far: Vec<Material>,
    props: Vec<Material>,
}

impl LiteBuilder {
    pub fn new(textures: &TerrainTextures) -> Self {
        Self {
            known: known(textures),
            stage: 0,
            strokes: 0,
            easel: None,
            ground: Vec::with_capacity(4),
            far: Vec::with_capacity(2),
            props: Vec::with_capacity(2),
        }
    }

    /// Compiles at most 1 GLES shader per frame (no `glReadPixels` sync stalls!).
    pub fn step(mut self, meadow: &Meadow, textures: &TerrainTextures) -> Result<Lite, Self> {
        let make = |defines: &str, vertex: &str, fragment: &str| {
            let fragment = format!("{}{}{fragment}", include_str!("meadow.glsl"), include_str!("lite_frag.glsl"));
            Material::with(&format!("{}{defines}", self.known), &format!("{COMMON}{vertex}"), &fragment)
        };
        match self.stage {
            0 => {
                let mixer = Material::new(crate::meadow::COVER_VS, STROKES_FS);
                self.strokes = crate::meadow::painted(512, || {
                    mixer.bind_texture_slot(c"uCarpet", 1, meadow.carpet);
                    mixer.bind_texture_slot(c"uTexMeadow", 2, textures.meadow.id);
                    mixer.bind_texture_slot(c"uTexSnowIce", 3, textures.snow_ice.id);
                    crate::meadow::cover(&mixer);
                });
                crate::gpu::begin();
                self.stage = 1;
                Err(self)
            }
            1 => {
                // `grove.frag` BAKE is the largest shader in the light tier: compile alone in its own frame.
                self.easel = Some(Material::with(
                    "#define BAKE\n",
                    concat!(include_str!("meadow.glsl"), include_str!("grove.vert")),
                    concat!(include_str!("veil.glsl"), include_str!("meadow.glsl"), include_str!("grove.frag")),
                ));
                crate::gpu::begin();
                self.stage = 2;
                Err(self)
            }
            s @ 2..=5 => {
                let (_, defines) = Kind::ALL[(s - 2) as usize];
                self.ground.push(make(defines, include_str!("lite_ground.vert"), include_str!("lite_ground.frag")));
                crate::gpu::begin();
                self.stage = s + 1;
                Err(self)
            }
            s @ 6..=7 => {
                let cut = if s == 6 { "" } else { "#define CUT\n" };
                self.far.push(make(cut, include_str!("lite_far.vert"), include_str!("lite_far.frag")));
                crate::gpu::begin();
                self.stage = s + 1;
                Err(self)
            }
            s @ 8..=9 => {
                let cut = if s == 8 { "" } else { "#define CUT\n" };
                self.props.push(make(cut, include_str!("lite_props.vert"), include_str!("lite_props.frag")));
                crate::gpu::begin();
                self.stage = s + 1;
                Err(self)
            }
            _ => {
                let water = Material::new(
                    &format!("{COMMON}{CREEK}{}", include_str!("lite_water.vert")),
                    &format!("{CREEK}{}", include_str!("lite_water.frag")),
                );
                crate::gpu::begin();
                Ok(Lite {
                    easel: self.easel.take().unwrap(),
                    frame: unsafe { rl::rlLoadFramebuffer() },
                    strokes: self.strokes,
                    ground: self.ground.try_into().ok().unwrap(),
                    far: self.far.try_into().ok().unwrap(),
                    props: self.props.try_into().ok().unwrap(),
                    water,
                })
            }
        }
    }
}

impl Lite {
    pub fn begin_build(textures: &TerrainTextures) -> LiteBuilder {
        LiteBuilder::new(textures)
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
        } else if painting.steps <= STRIPS {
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
        } else {
            lay_copy(painting.id, SIDE, painting.steps - STRIPS);
            if painting.steps == STRIPS + COPIES {
                smoothly(painting.id, rl::RL_TEXTURE_FILTER_LINEAR_MIP_NEAREST, rl::RL_TEXTURE_WRAP_CLAMP);
                painting.ready = true;
                chunk.casters = None;
            }
        }
        painting.steps += 1;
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

/// What never changes about the painted textures, for the shaders to know from the start: the mean colour, and for
/// those laid over things in the valley how many texels lie on a metre, as a power of 2.
fn known(t: &TerrainTextures) -> String {
    let tones = [
        ("MEADOW", t.means[0].unwrap_or_else(|| mean(&t.meadow))),
        ("CLIFF", t.means[1].unwrap_or_else(|| mean(&t.cliff))),
        ("SNOW", t.means[2].unwrap_or_else(|| mean(&t.snow_ice))),
    ]
    .map(|(name, [r, g, b])| format!("#define {name}_TONE vec3({r:.4}, {g:.4}, {b:.4})\n"));
    let fine = [("CLIFF", &t.cliff, 0.14), ("SNOW", &t.snow_ice, 0.16), ("STONE", &t.stone, 0.24), ("WOOD", &t.wood, 0.22)].map(|(name, texture, repeats)| {
        format!("#define {name}_FINE {:.4}\n", (texture.width.max(1) as f32 * repeats).log2())
    });
    tones.concat() + &fine.concat()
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
    /// Gently pre-warms spawn-area ground paintings during the animated loading screen (at most
    /// `BRISKLY` strips or 1 chunk shadow pass per frame so the loading Hero stays rock-solid 60 FPS).
    pub fn paint_prewarm(&mut self, gouache: &GouachePipeline, focus: V) {
        self.paint_inner(gouache, focus, Haste::Hidden, Some(BRISKLY));
    }

    /// Goes on painting the ground around `focus`, nearest chunks first.
    pub fn paint(&mut self, gouache: &GouachePipeline, focus: V, haste: Haste) {
        self.paint_inner(gouache, focus, haste, None);
    }

    fn paint_inner(&mut self, gouache: &GouachePipeline, focus: V, haste: Haste, cap_strips: Option<i32>) {
        let Look::Lite(lite) = &self.look else { return };
        let away = |&(kx, kz): &(i32, i32)| distance_to_chunk(focus, kx, kz);
        let steps = |chunk: &TerrainChunk| chunk.painting.as_ref().map_or(0, |p| p.steps);
        let mut done = 0;
        loop {
            let waiting = || self.chunks.iter().filter(|(_, chunk)| chunk.painting.as_ref().is_none_or(|p| !p.is_done()));
            // The shadows of one chunk lie ready at a time, so what is begun gets finished first.
            let begun = |chunk: &TerrainChunk| steps(chunk) > 0;
            let next = waiting().min_by(|(a, one), (b, other)| begun(other).cmp(&begun(one)).then(away(a).total_cmp(&away(b))));
            let Some((&key, chunk)) = next else { return };
            let missed = waiting().any(|(key, chunk)| away(key) <= IN_PICTURE && chunk.painting().is_none());
            let strips = cap_strips.unwrap_or_else(|| match haste {
                Haste::Still => i32::MAX,
                Haste::Seen if missed => i32::MAX,
                Haste::Seen if waiting().any(|(key, _)| away(key) <= SOON) => BRISKLY,
                Haste::Seen => AT_LEISURE,
                Haste::Hidden => UNSEEN,
            });
            if !goes_on(done, steps(chunk), strips) {
                self.is_ready &= !missed;
                return;
            }
            done += weight(steps(chunk));
            let chunk = self.chunks.get_mut(&key).expect("it was found above");
            let corner = (key.0 as f32 * CHUNK_SIZE, key.1 as f32 * CHUNK_SIZE);
            lite.step(chunk, corner, &self.props, gouache, &self.meadow, &self.textures);
        }
    }

    /// The whole valley in the picture, but for what hides Hero. He is at `player`: x, z, how high above the ground.
    /// `uniforms` are those of the ground, `standing` differ for what stands on it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_lite(
        &self,
        lite: &Lite,
        uniforms: &[(&'static CStr, [f32; 4])],
        standing: &[(&'static CStr, [f32; 4])],
        focus: V,
        player: [f32; 3],
        opening: &Opening,
        works: Option<&Works>,
    ) {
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
        let land = opening.of_land();
        let paint = |pair: &[Material; 2], meshes: &[&Mesh], opening: &Opening, own: &[(&'static CStr, [f32; 4])]| {
            for cut in [true, false] {
                let mut meshes = meshes.iter().filter(|mesh| opening.touches(mesh.bounds.0, mesh.bounds.1) == cut).peekable();
                let material = &pair[cut as usize];
                if meshes.peek().is_some() {
                    ready(material);
                    own.iter().for_each(|&(name, value)| material.set(name, value));
                }
                meshes.for_each(|mesh| material.draw(mesh));
            }
        };
        let sight = Frustum::current();
        let props: Vec<&Mesh> = self.props.iter().chain(self.verges_near(focus, VERGE_VIEW)).filter(|mesh| sight.sees(mesh, WAVES)).collect();
        paint(&lite.props, &props, opening, standing);

        let mut chunks: Vec<_> = self.chunks_near(focus, GROUND_VIEW).filter(|chunk| sight.sees(&chunk.ground, 0.0)).collect();
        let depth = |chunk: &TerrainChunk| chunk.ground.bounds.1[2] + chunk.ground.bounds.1[0] * 0.33;
        // Nearest first, and the creeks before their beds: what is hidden is never painted.
        chunks.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
        let waters: Vec<&Mesh> = chunks.iter().filter_map(|chunk| chunk.water.as_ref()).filter(|water| sight.sees(water, WAVES)).collect();
        let brook: Vec<_> = works.into_iter().flat_map(|works| self.brook.in_sight(works)).collect();
        if !(waters.is_empty() && brook.is_empty()) {
            ready(&lite.water);
            waters.iter().for_each(|water| lite.water.draw(water));
            brook.into_iter().for_each(|(mesh, at)| lite.water.draw_at(mesh, at, 0));
        }
        only_upper_sides(true);
        // The opening touches a chunk or two, but few of their cells. To cut costs the chip more than all else about the
        // ground, so only these get the shader that can.
        let (mut cut, mut rest) = (Vec::new(), Vec::new());
        let mut painted = Vec::new();
        for chunk in &chunks {
            let Some(painting) = chunk.painting() else { continue };
            let (kind, (low, high)) = (Kind::of(chunk.ground.bounds, player), chunk.ground.bounds);
            let mut add = |kind: Kind, some: Option<Range<usize>>| painted.push((kind, &chunk.ground, painting.id, some));
            match &chunk.sheet {
                Some(sheet) if land.touches(low, high) => {
                    let (first, second) = (cut.len(), rest.len());
                    sheet.pick(|at| land.marks(at), Opening::cuts, &mut cut, &mut rest);
                    add(Kind::Cut, Some(first..cut.len()));
                    add(kind, Some(second..rest.len()));
                }
                _ => add(kind, None),
            }
        }
        let corners = (!cut.is_empty()).then(|| [&cut, &rest].map(|some| Corners::new(some)));
        // What the opening may cut comes first here as well, then what lies around Hero.
        painted.sort_by_key(|(kind, ..)| (*kind as usize).min(Kind::Snowy as usize));
        let mut last = None;
        for (kind, mesh, painting, some) in painted {
            let material = &lite.ground[kind as usize];
            if some.as_ref().is_some_and(|some| some.is_empty()) {
                continue;
            }
            if last.replace(kind) != Some(kind) {
                ready(material);
            }
            material.bind_texture_slot(c"uPainting", 1, painting);
            let (low, _) = mesh.bounds;
            material.set(c"uChunk", [low[0], low[2], 0.0, 0.0]);
            match (some, &corners) {
                (Some(some), Some([cut, rest])) => material.draw_some(mesh, if kind == Kind::Cut { cut } else { rest }, some),
                _ => material.draw(mesh),
            }
        }
        let unpainted = chunks.iter().filter(|chunk| chunk.painting().is_none()).map(|chunk| &chunk.ground);
        // The horizon runs on below the chunks. Where a chunk has chunks all around it nobody can look under it,
        // except through the wide opening: there the tile would only stand before the slope Hero walks on.
        let buried = |tile: &Mesh| {
            if !land.is_wide() {
                return false;
            }
            let (low, _) = tile.bounds;
            let [kx, kz] = [low[0], low[2]].map(|v| (v / CHUNK_SIZE).round() as i32);
            let away = (low[0] + CHUNK_SIZE * 0.5 - focus.x).hypot(low[2] + CHUNK_SIZE * 0.5 - focus.z);
            away <= GROUND_VIEW - CHUNK_SIZE * 1.5 && (-1..=1).all(|z| (-1..=1).all(|x| self.chunks.contains_key(&(kx + x, kz + z))))
        };
        let horizon = self.far_horizon.iter().filter(|tile| sight.sees(tile, 0.0) && !buried(tile));
        let far: Vec<&Mesh> = unpainted.chain(horizon).collect();
        paint(&lite.far, &far, &land, &[]);
        only_upper_sides(false);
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
    fn a_painting_is_spread_over_many_frames_and_ready_in_time() {
        // Frames for a whole painting, none of which has more to do than it should
        let frames = |strips: i32| {
            let (mut steps, mut frames) = (0, 0);
            while steps <= STRIPS + COPIES {
                let mut done = 0;
                while steps <= STRIPS + COPIES && goes_on(done, steps, strips) {
                    done += weight(steps);
                    steps += 1;
                }
                assert!(done <= strips.max(BRISKLY), "{done} strips in one frame");
                frames += 1;
            }
            frames
        };
        assert_eq!(frames(AT_LEISURE), 1 + STRIPS + COPIES);
        assert_eq!(frames(BRISKLY), 1 + (STRIPS + COPIES + 1) / 2);
        // Hero runs towards a whole row of three, at 30 frames a second
        const RUN: f32 = 5.03;
        assert!((SOON - IN_PICTURE) / RUN * 30.0 > 3.0 * frames(BRISKLY) as f32);
        // Four chunks can meet in the picture; the clouds do not hide it for long.
        assert!(4 * frames(UNSEEN) <= 12);
    }

    #[test]
    fn ground_gets_the_shader_that_does_no_more_than_it_needs() {
        assert!(Kind::ALL.iter().enumerate().all(|(k, (kind, _))| *kind as usize == k));
        let kind = |x: f32, top: f32, hero: [f32; 3]| {
            Kind::of(([x, top - 4.0, 32.0], [x + CHUNK_SIZE, top, 32.0 + CHUNK_SIZE]), hero)
        };
        let hero = [40.0, 48.0, 0.0];
        assert_eq!([32.0, -32.0].map(|x| kind(x, 10.0, hero)), [Kind::Near, Kind::Plain]);
        assert_eq!([32.0, -32.0].map(|x| kind(x, 90.0, hero)), [Kind::Near, Kind::Snowy]);
        // All of the grid in which the ground remembers him has to be near, and so has his shade, however high he jumps.
        let beyond = |far: f32, high: f32| kind(0.0, 10.0, [CHUNK_SIZE + far, 48.0, high]);
        let grid = N as f32 * DX * 0.5;
        assert_eq!([grid + 0.9, grid + 1.1].map(|far| beyond(far, 0.0)), [Kind::Near, Kind::Plain]);
        assert_eq!(beyond(grid + 1.1, 20.0), Kind::Near);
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
