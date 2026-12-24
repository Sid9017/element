//! How much work one picture may be. Handhelds with a Mali-G31 draw the same valley in the light tier: wider
//! and fewer blades, smaller paintings, simpler shading. So does the web version, which is to show what a handheld
//! shows. `ELEMENT_QUALITY=lite` or `full` overrides the choice.
use std::sync::OnceLock;

pub fn lite() -> bool {
    static LITE: OnceLock<bool> = OnceLock::new();
    *LITE.get_or_init(|| match std::env::var("ELEMENT_QUALITY").as_deref() {
        Ok("lite") => true,
        Ok("full") => false,
        #[cfg(target_os = "emscripten")]
        _ => super::page::lite(),
        #[cfg(not(target_os = "emscripten"))]
        _ => cfg!(feature = "gizlet-os"),
    })
}

/// Whether `pace` watches over the frames: always in a browser, where any machine may be behind the page.
pub fn paced() -> bool {
    lite() || cfg!(target_os = "emscripten")
}

/// Settles how the graphics driver of Gizlet OS goes about its work. It looks at this once, when the window opens; no
/// other thread may run yet.
///
/// Each pixel shader is compiled once. By itself the driver compiles them again while the game runs, whenever a number
/// changes that is the same for all pixels: that suits shaders whose numbers stay as they are, but here time and Hero
/// change them in every frame, and frames come late by the hundred. 1920 leaves out just that and keeps what else the
/// driver does for this GPU (1024, 512, 256 and 128).
///
/// And it gets no thread of its own to work through what it is told. The game gives its other cores enough to do, and
/// with that thread among them an R36MAX2 was busy with each picture for 28 ms instead of 18.
pub fn tune_driver() {
    for (name, value) in [("PAN_OPT", "1920"), ("mesa_glthread", "false")] {
        if cfg!(feature = "gizlet-os") && std::env::var_os(name).is_none() {
            std::env::set_var(name, value);
        }
    }
}
