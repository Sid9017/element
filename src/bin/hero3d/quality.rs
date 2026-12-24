//! How much work one picture may be. Handhelds with a Mali-G31 draw the same valley in the light tier: wider
//! and fewer blades, smaller paintings, simpler shading. `ELEMENT_QUALITY=lite` or `full` overrides the choice.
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
