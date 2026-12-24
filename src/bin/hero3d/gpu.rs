//! A small owner for each uploaded triangle list and its material.
use super::quality;
use raylib_sys::{self as rl, Color, Matrix, Vector3};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    ffi::{c_char, CStr, CString},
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

    /// Joins the points added since the last call, rows of `width`, into one sheet that shares them, and leaves
    /// out every cell that is not wanted. What is joined comes before all loose triangles. The last row is drawn
    /// first: on the ground it is the one nearest to the camera, which hides what follows. Returns how many cells
    /// the sheet has.
    pub fn knit(&mut self, width: usize, wanted: impl Fn(usize, usize) -> bool) -> usize {
        let (first, count, corners) = (self.shared, self.points.len() - self.shared, self.corners.len());
        assert!(count % width == 0 && self.points.len() <= 1 << 16, "{count} points in rows of {width}");
        for j in (0..count / width - 1).rev() {
            for i in (0..width - 1).filter(|&i| wanted(i, j)) {
                let k = (first + j * width + i) as u16;
                let w = width as u16;
                self.corners.extend([k, k + 1, k + w, k + 1, k + w + 1, k + w]);
            }
        }
        self.shared = self.points.len();
        (self.corners.len() - corners) / 6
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

    /// Uploads loose triangles in tiles of `side` metres, so that only those in the picture need be drawn.
    pub fn upload_tiles(self, side: f32) -> Vec<Mesh> {
        assert!(self.corners.is_empty() && self.roots.len() == self.points.len());
        let mut tiles: BTreeMap<(i32, i32), Self> = BTreeMap::new();
        for k in (0..self.points.len()).step_by(3) {
            let at = self.points[k];
            let tile = tiles.entry(((at.x / side).floor() as i32, (at.z / side).floor() as i32)).or_default();
            for k in k..k + 3 {
                tile.lit(self.points[k], self.roots[k], self.colors[k], self.uv[k]);
            }
        }
        tiles.into_values().map(|tile| tile.weld().upload()).collect()
    }

    #[cfg(test)]
    pub fn points(&self) -> &[Vector3] {
        &self.points
    }

    #[cfg(test)]
    pub fn normals(&self) -> &[Vector3] {
        &self.roots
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

    pub fn upload(mut self) -> Mesh {
        let loose = self.points.len() - self.shared;
        assert_eq!(loose % 3, 0);
        let bounds = self.bounds();
        if !self.corners.is_empty() {
            assert!(self.points.len() <= 1 << 16, "{} points are too many to share", self.points.len());
            self.corners.extend((self.shared..self.points.len()).map(|k| k as u16));
        }
        let corners = if self.corners.is_empty() { loose } else { self.corners.len() };
        let mut mesh = rl::Mesh {
            vertexCount: self.points.len() as i32,
            triangleCount: (corners / 3) as i32,
            vertices: self.points.as_mut_ptr().cast(),
            colors: self.colors.as_mut_ptr().cast(),
            texcoords: self.uv.as_mut_ptr().cast(),
            ..Default::default()
        };
        if !self.corners.is_empty() {
            mesh.indices = self.corners.as_mut_ptr();
        }
        if !self.roots.is_empty() {
            assert_eq!(self.points.len(), self.roots.len());
            mesh.normals = self.roots.as_mut_ptr().cast();
        }
        // UploadMesh copies the buffers to GPU memory synchronously. Detach the
        // borrowed CPU pointers before raylib can free them with its allocator.
        unsafe { rl::UploadMesh(&mut mesh, false) };
        mesh.vertices = std::ptr::null_mut();
        mesh.colors = std::ptr::null_mut();
        mesh.normals = std::ptr::null_mut();
        mesh.texcoords = std::ptr::null_mut();
        if !mesh.indices.is_null() {
            // `DrawMesh` only asks whether there are any.
            mesh.indices = std::ptr::NonNull::dangling().as_ptr();
        }
        Mesh { raw: mesh, bounds }
    }
}

pub struct Mesh {
    raw: rl::Mesh,
    pub bounds: ([f32; 3], [f32; 3]),
}

impl Drop for Mesh {
    fn drop(&mut self) {
        self.raw.indices = std::ptr::null_mut();
        unsafe { rl::UnloadMesh(self.raw) };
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
}

impl Material {
    pub fn new(vertex: &str, fragment: &str) -> Self {
        Self::with("", vertex, fragment)
    }

    /// The same with `defines` for the preprocessor before both shaders. They mark as HALF what 16 bits are enough
    /// for: a handheld works out two such numbers in the time of one. WHOLE keeps all bits of a texture.
    pub fn with(defines: &str, vertex: &str, fragment: &str) -> Self {
        let mut header = if cfg!(any(feature = "gizlet-os", target_os = "emscripten")) {
            "#version 300 es\nprecision highp float;\n#define HALF mediump\n#define WHOLE highp\n"
        } else {
            "#version 330\n#define HALF\n#define WHOLE\n"
        }
        .to_string();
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
            Self { raw: material, places: RefCell::default() }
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

    pub fn set(&self, name: &'static CStr, values: [f32; 4]) {
        unsafe {
            let loc = self.place(name);
            if loc >= 0 {
                rl::SetShaderValue(
                    self.raw.shader,
                    loc,
                    values.as_ptr().cast(),
                    rl::ShaderUniformDataType::SHADER_UNIFORM_VEC4 as i32,
                );
            }
        }
    }

    /// Fills the shader's `uniform vec4 uCell[64]`.
    pub fn set_cells(&self, cells: &[[f32; 4]]) {
        assert!(cells.len() <= 64);
        unsafe {
            let loc = self.place(c"uCell");
            let kind = rl::ShaderUniformDataType::SHADER_UNIFORM_VEC4 as i32;
            rl::SetShaderValueV(self.raw.shader, loc, cells.as_ptr().cast(), kind, cells.len() as i32);
        }
    }

    pub fn set_mat(&self, name: &'static CStr, matrix: Matrix) {
        unsafe {
            let loc = self.place(name);
            if loc >= 0 {
                rl::SetShaderValueMatrix(self.raw.shader, loc, matrix);
            }
        }
    }

    pub fn bind_texture_slot(&self, name: &'static CStr, slot: i32, tex_id: u32) {
        unsafe {
            let loc = self.place(name);
            if loc >= 0 {
                rl::rlActiveTextureSlot(slot);
                rl::rlEnableTexture(tex_id);
                rl::SetShaderValue(
                    self.raw.shader,
                    loc,
                    (&slot as *const i32).cast(),
                    rl::ShaderUniformDataType::SHADER_UNIFORM_INT as i32,
                );
                rl::rlActiveTextureSlot(0);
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
        self.draw_raw(mesh.raw);
    }

    pub fn draw_raw(&self, mesh: rl::Mesh) {
        unsafe { rl::DrawMesh(mesh, self.raw, Matrix::identity()) };
    }

    /// Draws `mesh` at `at`, with `texture` as its paint.
    pub fn draw_at(&self, mesh: &Mesh, at: Matrix, texture: u32) {
        unsafe {
            let own = std::mem::replace(&mut (*self.raw.maps).texture.id, texture);
            rl::DrawMesh(mesh.raw, self.raw, at);
            (*self.raw.maps).texture.id = own;
        }
    }
}

impl Drop for Material {
    fn drop(&mut self) {
        unsafe { rl::UnloadMaterial(self.raw) };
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
        Self { id, side }
    }

    pub fn update(&self, texels: &[[u16; 4]]) {
        assert_eq!((self.side * self.side) as usize, texels.len());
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
