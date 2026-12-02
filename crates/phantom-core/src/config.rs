//! Configuración global, constantes y persistencia de usuario de Phantom OS.

use std::fs;
use std::path::PathBuf;

pub const APP_NAME: &str = "Phantom OS v2.0.3";
pub const APP_VERSION: &str = "2.0.3";
pub const PROCESS_TARGET: &str = "main.exe";

pub const ZOOM_DEFAULT: f32 = 39.0;
pub const ZOOM_MIN: f32 = 39.0;
pub const ZOOM_MAX: f32 = 130.0;
pub const MAP_ZOOM_DEFAULTS: [f32; 2] = [ZOOM_DEFAULT, 35.0];

pub const KEEP_ALIVE_INTERVAL_MS: u64 = 50;
pub const SCAN_CHUNK_SIZE: usize = 1024 * 1024;
pub const MAX_LOG_ENTRIES: usize = 50;

pub const CAMO_PRESETS: &[&str] = &[
    "Google Chrome",
    "Mozilla Firefox",
    "Discord",
    "Spotify - Web Player",
    "Bloc de notas",
    "Calculadora",
    "Explorador de archivos",
    "Microsoft Edge",
    "Steam",
    "Visual Studio Code",
];

#[derive(Debug, Clone)]
pub struct ComboStep {
    pub key: String,
    pub delay_secs: f32,
}

#[derive(Debug, Clone)]
pub struct ComboPreset {
    pub name: String,
    pub cancel_key: String,
    pub steps: Vec<ComboStep>,
}

pub fn default_combos() -> Vec<ComboPreset> {
    vec![
        ComboPreset {
            name: "COMBO BK/SL (1.7s CD)".into(),
            cancel_key: String::new(),
            steps: vec![
                ComboStep { key: "1".into(), delay_secs: 0.3 },
                ComboStep { key: "2".into(), delay_secs: 0.3 },
                ComboStep { key: "3".into(), delay_secs: 1.1 },
            ],
        },
        ComboPreset {
            name: "COMBO ELFA (Sin CD)".into(),
            cancel_key: String::new(),
            steps: vec![
                ComboStep { key: "2".into(), delay_secs: 0.2 },
                ComboStep { key: "3".into(), delay_secs: 0.5 },
            ],
        },
        ComboPreset {
            name: "COMBO MAGO (Cancel en [4])".into(),
            cancel_key: "4".into(),
            steps: vec![
                ComboStep { key: "1".into(), delay_secs: 0.2 },
                ComboStep { key: "2".into(), delay_secs: 0.2 },
                ComboStep { key: "3".into(), delay_secs: 0.3 },
            ],
        },
    ]
}

#[derive(Debug, Clone)]
pub struct UserConfig {
    pub zoom_val: f32,
    pub spam_keys: Vec<String>,
    pub spam_delay: f32,
    pub spam_hotkey: String,
    pub selected_combo_idx: usize,
    pub combos: Vec<ComboPreset>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            zoom_val: ZOOM_DEFAULT,
            spam_keys: vec!["Q".into(), "W".into(), "E".into()],
            spam_delay: 0.20,
            spam_hotkey: "F4".into(),
            selected_combo_idx: 0,
            combos: default_combos(),
        }
    }
}

fn config_file_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("PhantomOS_Config.ini"))
}

pub fn save_user_config(cfg: &UserConfig) -> std::io::Result<()> {
    let Some(path) = config_file_path() else {
        return Ok(());
    };
    let mut out = String::new();
    out.push_str(&format!("zoom_val={:.2}\n", cfg.zoom_val.clamp(ZOOM_MIN, ZOOM_MAX)));
    out.push_str(&format!("spam_keys={}\n", cfg.spam_keys.join(",")));
    out.push_str(&format!("spam_delay={:.3}\n", cfg.spam_delay.clamp(0.01, 2.0)));
    out.push_str(&format!("spam_hotkey={}\n", cfg.spam_hotkey.trim().to_uppercase()));
    out.push_str(&format!("selected_combo_idx={}\n", cfg.selected_combo_idx));

    for (idx, c) in cfg.combos.iter().enumerate() {
        let steps_str: Vec<String> = c
            .steps
            .iter()
            .map(|s| format!("{}:{:.3}", s.key.replace(['|', ',', ';', '\n'], ""), s.delay_secs))
            .collect();
        out.push_str(&format!(
            "combo.{idx}={}|{}\n",
            c.cancel_key.replace(['|', '\n'], ""),
            steps_str.join(";")
        ));
    }
    fs::write(path, out)
}

pub fn load_user_config() -> UserConfig {
    let mut cfg = UserConfig::default();
    let Some(path) = config_file_path() else {
        return cfg;
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return cfg;
    };

    for line in raw.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match k.trim() {
            "zoom_val" => {
                if let Ok(z) = v.trim().parse::<f32>() {
                    cfg.zoom_val = z.clamp(ZOOM_MIN, ZOOM_MAX);
                }
            }
            "spam_keys" => {
                let keys: Vec<String> = v
                    .split(',')
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !keys.is_empty() {
                    cfg.spam_keys = keys;
                }
            }
            "spam_delay" => {
                if let Ok(d) = v.trim().parse::<f32>() {
                    cfg.spam_delay = d.clamp(0.01, 2.0);
                }
            }
            "spam_hotkey" => {
                let hk = v.trim().to_uppercase();
                if !hk.is_empty() {
                    cfg.spam_hotkey = hk;
                }
            }
            "selected_combo_idx" => {
                if let Ok(idx) = v.trim().parse::<usize>() {
                    if idx < cfg.combos.len() {
                        cfg.selected_combo_idx = idx;
                    }
                }
            }
            other if other.starts_with("combo.") => {
                if let Ok(idx) = other["combo.".len()..].parse::<usize>() {
                    if let Some(target_combo) = cfg.combos.get_mut(idx) {
                        if let Some((cancel, steps_raw)) = v.split_once('|') {
                            target_combo.cancel_key = cancel.trim().to_string();
                            let mut parsed_steps = Vec::new();
                            for item in steps_raw.split(';') {
                                if let Some((skey, sdel)) = item.split_once(':') {
                                    if let Ok(del) = sdel.trim().parse::<f32>() {
                                        parsed_steps.push(ComboStep {
                                            key: skey.trim().to_string(),
                                            delay_secs: del.clamp(0.01, 5.0),
                                        });
                                    }
                                }
                            }
                            if !parsed_steps.is_empty() {
                                target_combo.steps = parsed_steps;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    cfg
}

/// Paleta de colores compartida (RGB).
pub mod colors {
    pub const BG_DARKEST: [u8; 3] = [0x07, 0x09, 0x0f];
    pub const BG_DARK: [u8; 3] = [0x0b, 0x0e, 0x17];
    pub const BG_ELEVATED: [u8; 3] = [0x14, 0x18, 0x28];
    pub const BG_CARD: [u8; 3] = [0x19, 0x1e, 0x31];
    pub const BORDER: [u8; 3] = [0x27, 0x2e, 0x48];
    pub const ACCENT: [u8; 3] = [0x8b, 0x5c, 0xf6];
    pub const ACCENT_HOVER: [u8; 3] = [0xa7, 0x8b, 0xfa];
    pub const SUCCESS: [u8; 3] = [0x10, 0xb9, 0x81];
    pub const WARNING: [u8; 3] = [0xf5, 0x9e, 0x0b];
    pub const DANGER: [u8; 3] = [0xef, 0x44, 0x44];
    pub const INFO: [u8; 3] = [0x3b, 0x82, 0xf6];
    pub const TEXT: [u8; 3] = [0xe2, 0xe8, 0xf0];
    pub const TEXT_SEC: [u8; 3] = [0x94, 0xa3, 0xb8];
    pub const TEXT_MUTED: [u8; 3] = [0x64, 0x74, 0x8b];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_bounds_and_combos_are_valid() {
        assert!(ZOOM_MIN <= ZOOM_DEFAULT && ZOOM_DEFAULT <= ZOOM_MAX);
        let combos = default_combos();
        assert_eq!(combos.len(), 3);
        assert!(combos.iter().all(|c| !c.steps.is_empty()));
    }
}
