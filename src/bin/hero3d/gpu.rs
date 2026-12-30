//! A small owner for each uploaded triangle list and its material.
use super::{
    depot::{self, Corners, Layout, Load, Store},
    quality,
};
use raylib_sys::{self as rl, Color, Matrix, Vector3};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    ffi::{c_char, CStr, CString},
    ops::Range,
    sync::OnceLock,
};

#[derive(Default)]
pub struct Triangles {
    points: Vec<Vector3>,
    colors: Vec<Color>,
    uv: Vec<[f32; 2]>,
    roots: Vec<Vector3>,
    /// Corners of the triangles that share their points; every point after the first `shared` has its own.
    corners: Vec<u16>,
    shared: usize,
}

impl Triangles {
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn vertex(&mut self, point: Vector3, color: Color, uv: [f32; 2]) {
        self.points.push(point);
        self.colors.push(color);
        self.uv.push(uv);
    }

    pub fn lit(&mut self, point: Vector3, normal: Vector3, color: Color, uv: [f32; 2]) {
        self.roots.push(normal);
        self.vertex(point, color, uv);
    }

    #[allow(dead_code)]
    pub fn place(&mut self, pose: super::scene::Placement, y: f32, build: impl FnOnce(&mut Self)) {
        let first = self.points.len();
        let first_n = self.roots.len();
        build(self);
        for p in &mut self.points[first..] {
            (p.x, p.z) = pose.world(p.x, p.z);
            p.y += y;
        }
        // Rotate stored shading normals cleanly to match Placement yaw (without translating!).
        for n in &mut self.roots[first_n..] {
            let (nx, nz) = (n.x, n.z);
            n.x = nx * pose.cos - nz * pose.sin;
            n.z = nx * pose.sin + nz * pose.cos;
        }
    }

    /// Notes for every vertex since `first` how far below it its object stands, at the height `foot`.
    /// The world shaders read that from the colour's alpha.
    pub fn stand_on(&mut self, first: usize, foot: f32) {
        for (p, color) in self.points[first..].iter().zip(&mut self.colors[first..]) {
            color.a = 255 - ((p.y - foot).clamp(0.0, 16.0) / 16.0 * 255.0).round() as u8;
        }
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Triangles that share `points`, three `corners` each. `None` if the lists do not fit together.
    pub fn joined(points: Vec<Vector3>, normals: Vec<Vector3>, uv: Vec<[f32; 2]>, corners: Vec<u16>) -> Option<Self> {
        let count = points.len();
        let fits = normals.len() == count && uv.len() == count && corners.len() % 3 == 0 && corners.iter().all(|&k| (k as usize) < count);
        fits.then(|| Self { colors: vec![Color::WHITE; count], shared: count, points, uv, roots: normals, corners })
    }

    /// Those of the joined triangles all of whose corners are `wanted`, with only the points they need. `None` if there are none.
    pub fn only(&self, wanted: impl Fn(usize) -> bool) -> Option<Self> {
        let mut new = vec![u16::MAX; self.points.len()];
        let mut mine = Self::default();
        for t in self.corners.chunks_exact(3).filter(|t| t.iter().all(|&k| wanted(k as usize))) {
            for &k in t {
                let k = k as usize;
                if new[k] == u16::MAX {
                    new[k] = mine.points.len() as u16;
                    mine.points.push(self.points[k]);
                    mine.colors.push(self.colors[k]);
                    mine.uv.push(self.uv[k]);
                    mine.roots.push(self.roots[k]);
                }
                mine.corners.push(new[k]);
            }
        }
        mine.shared = mine.points.len();
        (!mine.corners.is_empty()).then_some(mine)
    }

    /// Cut across its x into `count` slices of the same length from `from` to `to`, so that something long can bend: each slice is
    /// posed on its own. What lies beyond the ends belongs to the outermost.
    pub fn sliced(&self, from: f32, to: f32, count: usize) -> Vec<Option<Self>> {
        type Corner = (Vector3, Vector3, [f32; 2]);
        let mix = |a: Corner, b: Corner, u: f32| (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u, [0, 1].map(|c| a.2[c] + (b.2[c] - a.2[c]) * u));
        // The part of a flat piece on that side of the cut at `x`
        let part = |all: &[Corner], x: f32, side: f32| -> Vec<Corner> {
            let mut kept = Vec::new();
            for (k, &a) in all.iter().enumerate() {
                let b = all[(k + 1) % all.len()];
                let (p, q) = ((a.0.x - x) * side, (b.0.x - x) * side);
                if p >= 0.0 {
                    kept.push(a);
                }
                if p * q < 0.0 {
                    kept.push(mix(a, b, p / (p - q)));
                }
            }
            kept
        };
        let cut = |k: usize| from + (to - from) * k as f32 / count as f32;
        (0..count)
            .map(|k| {
                let (mut points, mut normals, mut uv, mut corners) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                for t in self.corners.chunks_exact(3) {
                    let mut piece: Vec<Corner> = t.iter().map(|&i| i as usize).map(|i| (self.points[i], self.roots[i], self.uv[i])).collect();
                    if k > 0 {
                        piece = part(&piece, cut(k), 1.0);
                    }
                    if k + 1 < count {
                        piece = part(&piece, cut(k + 1), -1.0);
                    }
                    let first = points.len() as u16;
                    if piece.len() < 3 {
                        continue;
                    }
                    for (p, n, t) in &piece {
                        points.push(*p);
                        normals.push(*n);
                        uv.push(*t);
                    }
                    corners.extend((1..piece.len() as u16 - 1).flat_map(|i| [first, first + i, first + i + 1]));
                }
                Self::joined(points, normals, uv, corners).filter(|slice| !slice.corners.is_empty())
            })
            .collect()
    }

    /// Where the points of the joined triangles lie, to pick some of these later.
    pub fn sheet(&self) -> Sheet {
        assert_eq!(self.shared, self.points.len(), "all of them have to be joined");
        Sheet { points: self.points.clone(), corners: self.corners.clone() }
    }

    /// Joins the points added since the last call, rows of `width`, into one sheet that shares them, and leaves
    /// out every cell that is not wanted. What is joined comes before all loose triangles. The last row is drawn
    /// first: on the ground it is the one nearest to the camera, which hides what follows. Each cell is folded
    /// where it is most level, so that a step running slantwise over the sheet has an even edge and no teeth.
    /// Returns how many cells the sheet has.
    pub fn knit(&mut self, width: usize, wanted: impl Fn(usize, usize) -> bool) -> usize {
        let (first, count, corners) = (self.shared, self.points.len() - self.shared, self.corners.len());
        assert!(count % width == 0 && self.points.len() <= 1 << 16, "{count} points in rows of {width}");
        for j in (0..count / width - 1).rev() {
            for i in (0..width - 1).filter(|&i| wanted(i, j)) {
                let k = (first + j * width + i) as u16;
                let w = width as u16;
                let rise = |a: u16, b: u16| (self.points[a as usize].y - self.points[b as usize].y).abs();
                self.corners.extend(if rise(k, k + w + 1) + 0.001 < rise(k + 1, k + w) {
                    [k, k + 1, k + w + 1, k, k + w + 1, k + w]
                } else {
                    [k, k + 1, k + w, k + 1, k + w + 1, k + w]
                });
            }
        }
        self.shared = self.points.len();
        (self.corners.len() - corners) / 6
    }

    /// The corners of every shared triangle.
    #[cfg(test)]
    pub fn faces(&self) -> impl Iterator<Item = [Vector3; 3]> + '_ {
        self.corners.chunks_exact(3).map(|t| [0, 1, 2].map(|k| self.points[t[k] as usize]))
    }

    /// Puts every point and its normal elsewhere.
    pub fn moved(mut self, place: impl Fn(Vector3, Vector3) -> (Vector3, Vector3)) -> Self {
        for (point, normal) in self.points.iter_mut().zip(&mut self.roots) {
            (*point, *normal) = place(*point, *normal);
        }
        self
    }

    /// The longest side of any triangle.
    pub fn longest_side(&self) -> f32 {
        let far = |a: u16, b: u16| (self.points[a as usize] - self.points[b as usize]).length();
        let sides = self.corners.chunks_exact(3).flat_map(|t| [far(t[0], t[1]), far(t[1], t[2]), far(t[2], t[0])]);
        sides.fold(0.0, f32::max)
    }

    /// Makes loose triangles share every point that is the same in all of them.
    pub fn weld(self) -> Self {
        assert!(self.corners.is_empty() && (self.roots.is_empty() || self.roots.len() == self.points.len()));
        let mut welded = Self::default();
        let mut known: HashMap<[u32; 9], u16> = HashMap::with_capacity(self.points.len() / 2);
        for k in 0..self.points.len() {
            let (p, n, c) = (self.points[k], self.roots.get(k).copied().unwrap_or_default(), self.colors[k]);
            let [u, v] = self.uv[k];
            let key = [p.x, p.y, p.z, n.x, n.y, n.z, u, v].map(f32::to_bits);
            let key = std::array::from_fn(|i| if i < 8 { key[i] } else { u32::from_le_bytes([c.r, c.g, c.b, c.a]) });
            let next = welded.points.len();
            let corner = *known.entry(key).or_insert(next as u16);
            if corner as usize == next {
                assert!(next < 1 << 16, "too many points to share");
                if !self.roots.is_empty() {
                    welded.roots.push(n);
                }
                welded.vertex(p, c, [u, v]);
            }
            welded.corners.push(corner);
        }
        welded.shared = welded.points.len();
        welded
    }

    /// Packs loose triangles into tiles of `side` metres on any core so the main thread only binds VAOs.
    pub fn pack_tiles(self, side: f32) -> Vec<Packed> {
        assert!(self.corners.is_empty() && self.roots.len() == self.points.len());
        let mut tiles: BTreeMap<(i32, i32), Self> = BTreeMap::new();
        for k in (0..self.points.len()).step_by(3) {
            let at = self.points[k];
            let tile = tiles.entry(((at.x / side).floor() as i32, (at.z / side).floor() as i32)).or_default();
            for k in k..k + 3 {
                tile.lit(self.points[k], self.roots[k], self.colors[k], self.uv[k]);
            }
        }
        tiles.into_values().map(|tile| tile.weld().slim()).collect()
    }

    pub fn points(&self) -> &[Vector3] {
        &self.points
    }

    pub fn normals(&self) -> &[Vector3] {
        &self.roots
    }

    pub fn corners(&self) -> &[u16] {
        &self.corners
    }

    #[cfg(not(target_os = "emscripten"))]
    pub fn flat(&mut self, points: &[Vector3], color: Color) {
        for &p in points {
            self.vertex(p, color, [0., 0.]);
        }
    }

    /// The two corners of the box around everything.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        self.points.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(low, high), p| {
            let p = [p.x, p.y, p.z];
            (std::array::from_fn(|c| low[c].min(p[c])), std::array::from_fn(|c| high[c].max(p[c])))
        })
    }

    pub fn upload(self) -> Mesh {
        self.pack().upload()
    }

    /// Everything as it is, laid out for the graphics card. On any core.
    pub fn pack(self) -> Packed {
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Point([f32; 3], [f32; 2], [f32; 3], [u8; 4]);
        self.laid_out(&depot::WHOLE, Point)
    }

    /// The same in two thirds of the room: enough for all but a texture that has to fit to the texel.
    pub fn slim(self) -> Packed {
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Point([f32; 3], [u16; 2], u32, [u8; 4]);
        self.laid_out(&depot::SLIM, |at, uv, normal, colour| Point(at, uv.map(half), depot::tenths(normal), colour))
    }

    fn laid_out<T: Copy>(mut self, layout: &'static Layout, point: impl Fn([f32; 3], [f32; 2], [f32; 3], [u8; 4]) -> T) -> Packed {
        let loose = self.points.len() - self.shared;
        assert_eq!(loose % 3, 0);
        assert!(self.roots.is_empty() || self.roots.len() == self.points.len());
        if !self.corners.is_empty() {
            assert!(self.points.len() <= 1 << 16, "{} points are too many to share", self.points.len());
            self.corners.extend((self.shared..self.points.len()).map(|k| k as u16));
        }
        let points = (0..self.points.len()).map(|k| {
            let (p, c) = (self.points[k], self.colors[k]);
            let normal = self.roots.get(k).map_or([0.0, 0.0, 1.0], |n| [n.x, n.y, n.z]);
            point([p.x, p.y, p.z], self.uv[k], normal, [c.r, c.g, c.b, c.a])
        });
        Packed { load: Load::new(layout, points, &self.corners), bounds: self.bounds() }
    }

    /// Nothing but where the triangles are: the sun asks no more of what throws a shadow.
    pub fn shape(self) -> Packed {
        assert!(self.corners.is_empty());
        let mut points: Vec<[f32; 3]> = Vec::new();
        let mut known: HashMap<[u32; 3], u16> = HashMap::with_capacity(self.points.len() / 4);
        let mut corners: Vec<u16> = Vec::with_capacity(self.points.len());
        for three in self.points.chunks_exact(3) {
            let [a, b, c] = [three[0], three[1], three[2]].map(|p| {
                let at = [p.x, p.y, p.z];
                *known.entry(at.map(f32::to_bits)).or_insert_with(|| {
                    assert!(points.len() < 1 << 16, "too many points to share");
                    points.push(at);
                    (points.len() - 1) as u16
                })
            });
            if a != b && b != c && c != a {
                corners.extend([a, b, c]);
            }
        }
        Packed { load: Load::new(&depot::SHAPE, points.into_iter(), &corners), bounds: self.bounds() }
    }
}

/// The triangles of a mesh that lies on the graphics card, kept on this side so that each picture can draw some of them
/// in another way than the rest.
pub struct Sheet {
    points: Vec<Vector3>,
    corners: Vec<u16>,
}

impl Sheet {
    /// Adds the corners of all cells, two triangles each, either to `picked` or to `rest`. What a point is like is told
    /// by the bits that `marks` gives it, and `wanted` gets all bits that any corner of a cell has.
    pub fn pick(&self, marks: impl Fn(Vector3) -> u8, wanted: impl Fn(u8) -> bool, picked: &mut Vec<u16>, rest: &mut Vec<u16>) {
        let marks: Vec<u8> = self.points.iter().map(|&at| marks(at)).collect();
        for cell in self.corners.chunks_exact(6) {
            let all = cell.iter().fold(0, |all, &k| all | marks[k as usize]);
            if wanted(all) { &mut *picked } else { &mut *rest }.extend_from_slice(cell);
        }
    }
}

/// A mesh as the graphics card will take it.
pub struct Packed {
    load: Load,
    bounds: ([f32; 3], [f32; 3]),
}

impl Packed {
    /// Needs the window.
    pub fn upload(self) -> Mesh {
        Mesh { store: self.load.upload(), bounds: self.bounds }
    }
}

pub struct Mesh {
    store: Store,
    pub bounds: ([f32; 3], [f32; 3]),
}

/// What raylib gathers up before it draws it: balls, ribbons, the HUD.
///
/// raylib lays it into one of a ring of buffers and goes on to the next whenever blending, camera or target change,
/// even if there was nothing to draw. Writing into a buffer that the GPU has yet to read means waiting for the GPU,
/// and the ring of Gizlet OS was through after a single picture. A picture takes 10 to 16 turns, so this ring lasts
/// for the four or five that can wait in line.
pub struct Gatherer(*mut rl::rlRenderBatch);

thread_local! {
    static GATHERED: Cell<*const rl::rlRenderBatch> = const { Cell::new(std::ptr::null()) };
}

impl Gatherer {
    const BUFFERS: i32 = 80;
    const QUADS: i32 = 512;

    /// Needs the window. raylib's own ring takes over again when this is dropped.
    pub fn new() -> Self {
        let ring = unsafe {
            // raylib binds normals too, for which its own shader has no slot. A browser complains about that, buffer by
            // buffer. So the shader gets one for the moment, as raylib has it for its own ring.
            let normal = rl::rlGetShaderLocsDefault().add(rl::rlShaderLocationIndex::RL_SHADER_LOC_VERTEX_NORMAL as usize);
            let none = *normal;
            if cfg!(target_os = "emscripten") {
                *normal = rl::RL_DEFAULT_SHADER_ATTRIB_LOCATION_NORMAL as i32;
            }
            let ring = rl::rlLoadRenderBatch(Self::BUFFERS, Self::QUADS);
            *normal = none;
            ring
        };
        let batch = Box::into_raw(Box::new(ring));
        unsafe { rl::rlSetRenderBatchActive(batch) };
        GATHERED.set(batch);
        Self(batch)
    }
}

impl Drop for Gatherer {
    fn drop(&mut self) {
        GATHERED.set(std::ptr::null());
        unsafe {
            rl::rlSetRenderBatchActive(std::ptr::null_mut());
            rl::rlUnloadRenderBatch(*Box::from_raw(self.0));
        }
    }
}

/// Draws what raylib has gathered up, if anything. To be called before anything else is drawn, or drawn differently.
pub fn flush() {
    let batch = GATHERED.get();
    unsafe {
        if batch.is_null() || (*batch).drawCounter > 1 || (*(*batch).draws).vertexCount > 0 {
            rl::rlDrawRenderBatchActive();
        }
    }
}

/// Nobody looks at the depth of a picture once it is done. A handheld's GPU works on the picture tile by tile in a
/// memory of its own, and told so it need not write the depth out into the memory that everything shares.
/// To be called while the picture's render target is still in use.
pub fn forget_depth() {
    #[cfg(feature = "gizlet-os")]
    {
        type Invalidate = unsafe extern "C" fn(target: u32, count: i32, attachments: *const u32);
        static INVALIDATE: std::sync::OnceLock<Option<Invalidate>> = std::sync::OnceLock::new();
        const FRAMEBUFFER: u32 = 0x8D40;
        const DEPTH: u32 = 0x8D00;
        unsafe {
            // Part of OpenGL ES 3.0
            let invalidate = INVALIDATE.get_or_init(|| std::mem::transmute(rl::rlGetProcAddress(c"glInvalidateFramebuffer".as_ptr())));
            if let Some(invalidate) = invalidate {
                invalidate(FRAMEBUFFER, 1, &DEPTH);
            }
        }
    }
}

/// Lets the graphics chip begin with all it has been told so far.
pub fn begin() {
    flush();
    #[cfg(feature = "gizlet-os")]
    {
        static FLUSH: std::sync::OnceLock<Option<unsafe extern "C" fn()>> = std::sync::OnceLock::new();
        unsafe {
            if let Some(flush) = FLUSH.get_or_init(|| std::mem::transmute(rl::rlGetProcAddress(c"glFlush".as_ptr()))) {
                flush();
            }
        }
    }
}

/// The five planes that bound the picture and its near side.
pub struct Frustum([[f32; 4]; 5]);

impl Frustum {
    pub fn of(mvp: &Matrix) -> Self {
        let m = mvp;
        let rows = [[m.m0, m.m4, m.m8, m.m12], [m.m1, m.m5, m.m9, m.m13], [m.m2, m.m6, m.m10, m.m14], [m.m3, m.m7, m.m11, m.m15]];
        let plane = |row: usize, sign: f32| {
            let p: [f32; 4] = std::array::from_fn(|c| rows[3][c] + sign * rows[row][c]);
            let long = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            p.map(|v| v / long)
        };
        Self([plane(0, 1.0), plane(0, -1.0), plane(1, 1.0), plane(1, -1.0), plane(2, 1.0)])
    }

    /// What the 3D camera in use sees.
    pub fn current() -> Self {
        Self::of(&view_projection())
    }

    /// Whether any part of the box between `low` and `high` may be in the picture.
    pub fn holds(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        self.0.iter().all(|p| {
            let best = |c: usize| (p[c] * low[c]).max(p[c] * high[c]);
            best(0) + best(1) + best(2) + p[3] >= 0.0
        })
    }

    /// Whether any part of a mesh whose points move by up to `slack` metres may be in the picture.
    pub fn sees(&self, mesh: &Mesh, slack: f32) -> bool {
        let (low, high) = mesh.bounds;
        self.holds(low.map(|v| v - slack), high.map(|v| v + slack))
    }

    pub fn holds_ball(&self, at: Vector3, radius: f32) -> bool {
        self.0.iter().all(|p| p[0] * at.x + p[1] * at.y + p[2] * at.z + p[3] >= -radius)
    }
}

/// The matrix of the 3D camera in use.
pub fn view_projection() -> Matrix {
    unsafe { rl::MatrixMultiply(rl::rlGetMatrixModelview(), rl::rlGetMatrixProjection()) }
}

pub struct Material {
    raw: rl::Material,
    /// Where the shader keeps each parameter. Names are literals, so their address tells them apart.
    places: RefCell<Vec<(*const c_char, i32)>>,
    /// What it was told last for each of these places. The driver would take the same number again for a new one.
    told: RefCell<Vec<(i32, [f32; 16])>>,
}

impl Material {
    pub fn new(vertex: &str, fragment: &str) -> Self {
        Self::with("", vertex, fragment)
    }

    /// The same with `defines` for the preprocessor before both shaders. They mark as HALF what 16 bits are enough
    /// for: a handheld works out two such numbers in the time of one. WHOLE keeps all bits of a texture.
    ///
    /// EACH hands a number that is the same for the whole mesh from the vertex to the pixel shader. It makes it look
    /// like the vertex's own: what a driver knows to be the same for every pixel it may work out in the pixel shader
    /// after all, or build into it, and then compile that again whenever the number changes.
    pub fn with(defines: &str, vertex: &str, fragment: &str) -> Self {
        let mut header = if cfg!(any(feature = "gizlet-os", target_os = "emscripten")) {
            "#version 300 es\nprecision highp float;\n#define HALF mediump\n#define WHOLE highp\n"
        } else {
            "#version 330\n#define HALF\n#define WHOLE\n"
        }
        .to_string();
        header += "#define EACH(v) ((v) * step(-1.0e9, vertexPosition.x))\n";
        if quality::lite() {
            header += "#define LITE\n";
        }
        header += defines;
        let vs = CString::new(format!("{header}{vertex}")).unwrap();
        let fs = CString::new(format!("{header}{fragment}")).unwrap();
        unsafe {
            let mut material = rl::LoadMaterialDefault();
            material.shader = rl::LoadShaderFromMemory(vs.as_ptr(), fs.as_ptr());
            assert!(
                material.shader.id != rl::rlGetShaderIdDefault() && material.shader.id > 0,
                "shader failed"
            );
            Self { raw: material, places: RefCell::default(), told: RefCell::default() }
        }
    }

    fn place(&self, name: &'static CStr) -> i32 {
        let mut places = self.places.borrow_mut();
        if let Some(&(_, at)) = places.iter().find(|p| p.0 == name.as_ptr()) {
            return at;
        }
        let at = unsafe { rl::GetShaderLocation(self.raw.shader, name.as_ptr()) };
        places.push((name.as_ptr(), at));
        at
    }

    /// Material map 2 holds the painted scenery, owned by the film material.
    #[cfg(not(target_os = "emscripten"))]
    pub fn with_horizon(self, png: &[u8]) -> Self {
        unsafe {
            let image = rl::LoadImageFromMemory(c".png".as_ptr(), png.as_ptr(), png.len() as i32);
            assert!(rl::IsImageValid(image), "failed to load landscape");
            let texture = rl::LoadTextureFromImage(image);
            rl::UnloadImage(image);
            assert!(texture.id > 0);
            rl::SetTextureFilter(texture, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            rl::SetTextureWrap(texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
            (*self.raw.maps.add(2)).texture = texture;
        }
        self
    }

    pub fn id(&self) -> u32 {
        self.raw.shader.id
    }

    /// Whether `values` are new to the parameter at `place`. From then on they are not.
    fn is_news(&self, place: i32, values: &[f32]) -> bool {
        let mut new = [0.0; 16];
        new[..values.len()].copy_from_slice(values);
        let mut told = self.told.borrow_mut();
        match told.iter_mut().find(|(at, _)| *at == place) {
            Some((_, old)) if old.map(f32::to_bits) == new.map(f32::to_bits) => false,
            Some((_, old)) => {
                *old = new;
                true
            }
            None => {
                told.push((place, new));
                true
            }
        }
    }

    pub fn set(&self, name: &'static CStr, values: [f32; 4]) {
        let loc = self.place(name);
        if loc >= 0 && self.is_news(loc, &values) {
            self.set_row(name, &[values]);
        }
    }

    /// Fills a `uniform vec4 name[…]`.
    pub fn set_row(&self, name: &'static CStr, row: &[[f32; 4]]) {
        let kind = rl::ShaderUniformDataType::SHADER_UNIFORM_VEC4 as i32;
        unsafe {
            rl::rlEnableShader(self.id());
            rl::rlSetUniform(self.place(name), row.as_ptr().cast(), kind, row.len() as i32);
        }
    }

    pub fn set_mat(&self, name: &'static CStr, matrix: Matrix) {
        let loc = self.place(name);
        let m = &matrix;
        // In the order of the fields: it only has to tell one matrix from another.
        let all = [m.m0, m.m4, m.m8, m.m12, m.m1, m.m5, m.m9, m.m13, m.m2, m.m6, m.m10, m.m14, m.m3, m.m7, m.m11, m.m15];
        if loc >= 0 && self.is_news(loc, &all) {
            unsafe {
                rl::rlEnableShader(self.id());
                rl::rlSetUniformMatrix(loc, matrix);
            }
        }
    }

    pub fn bind_texture_slot(&self, name: &'static CStr, slot: i32, tex_id: u32) {
        let loc = self.place(name);
        if loc < 0 {
            return;
        }
        unsafe {
            rl::rlActiveTextureSlot(slot);
            rl::rlEnableTexture(tex_id);
            rl::rlActiveTextureSlot(0);
            if self.is_news(loc, &[slot as f32]) {
                rl::rlEnableShader(self.id());
                rl::rlSetUniform(loc, (&slot as *const i32).cast(), rl::ShaderUniformDataType::SHADER_UNIFORM_INT as i32, 1);
            }
        }
    }

    // Render targets are borrowed for one draw. The material still owns
    // only the original albedo texture when it is dropped.
    #[cfg(not(target_os = "emscripten"))]
    pub fn sample(&mut self, mesh: &Mesh, texture: rl::Texture2D) {
        unsafe {
            let map = self.raw.maps;
            let saved = (*map).texture;
            (*map).texture = texture;
            self.draw(mesh);
            (*map).texture = saved;
        }
    }

    #[cfg(not(target_os = "emscripten"))]
    pub fn with_reflections(&mut self, mesh: &Mesh, shadow: rl::Texture2D, reflection: rl::Texture2D) {
        unsafe {
            let map = self.raw.maps.add(1);
            let saved = (*map).texture;
            (*map).texture = reflection;
            self.sample(mesh, shadow);
            (*map).texture = saved;
        }
    }

    pub fn draw(&self, mesh: &Mesh) {
        self.draw_loose(&mesh.store);
    }

    /// The same for triangles whose bounds nobody asks for.
    pub fn draw_loose(&self, triangles: &Store) {
        self.prepare(Matrix::identity(), self.paint());
        triangles.draw();
        Store::done();
    }

    /// Draws the triangles between the points of `mesh` whose `corners` lie at `range`.
    pub fn draw_some(&self, mesh: &Mesh, corners: &Corners, range: Range<usize>) {
        self.prepare(Matrix::identity(), self.paint());
        mesh.store.draw_some(corners, range);
        Store::done();
    }

    /// Draws `mesh` at `at`, with `texture` as its paint.
    pub fn draw_at(&self, mesh: &Mesh, at: Matrix, texture: u32) {
        self.prepare(at, texture);
        mesh.store.draw();
        Store::done();
    }

    fn paint(&self) -> u32 {
        unsafe { (*self.raw.maps).texture.id }
    }

    /// The parameters have the names that raylib gives them.
    fn prepare(&self, at: Matrix, texture: u32) {
        unsafe {
            let at = rl::MatrixMultiply(at, rl::rlGetMatrixTransform());
            self.set_mat(c"matModel", at);
            self.set_mat(c"mvp", rl::MatrixMultiply(rl::MatrixMultiply(at, rl::rlGetMatrixModelview()), rl::rlGetMatrixProjection()));
            let more = |map: usize| (*self.raw.maps.add(map)).texture.id;
            for (slot, name, id) in [(0, c"texture0", texture), (1, c"texture1", more(1)), (2, c"texture2", more(2))] {
                if id > 0 {
                    self.bind_texture_slot(name, slot, id);
                }
            }
            rl::rlEnableShader(self.id());
        }
    }
}

impl Drop for Material {
    fn drop(&mut self) {
        unsafe { rl::UnloadMaterial(self.raw) };
    }
}

/// The mean colour of a texture that has been shrunk down to a single texel.
pub fn mean(texture: &rl::Texture2D) -> [f32; 3] {
    unsafe {
        let frame = rl::rlLoadFramebuffer();
        let (colour, plain) = (rl::rlFramebufferAttachType::RL_ATTACHMENT_COLOR_CHANNEL0 as i32, rl::rlFramebufferAttachTextureType::RL_ATTACHMENT_TEXTURE2D as i32);
        rl::rlFramebufferAttach(frame, texture.id, colour, plain, texture.mipmaps.max(1) - 1);
        rl::rlEnableFramebuffer(frame);
        let texel = rl::rlReadScreenPixels(1, 1);
        rl::rlDisableFramebuffer();
        rl::rlUnloadFramebuffer(frame);
        let tone = [0, 1, 2].map(|c| *texel.add(c) as f32 / 255.0);
        rl::MemFree(texel.cast());
        tone
    }
}

pub fn smoothly(texture: u32, min_filter: u32, wrap: u32) {
    unsafe {
        for (what, how) in [
            (rl::RL_TEXTURE_MIN_FILTER, min_filter),
            (rl::RL_TEXTURE_MAG_FILTER, rl::RL_TEXTURE_FILTER_LINEAR),
            (rl::RL_TEXTURE_WRAP_S, wrap),
            (rl::RL_TEXTURE_WRAP_T, wrap),
        ] {
            rl::rlTextureParameters(texture, what as i32, how as i32);
        }
    }
}

/// The parts of OpenGL that raylib keeps to itself. Browsers offer them to nobody else.
struct Copier {
    shrink: unsafe extern "C" fn(i32, i32, i32, i32, i32, i32, i32, i32, u32, u32),
    limit: unsafe extern "C" fn(u32, u32, i32),
}

fn copier() -> Option<&'static Copier> {
    static COPIER: std::sync::OnceLock<Option<Copier>> = std::sync::OnceLock::new();
    if cfg!(target_os = "emscripten") {
        return None;
    }
    let find = || unsafe {
        let (shrink, limit): (Option<_>, Option<_>) =
            (std::mem::transmute(rl::rlGetProcAddress(c"glBlitFramebuffer".as_ptr())), std::mem::transmute(rl::rlGetProcAddress(c"glTexParameteri".as_ptr())));
        Some(Copier { shrink: shrink?, limit: limit? })
    };
    COPIER.get_or_init(find).as_ref()
}

/// Room for a square picture to be painted on the graphics card and, beneath it, for `copies` of it, each half as wide
/// as the one before.
pub fn canvas(side: i32, copies: i32) -> u32 {
    const TEXTURE: u32 = 0x0DE1; // GL_TEXTURE_2D
    const LAST_LEVEL: u32 = 0x813D; // GL_TEXTURE_MAX_LEVEL
    let format = rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32;
    let copier = copier();
    unsafe {
        let id = rl::rlLoadTexture(std::ptr::null(), side, side, format, if copier.is_some() { 1 + copies } else { 1 });
        assert!(id > 0, "no room for a picture");
        if let Some(copier) = copier {
            rl::rlEnableTexture(id);
            (copier.limit)(TEXTURE, LAST_LEVEL, copies);
            rl::rlDisableTexture();
        }
        id
    }
}

/// Lays down copy number `copy` of a `canvas`, made of the one before. All copies at once would hold up a handheld for
/// a third of a picture, but in a browser they come with the first.
pub fn lay_copy(canvas: u32, side: i32, copy: i32) {
    const READ: u32 = 0x8CA8; // GL_READ_FRAMEBUFFER
    const DRAW: u32 = 0x8CA9; // GL_DRAW_FRAMEBUFFER
    unsafe {
        if let Some(copier) = copier() {
            let (colour, plain) = (rl::rlFramebufferAttachType::RL_ATTACHMENT_COLOR_CHANNEL0 as i32, rl::rlFramebufferAttachTextureType::RL_ATTACHMENT_TEXTURE2D as i32);
            let [from, to] = [copy - 1, copy].map(|level| {
                let frame = rl::rlLoadFramebuffer();
                rl::rlFramebufferAttach(frame, canvas, colour, plain, level);
                frame
            });
            rl::rlBindFramebuffer(READ, from);
            rl::rlBindFramebuffer(DRAW, to);
            let (big, small) = (side >> (copy - 1), side >> copy);
            (copier.shrink)(0, 0, big, big, 0, 0, small, small, 0x4000, rl::RL_TEXTURE_FILTER_LINEAR); // GL_COLOR_BUFFER_BIT
            rl::rlDisableFramebuffer();
            rl::rlUnloadFramebuffer(from);
            rl::rlUnloadFramebuffer(to);
        } else if copy == 1 {
            let mut all = 1;
            rl::rlGenTextureMipmaps(canvas, side, side, rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32, &mut all);
        }
    }
}

/// Whether sheets made by `Triangles::knit` are left out where they show their underside.
pub fn only_upper_sides(on: bool) {
    unsafe {
        let hidden = if on { rl::rlCullMode::RL_CULL_FACE_FRONT } else { rl::rlCullMode::RL_CULL_FACE_BACK };
        rl::rlSetCullFace(hidden as i32);
        if on { rl::rlEnableBackfaceCulling() } else { rl::rlDisableBackfaceCulling() }
    }
}

/// Random numbers, one per texel of a square of 256, for the smooth noise of the light tier.
pub fn grain() -> u32 {
    static GRAIN: OnceLock<u32> = OnceLock::new();
    *GRAIN.get_or_init(|| {
        let mut rng = super::scene::Rng(0x2c1b_3c6d);
        let texels: Vec<u8> = (0..256 * 256).map(|_| (rng.next() * 255.99) as u8).collect();
        let format = rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_GRAYSCALE as i32;
        let id = unsafe { rl::rlLoadTexture(texels.as_ptr().cast(), 256, 256, format, 1) };
        smoothly(id, rl::RL_TEXTURE_FILTER_LINEAR, rl::RL_TEXTURE_WRAP_REPEAT);
        id
    })
}

/// The 16-bit float next to `v`.
pub fn half(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let size = v.abs().min(65504.0);
    if size < 6.1035e-5 {
        return sign | (size * 16777216.0).round() as u16; // below the smallest normal number
    }
    // Rounding may carry into the exponent, which is just the next number up.
    let bits = size.to_bits() + 0x1000;
    sign | ((bits >> 13) - (112 << 10)) as u16
}

/// Four numbers per texel for the shaders to look up, as half floats: OpenGL ES 3 blends between those, but
/// not between full floats.
pub struct Texels {
    pub id: u32,
    side: i32,
    /// What the graphics card has
    there: RefCell<Vec<[u16; 4]>>,
}

impl Texels {
    const FORMAT: i32 = rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R16G16B16A16 as i32;

    /// A square of `texels`.
    pub fn new(texels: &[[u16; 4]], wrap: u32) -> Self {
        let side = texels.len().isqrt() as i32;
        assert_eq!((side * side) as usize, texels.len());
        let id = unsafe { rl::rlLoadTexture(texels.as_ptr().cast(), side, side, Self::FORMAT, 1) };
        assert!(id > 0, "no texture of half floats");
        smoothly(id, rl::RL_TEXTURE_FILTER_LINEAR, wrap);
        Self { id, side, there: RefCell::new(texels.to_vec()) }
    }

    pub fn update(&self, texels: &[[u16; 4]]) {
        assert_eq!((self.side * self.side) as usize, texels.len());
        let mut there = self.there.borrow_mut();
        if there[..] == *texels {
            return;
        }
        there.copy_from_slice(texels);
        unsafe { rl::rlUpdateTexture(self.id, 0, 0, self.side, self.side, Self::FORMAT, texels.as_ptr().cast()) };
    }
}

impl Drop for Texels {
    fn drop(&mut self) {
        unsafe { rl::rlUnloadTexture(self.id) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gouache, hud};

    /// A number that is the same for all pixels is worked out again for each of them, and some drivers even compile
    /// the shader again when it changes (`quality::tune_driver`). So the light tier has such numbers made
    /// ready by the program or the vertex shader. The few that are left meet what differs from pixel to pixel at
    /// once, and none decides alone which way a shader goes.
    #[test]
    fn pixel_shaders_of_the_light_tier_get_their_numbers_ready_made() {
        let shaders: [(&str, &str, &[&str]); 13] = [
            ("lite_frag.glsl", include_str!("lite_frag.glsl"), &["uVeilHero", "uVeilSlope", "uVeilWindow"]),
            ("lite_ground.frag", include_str!("lite_ground.frag"), &[]),
            ("lite_props.frag", include_str!("lite_props.frag"), &[]),
            ("lite_far.frag", include_str!("lite_far.frag"), &[]),
            ("lite_water.frag", include_str!("lite_water.frag"), &[]),
            ("creek.glsl", include_str!("creek.glsl"), &[]),
            ("lite_actor.frag", include_str!("lite_actor.frag"), &["uEye", "uGloss"]),
            ("meadow.frag", include_str!("meadow.frag"), &[]),
            ("vfx.frag", include_str!("vfx.frag"), &[]),
            ("waterfall.frag", include_str!("waterfall.frag"), &["camPos"]),
            ("MAP_FOG_FS", hud::MAP_FOG_FS, &[]),
            ("PROP_LITE_FS", gouache::PROP_LITE_FS, &[]),
            ("POST_LITE_FS", gouache::POST_LITE_FS, &[]),
        ];
        for (name, source, known) in shaders {
            let code: String = source.lines().map(|line| line.split("//").next().unwrap().to_string() + "\n").collect();
            let numbers: Vec<&str> = code
                .lines()
                .filter_map(|line| line.trim().strip_prefix("uniform ")?.strip_suffix(';'))
                .filter(|kind| !kind.contains("sampler"))
                .map(|kind| kind.rsplit(' ').next().unwrap())
                .collect();
            assert_eq!(numbers, known, "{name}: what is new here is better made ready in the vertex shader");
            for choice in code.split("if (").skip(1) {
                let mut open = 1;
                let end = choice.find(|c| {
                    open += (c == '(') as i32 - (c == ')') as i32;
                    open == 0
                });
                let choice = &choice[..end.unwrap()];
                assert!(!numbers.iter().any(|number| choice.contains(number)), "{name}: if ({choice})");
            }
        }
    }

    #[test]
    fn half_floats_keep_ten_bits() {
        for (v, bits) in [(0.0, 0), (1.0, 0x3c00), (-2.0, 0xc000), (0.5, 0x3800), (65504.0, 0x7bff), (1.0e6, 0x7bff)] {
            assert_eq!(half(v), bits, "{v}");
        }
        assert_eq!(half(0.1), 0x2e66);
        assert_eq!(half(2.0 - 1e-7), 0x4000);
        assert_eq!(half(5.9604645e-8), 1);
    }

    #[test]
    fn a_sheet_falls_into_the_picked_cells_and_the_rest() {
        let mut points = Triangles::default();
        (0..12).for_each(|k| points.vertex(Vector3::new((k % 4) as f32, 0.0, (k / 4) as f32), Color::WHITE, [0.0; 2]));
        points.knit(4, |_, _| true);
        let sheet = points.sheet();
        let (mut picked, mut rest) = (Vec::new(), Vec::new());
        // The cells on both sides of a line
        sheet.pick(|at| if at.x < 1.5 { 1 } else { 2 }, |marks| marks == 3, &mut picked, &mut rest);
        assert_eq!((picked.len(), rest.len()), (2 * 6, 4 * 6));
        assert!(picked.iter().all(|k| [1, 2].contains(&(k % 4))), "{picked:?}");
        let sorted = |mut corners: Vec<u16>| {
            corners.sort_unstable();
            corners
        };
        assert_eq!(sorted([picked, rest].concat()), sorted(sheet.corners), "no cell is lost or drawn twice");
    }

    #[test]
    fn joined_points_make_the_same_triangles_as_loose_ones() {
        let point = |k: usize| Vector3::new((k % 4) as f32, (k * k % 5) as f32, (k / 4) as f32);
        let mut sheet = Triangles::default();
        (0..12).for_each(|k| sheet.vertex(point(k), Color::WHITE, [0.0; 2]));
        assert_eq!(sheet.knit(4, |_, _| true), 3 * 2);
        assert_eq!(sheet.corners.len(), 3 * 2 * 6, "two triangles in each cell");
        let area: f32 = sheet.corners.chunks(3).map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|k| sheet.points[k as usize]);
            ((b.x - a.x) * (c.z - a.z) - (b.z - a.z) * (c.x - a.x)).abs() * 0.5
        }).sum();
        assert_eq!(area, 6.0, "seen from above they cover the sheet once");
        assert_eq!(sheet.bounds(), ([0.0, 0.0, 0.0], [3.0, 4.0, 2.0]));
        (0..12).for_each(|k| sheet.vertex(point(k), Color::WHITE, [0.0; 2]));
        assert_eq!(sheet.knit(4, |i, j| i == j), 2);
        assert_eq!(sheet.corners[36..42], [17, 18, 21, 18, 22, 21], "a second sheet has points of its own, its last row comes first");
    }

    #[test]
    fn welded_triangles_keep_their_corners() {
        let point = |k: usize| Vector3::new((k % 3) as f32, 0.0, (k / 3) as f32);
        let mut loose = Triangles::default();
        for k in [0, 1, 3, 1, 4, 3] {
            loose.lit(point(k), Vector3::new(0.0, 1.0, 0.0), Color::WHITE, [0.0; 2]);
        }
        loose.lit(point(0), Vector3::new(1.0, 0.0, 0.0), Color::WHITE, [0.0; 2]);
        let corners: Vec<_> = loose.points.clone();
        let welded = loose.weld();
        assert_eq!(welded.points.len(), 5, "a point with another normal stays apart");
        let again: Vec<_> = welded.corners.iter().map(|&k| welded.points[k as usize]).collect();
        assert_eq!(again, corners);
    }

    #[test]
    fn only_what_is_in_front_of_the_camera_is_in_sight() {
        let (eye, target) = (Vector3::new(4.4, 10.6, 13.5), Vector3::new(0.0, 0.0, 0.0));
        let view = unsafe {
            let look = rl::MatrixLookAt(eye, target, Vector3::new(0.0, 1.0, 0.0));
            Frustum::of(&rl::MatrixMultiply(look, rl::MatrixPerspective(0.38, 1.6, 1.0, 620.0)))
        };
        assert!(view.holds_ball(target, 0.1) && view.holds([-1.0; 3], [1.0; 3]));
        assert!(!view.holds_ball(Vector3::new(40.0, 0.0, 0.0), 1.0), "far to the right");
        assert!(view.holds_ball(Vector3::new(40.0, 0.0, 0.0), 40.0), "too big to miss");
        assert!(!view.holds_ball(eye * 2.0, 1.0) && !view.holds([8.0, 20.0, 26.0], [9.0, 22.0, 28.0]), "behind the camera");
    }
}
