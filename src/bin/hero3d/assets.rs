//! The files that come with the game: beside the program in a package, in the source tree otherwise.
use super::jobs;
use raylib_sys::{self as rl, Texture2D};
use std::{
    collections::HashMap,
    ffi::CString,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// The folder that holds them all, if they came along.
fn folder() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    let found = FOLDER.get_or_init(|| {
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
pub fn picture(name: &str) -> Option<Picture> {
    let path = CString::new(find(name)?.to_string_lossy().as_bytes()).ok()?;
    let image = unsafe { rl::LoadImage(path.as_ptr()) };
    (!image.data.is_null()).then_some(Picture(image))
}

/// A decoded picture on its way to the graphics card.
pub struct Picture(pub rl::Image);

unsafe impl Send for Picture {}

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

    /// A package gets these folders whole (`scripts/assets.py`). A picture that is missing would leave a hole in
    /// the game without a word.
    #[test]
    fn every_picture_the_game_asks_for_is_there() {
        let code = [include_str!("garden.rs"), include_str!("hud.rs"), include_str!("gouache.rs")].concat();
        let asked: Vec<_> = code.split('"').filter(|text| text.ends_with(".png") && !text.contains(['{', ' ', '\n'])).collect();
        assert!(asked.len() > 50, "{} pictures", asked.len());
        for name in asked {
            let name = if name.contains('/') { name.to_string() } else { format!("scene/props/{name}") };
            assert!(["textures/", "ui/", "scene/props/"].iter().any(|folder| name.starts_with(folder)), "{name}");
            assert!(find(&name).is_some(), "assets/{name}");
        }
    }
}
