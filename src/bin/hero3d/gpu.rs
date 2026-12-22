//! A small owner for each uploaded triangle list and its material.
use raylib_sys::{self as rl, Color, Vector3};
use std::ffi::{CStr, CString};

#[derive(Default)]
pub struct Triangles {
    points: Vec<Vector3>,
    colors: Vec<Color>,
    uv: Vec<[f32; 2]>,
    roots: Vec<Vector3>,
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

    pub fn stem(&mut self, point: Vector3, color: Color, root: Vector3, flex: f32) {
        self.roots.push(root);
        self.vertex(point, color, [flex, -1.]);
    }

    pub fn blossom(&mut self, point: Vector3, color: Color, root: Vector3, flex: f32) {
        self.roots.push(root);
        self.vertex(point, color, [flex, -1.5]);
    }

    pub fn pampas(&mut self, point: Vector3, color: Color, root: Vector3, flex: f32) {
        self.roots.push(root);
        self.vertex(point, color, [flex, -2.]);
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

    pub fn flat(&mut self, points: &[Vector3], color: Color) {
        for &p in points {
            self.vertex(p, color, [0., 0.]);
        }
    }

    pub fn upload(mut self) -> Mesh {
        assert_eq!(self.points.len() % 3, 0);
        let mut mesh = rl::Mesh {
            vertexCount: self.points.len() as i32,
            triangleCount: (self.points.len() / 3) as i32,
            vertices: self.points.as_mut_ptr().cast(),
            colors: self.colors.as_mut_ptr().cast(),
            texcoords: self.uv.as_mut_ptr().cast(),
            ..Default::default()
        };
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
        Mesh(mesh)
    }
}

pub struct Mesh(rl::Mesh);

impl Mesh {
    pub fn raw(&self) -> rl::Mesh {
        self.0
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        unsafe { rl::UnloadMesh(self.0) };
    }
}

pub struct Material(rl::Material);

impl Material {
    pub fn new(vertex: &str, fragment: &str) -> Self {
        let header = if cfg!(any(feature = "gizlet-os", target_os = "emscripten")) {
            "#version 300 es\nprecision highp float;\n"
        } else {
            "#version 330\n"
        };
        let vs = CString::new(format!("{header}{vertex}")).unwrap();
        let fs = CString::new(format!("{header}{fragment}")).unwrap();
        unsafe {
            let mut material = rl::LoadMaterialDefault();
            material.shader = rl::LoadShaderFromMemory(vs.as_ptr(), fs.as_ptr());
            assert!(
                material.shader.id != rl::rlGetShaderIdDefault() && material.shader.id > 0,
                "shader failed"
            );
            Self(material)
        }
    }

    /// Material map 2 holds the painted scenery, owned by the film material.
    pub fn with_horizon(self, png: &[u8]) -> Self {
        unsafe {
            let image = rl::LoadImageFromMemory(c".png".as_ptr(), png.as_ptr(), png.len() as i32);
            assert!(rl::IsImageValid(image), "failed to load landscape");
            let texture = rl::LoadTextureFromImage(image);
            rl::UnloadImage(image);
            assert!(texture.id > 0);
            rl::SetTextureFilter(texture, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            rl::SetTextureWrap(texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
            (*self.0.maps.add(2)).texture = texture;
        }
        self
    }

    // The float buffer carries computed simulation values, not artwork.
    // The material owns this texture and releases it in UnloadMaterial.
    pub fn with_fields(self, side: usize) -> Self {
        let mut pixels = vec![[0_f32; 4]; 2 * side * side];
        unsafe {
            let texture = rl::LoadTextureFromImage(rl::Image {
                width: side as i32,
                height: (side * 2) as i32,
                mipmaps: 1,
                data: pixels.as_mut_ptr().cast(),
                format: rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R32G32B32A32 as i32,
            });
            assert!(texture.id > 0);
            rl::SetTextureFilter(texture, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            rl::SetTextureWrap(texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
            (*self.0.maps).texture = texture;
        }
        self
    }

    pub fn fields(&self, samples: &[[f32; 4]]) {
        unsafe {
            let texture = (*self.0.maps).texture;
            assert_eq!(samples.len(), (texture.width * texture.height) as usize);
            rl::UpdateTexture(texture, samples.as_ptr().cast());
        }
    }

    pub fn set(&self, name: &CStr, values: [f32; 4]) {
        unsafe {
            let loc = rl::GetShaderLocation(self.0.shader, name.as_ptr());
            if loc >= 0 {
                rl::SetShaderValue(
                    self.0.shader,
                    loc,
                    values.as_ptr().cast(),
                    rl::ShaderUniformDataType::SHADER_UNIFORM_VEC4 as i32,
                );
            }
        }
    }

    pub fn set_mat(&self, name: &CStr, matrix: rl::Matrix) {
        unsafe {
            let loc = rl::GetShaderLocation(self.0.shader, name.as_ptr());
            if loc >= 0 {
                rl::SetShaderValueMatrix(self.0.shader, loc, matrix);
            }
        }
    }

    pub fn bind_texture_slot(&self, name: &CStr, slot: i32, tex_id: u32) {
        unsafe {
            let loc = rl::GetShaderLocation(self.0.shader, name.as_ptr());
            if loc >= 0 {
                rl::rlActiveTextureSlot(slot);
                rl::rlEnableTexture(tex_id);
                rl::SetShaderValue(
                    self.0.shader,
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
    pub fn sample(&mut self, mesh: &Mesh, texture: rl::Texture2D) {
        unsafe {
            let map = self.0.maps;
            let saved = (*map).texture;
            (*map).texture = texture;
            self.draw(mesh);
            (*map).texture = saved;
        }
    }

    pub fn with_reflections(&mut self, mesh: &Mesh, shadow: rl::Texture2D, reflection: rl::Texture2D) {
        unsafe {
            let map = self.0.maps.add(1);
            let saved = (*map).texture;
            (*map).texture = reflection;
            self.sample(mesh, shadow);
            (*map).texture = saved;
        }
    }

    pub fn draw(&self, mesh: &Mesh) {
        unsafe { rl::DrawMesh(mesh.0, self.0, rl::Matrix::identity()) };
    }

    pub fn draw_raw(&self, mesh: rl::Mesh) {
        unsafe { rl::DrawMesh(mesh, self.0, rl::Matrix::identity()) };
    }
}

impl Drop for Material {
    fn drop(&mut self) {
        unsafe { rl::UnloadMaterial(self.0) };
    }
}
