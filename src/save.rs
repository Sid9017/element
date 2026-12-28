//! Atomic save file in `GIZLET_SAVE_DIR/progress.txt` (or browser storage on Emscripten).

use std::collections::BTreeMap;
use std::path::PathBuf;

const FILE: &str = "progress.txt";

#[cfg(target_os = "emscripten")]
unsafe extern "C" {
    fn el_restore_save();
    fn el_flush_save() -> i32;
}

#[derive(Clone, Debug)]
pub struct Save {
    dir: PathBuf,
    pub unlocked_stage: usize, // 0..=5 (0 = stage 1)
    pub cleared_mask: u8,      // bit i = stage i+1 cleared
    pub rescued_counts: [u8; 6],
    pub muted: bool,
    pub bgm_enabled: bool,
    pub bgm_volume: f32, // 0.0..=1.0
    pub ch1_lantern_mask: u8,
    pub ch1_last_lantern: usize,
    pub ch1_pebbles: u8,
    pub ch1_cleared: bool,
    /// Full WPE interactive world state (all buds/bodies, puzzles, switches, boulders, hero pos).
    pub world_state: BTreeMap<String, String>,
}

impl Default for Save {
    fn default() -> Self {
        Self {
            dir: PathBuf::from("save"),
            unlocked_stage: 0,
            cleared_mask: 0,
            rescued_counts: [0; 6],
            muted: false,
            bgm_enabled: true,
            bgm_volume: 0.80,
            ch1_lantern_mask: 0,
            ch1_last_lantern: 0,
            ch1_pebbles: 0,
            ch1_cleared: false,
            world_state: BTreeMap::new(),
        }
    }
}

impl Save {
    pub fn load() -> Self {
        #[cfg(target_os = "emscripten")]
        unsafe {
            el_restore_save();
        }
        let explicit = std::env::var_os("GIZLET_SAVE_DIR");
        let dir = if cfg!(target_os = "emscripten") {
            PathBuf::from("/save")
        } else {
            explicit
                .map(PathBuf::from)
                .or_else(|| {
                    if cfg!(target_os = "macos") {
                        std::env::var_os("HOME")
                            .map(|h| PathBuf::from(h).join("Library/Application Support/io.gizlet.element"))
                    } else if cfg!(windows) {
                        std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join("Elements/saves"))
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| PathBuf::from("save"))
        };

        let mut s = Self {
            dir,
            ..Self::default()
        };
        if let Ok(text) = std::fs::read_to_string(s.dir.join(FILE)) {
            s.parse(&text);
        }
        s
    }

    pub fn mark_cleared(&mut self, stage_idx: usize, rescued: u8) {
        if stage_idx < 6 {
            self.cleared_mask |= 1 << stage_idx;
            self.rescued_counts[stage_idx] = self.rescued_counts[stage_idx].max(rescued);
            if stage_idx + 1 < 6 {
                self.unlocked_stage = self.unlocked_stage.max(stage_idx + 1);
            }
        }
        self.store();
    }

    pub fn is_cleared(&self, stage_idx: usize) -> bool {
        stage_idx < 6 && (self.cleared_mask & (1 << stage_idx)) != 0
    }

    pub fn has_ch1_progress(&self) -> bool {
        self.ch1_lantern_mask != 0
            || self.ch1_cleared
            || self.get_world("v2_opening") == Some("1")
            || self.get_world("v2_hero_pos").is_some()
    }

    pub fn reset_ch1(&mut self) {
        self.ch1_lantern_mask = 0;
        self.ch1_last_lantern = 0;
        self.ch1_pebbles = 0;
        self.ch1_cleared = false;
        self.world_state.clear();
        self.store();
    }

    #[allow(dead_code)]
    pub fn record_ch1_checkpoint(&mut self, lantern_mask: u8, last_lantern: usize, pebbles: u8, cleared: bool) {
        self.ch1_lantern_mask |= lantern_mask;
        self.ch1_last_lantern = last_lantern.min(7);
        self.ch1_pebbles |= pebbles & 0x07;
        if cleared {
            self.ch1_cleared = true;
            self.cleared_mask |= 1;
            self.unlocked_stage = self.unlocked_stage.max(1);
        }
        self.store();
    }

    #[allow(dead_code)]
    pub fn set_world(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.world_state.insert(key.into(), value.into());
    }

    #[allow(dead_code)]
    pub fn get_world(&self, key: &str) -> Option<&str> {
        self.world_state.get(key).map(|s| s.as_str())
    }

    #[cfg(test)]
    pub fn serialize_for_test(&self) -> String {
        self.render()
    }

    #[cfg(test)]
    pub fn deserialize_for_test(&mut self, text: &str) {
        self.parse(text);
    }

    fn parse(&mut self, text: &str) {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("w ") {
                if let Some((k, v)) = rest.split_once(' ') {
                    if !k.is_empty() {
                        self.world_state.insert(k.to_string(), v.to_string());
                    }
                }
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            match parts.as_slice() {
                ["unlocked_stage", n] => self.unlocked_stage = n.parse::<usize>().unwrap_or(0).min(5),
                ["cleared_mask", n] => self.cleared_mask = n.parse::<u8>().unwrap_or(0) & 0x3F,
                ["muted", n] => self.muted = *n == "1",
                ["bgm_enabled", n] => self.bgm_enabled = *n != "0",
                ["bgm_volume", n] => {
                    if let Ok(pct) = n.parse::<u8>() {
                        self.bgm_volume = (pct.min(100) as f32) / 100.0;
                    }
                }
                ["rescued", i, n] => {
                    if let (Ok(idx), Ok(val)) = (i.parse::<usize>(), n.parse::<u8>()) {
                        if idx < 6 {
                            self.rescued_counts[idx] = val;
                        }
                    }
                }
                ["ch1_lantern_mask", n] => self.ch1_lantern_mask = n.parse::<u8>().unwrap_or(0),
                ["ch1_last_lantern", n] => self.ch1_last_lantern = n.parse::<usize>().unwrap_or(0).min(7),
                ["ch1_pebbles", n] => self.ch1_pebbles = n.parse::<u8>().unwrap_or(0) & 0x07,
                ["ch1_cleared", n] => self.ch1_cleared = *n == "1",
                _ => {}
            }
        }
    }

    fn render(&self) -> String {
        let bgm_pct = (self.bgm_volume.clamp(0.0, 1.0) * 100.0).round() as u8;
        let mut out = format!(
            "unlocked_stage {}\ncleared_mask {}\nmuted {}\nbgm_enabled {}\nbgm_volume {}\n",
            self.unlocked_stage,
            self.cleared_mask,
            if self.muted { 1 } else { 0 },
            if self.bgm_enabled { 1 } else { 0 },
            bgm_pct
        );
        for (i, &c) in self.rescued_counts.iter().enumerate() {
            out.push_str(&format!("rescued {i} {c}\n"));
        }
        out.push_str(&format!(
            "ch1_lantern_mask {}\nch1_last_lantern {}\nch1_pebbles {}\nch1_cleared {}\n",
            self.ch1_lantern_mask,
            self.ch1_last_lantern,
            self.ch1_pebbles,
            if self.ch1_cleared { 1 } else { 0 }
        ));
        for (k, v) in &self.world_state {
            out.push_str(&format!("w {k} {v}\n"));
        }
        out
    }

    pub fn store(&self) {
        let tmp = self.dir.join(format!("{FILE}.tmp"));
        if std::fs::create_dir_all(&self.dir).is_ok() && std::fs::write(&tmp, self.render()).is_ok() {
            let _ = std::fs::rename(&tmp, self.dir.join(FILE));
            #[cfg(target_os = "emscripten")]
            unsafe {
                let _ = el_flush_save();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_round_trips() {
        let mut s = Save {
            unlocked_stage: 4,
            cleared_mask: 0b001111,
            rescued_counts: [1, 2, 2, 2, 0, 0],
            muted: true,
            bgm_enabled: false,
            bgm_volume: 0.45,
            ..Save::default()
        };
        let rendered = s.render();
        s = Save::default();
        s.parse(&rendered);
        assert_eq!(s.unlocked_stage, 4);
        assert_eq!(s.cleared_mask, 0b001111);
        assert_eq!(s.rescued_counts[2], 2);
        assert!(s.muted);
        assert!(!s.bgm_enabled);
        assert!((s.bgm_volume - 0.45).abs() < 1e-3);
    }
}
