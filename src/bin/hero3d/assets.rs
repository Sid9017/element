//! The files that come with the game: beside the program in a package, in the source tree otherwise.
use super::jobs;
use raylib_sys::{self as rl, Texture2D};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// The folder that holds them all, if they came along.
fn folder() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    let found = FOLDER.get_or_init(|| {
        #[cfg(target_os = "emscripten")]
        super::page::unpack_assets();
        // Gizlet names the folder of the package it started.
        let package = std::env::var_os("GIZLET_APP_DIR").map(PathBuf::from);
        let program = std::env::current_exe().unwrap_or_default();
        let around = program.ancestors().skip(1).take(4).map(Path::to_path_buf);
        let mut places = package.into_iter().chain([PathBuf::new()]).chain(around).chain([PathBuf::from(env!("CARGO_MANIFEST_DIR"))]);
        places.find_map(|place| Some(place.join("assets")).filter(|assets| assets.is_dir()))
    });
    found.as_deref()
}

/// Where the file `name` below `assets/` lies, if it came along.
pub fn find(name: &str) -> Option<PathBuf> {
    Some(folder()?.join(name)).filter(|path| path.is_file())
}

/// Decodes a picture. This may run on any core.
#[cfg(not(target_os = "emscripten"))]
pub fn picture(name: &str) -> Option<Picture> {
    let path = std::ffi::CString::new(find(name)?.to_string_lossy().as_bytes()).ok()?;
    let image = unsafe { rl::LoadImage(path.as_ptr()) };
    (!image.data.is_null()).then_some(Picture(image))
}

/// The web package has the same pictures as WebP, which raylib does not know.
#[cfg(target_os = "emscripten")]
pub fn picture(name: &str) -> Option<Picture> {
    let file = std::fs::read(find(&name.replace(".png", ".webp"))?).ok()?;
    webp(&file, name.ends_with("_rgba.png"))
}

/// Decodes a WebP. In a `stacked` one the lower half holds the alpha of the upper half (`scripts/assets.py`).
#[cfg(any(test, target_os = "emscripten"))]
fn webp(file: &[u8], stacked: bool) -> Option<Picture> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(file)).ok()?;
    let mut read = vec![0; decoder.output_buffer_size()?];
    decoder.read_image(&mut read).ok()?;
    let (width, height) = decoder.dimensions();
    let height = if stacked { height / 2 } else { height };
    let depth = if decoder.has_alpha() { 4 } else { 3 };
    let count = (width * height) as usize;
    unsafe {
        let data = rl::MemAlloc(width * height * 4);
        assert!(!data.is_null(), "no memory for a picture");
        let texels = std::slice::from_raw_parts_mut(data.cast::<[u8; 4]>(), count);
        for (k, (texel, from)) in texels.iter_mut().zip(read.chunks_exact(depth)).enumerate() {
            let alpha = if stacked { read[(count + k) * depth] } else { *from.get(3).unwrap_or(&255) };
            *texel = [from[0], from[1], from[2], alpha];
        }
        let format = rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32;
        Some(Picture(rl::Image { data, width: width as i32, height: height as i32, mipmaps: 1, format }))
    }
}

/// A decoded picture on its way to the graphics card.
pub struct Picture(pub rl::Image);

unsafe impl Send for Picture {}

impl Picture {
    /// Pure-CPU arithmetic mean RGB in `0..1`, matching the lowest mipmap texel without a GPU readback.
    pub fn mean_rgb(&self) -> [f32; 3] {
        let count = (self.0.width.max(0) as usize).saturating_mul(self.0.height.max(0) as usize);
        if self.0.data.is_null() || count == 0 {
            return [0.5, 0.5, 0.5];
        }
        unsafe {
            let colors = rl::LoadImageColors(self.0);
            if colors.is_null() {
                return [0.5, 0.5, 0.5];
            }
            let slice = std::slice::from_raw_parts(colors, count);
            let mut sum = [0u64; 3];
            for c in slice {
                sum[0] += c.r as u64;
                sum[1] += c.g as u64;
                sum[2] += c.b as u64;
            }
            rl::UnloadImageColors(colors);
            let denom = count as f64 * 255.0;
            [(sum[0] as f64 / denom) as f32, (sum[1] as f64 / denom) as f32, (sum[2] as f64 / denom) as f32]
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe { rl::UnloadImage(self.0) };
    }
}

/// Pictures decoded ahead, all cores at once.
pub struct Pictures(HashMap<String, Picture>);

impl Pictures {
    pub fn read(names: &[&str]) -> Self {
        let read = jobs::all(names.len(), |k| picture(names[k]));
        Self(names.iter().map(|name| name.to_string()).zip(read).filter_map(|(name, read)| Some((name, read?))).collect())
    }

    pub fn mean_rgb(&self, name: &str) -> Option<[f32; 3]> {
        self.0.get(name).map(Picture::mean_rgb)
    }

    /// The picture as a texture that repeats itself or not. One that did not come along has the id `0`.
    pub fn texture(&mut self, name: &str, repeat: bool, shrinks: bool) -> Texture2D {
        let Some(picture) = self.0.remove(name) else {
            return Texture2D { id: 0, width: 0, height: 0, mipmaps: 0, format: 0 };
        };
        unsafe {
            let mut texture = rl::LoadTextureFromImage(picture.0);
            let mut filter = rl::TextureFilter::TEXTURE_FILTER_BILINEAR;
            if shrinks {
                rl::GenTextureMipmaps(&mut texture);
                filter = rl::TextureFilter::TEXTURE_FILTER_TRILINEAR;
            }
            rl::SetTextureFilter(texture, filter as i32);
            let wrap = if repeat { rl::TextureWrap::TEXTURE_WRAP_REPEAT } else { rl::TextureWrap::TEXTURE_WRAP_CLAMP };
            rl::SetTextureWrap(texture, wrap as i32);
            texture
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 16 x 16 orange texels, dark in the upper half and light in the lower one, the way `scripts/assets.py` stacks
    /// the paint of a prop.
    const STACKED: &[u8] = b"RIFFR\x00\x00\x00WEBPVP8 F\x00\x00\x00P\x03\x00\x9d\x01*\x10\x00 \x00>Q\x1e\x8dD#\xa1\xa1\x18\x04\x008\x05\x04\xb4\x00N\x97@?\x00\x00\xc8\xee@\x00\xfe\xc8\xbf\xff\xe3\x9b|V\xff\x8a\xdf\xff\x1c\xdb\xff}\x00\xf7\xa0\x1e\xf4\x03\xfbL\x88\x9f\xff\xfc\xa5N\xfc@\x00\x00";

    #[test]
    fn a_stacked_picture_gets_its_alpha_from_the_lower_half() {
        let picture = webp(STACKED, true).expect("a WebP");
        let image = picture.0;
        assert_eq!((image.width, image.height), (16, 16));
        let texels = unsafe { std::slice::from_raw_parts(image.data.cast::<[u8; 4]>(), 256) };
        // In the first and the last row WebP mixes in a little of the other half.
        for (k, shade) in [(16, 60), (7 * 16 + 5, 60), (8 * 16 + 5, 220), (14 * 16 + 15, 220)] {
            let want = [200, 120, 40, shade];
            let near = texels[k].iter().zip(want).all(|(&is, want): (&u8, i32)| (is as i32 - want).abs() < 9);
            assert!(near, "texel {k} is {:?}, not {want:?}", texels[k]);
        }
        let whole = webp(STACKED, false).expect("a WebP");
        assert_eq!((whole.0.width, whole.0.height), (16, 32));
        assert!(webp(b"no picture", true).is_none());
    }

    /// A package gets these folders whole (`scripts/assets.py`). A picture that is missing would leave a hole in
    /// the game without a word.
    #[test]
    fn every_picture_the_game_asks_for_is_there() {
        let code = [include_str!("garden.rs"), include_str!("hud.rs"), include_str!("gouache.rs"), include_str!("welcome.rs")].concat();
        let asked: Vec<_> = code.split('"').filter(|text| text.ends_with(".png") && !text.contains(['{', ' ', '\n'])).collect();
        assert!(asked.len() > 50, "{} pictures", asked.len());
        for name in asked {
            let name = if name.contains('/') { name.to_string() } else { format!("scene/props/{name}") };
            assert!(["textures/", "ui/", "scene/props/"].iter().any(|folder| name.starts_with(folder)), "{name}");
            assert!(find(&name).is_some(), "assets/{name}");
        }
    }
}
