use std::fs;
use std::path::Path;

pub const VK_F8: i32 = 0x77;
pub const VK_F9: i32 = 0x78;
pub const VK_F10: i32 = 0x79;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModConfig {
    pub enabled: bool,
    pub fix_movement_physics: bool,
    pub disable_motion_blur: bool,
    pub disable_dof_blur: bool,
    pub disable_bloom: bool,
    pub toggle_key: i32,
    pub hold_30fps_key: i32,
    pub reload_key: i32,
    pub beep_on_toggle: bool,
    pub show_fps_in_title: bool,
    pub enable_log: bool,
    pub debug_telemetry: bool,
}

impl Default for ModConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            fix_movement_physics: true,
            disable_motion_blur: true,
            disable_dof_blur: false,
            disable_bloom: true,
            toggle_key: VK_F9,
            hold_30fps_key: VK_F8,
            reload_key: VK_F10,
            beep_on_toggle: true,
            show_fps_in_title: true,
            enable_log: true,
            debug_telemetry: false,
        }
    }
}

pub const DEFAULT_INI_CONTENT: &str = r#"; =============================================================================
; Okami HD - Mod 60 FPS (okami_60fps.ini)
; =============================================================================
; Teclas suportadas: F1..F12, INSERT, HOME, END, PAGEUP, PAGEDOWN, DELETE,
; LSHIFT, RSHIFT, LCTRL, RCTRL, LALT, RALT, NONE ou codigo hex (ex: 0x78).
; =============================================================================

[General]
; Inicia o jogo ja com 60 FPS ativado (true/false)
enabled = true

; Corrige velocidade de corrida, animacao de caminhada, timers de dash e wall-jump em 60 FPS (true/false)
fix_movement_physics = true

; Remove o motion blur / efeito fantasma da camera (true/false)
disable_motion_blur = true

; Remove o desfoque de fundo / profundidade de campo - Bokashi (true/false)
disable_dof_blur = false

; Remove o brilho/glow excessivo - Bloom (true/false)
disable_bloom = true

; Alterna instantaneamente entre 60 FPS e 30 FPS durante o jogo (padrao: F9)
toggle_key = F9

; Segura em 30 FPS enquanto a tecla estiver pressionada (util para wall-jumps).
; Use NONE para desativar (padrao: F8)
hold_30fps_key = F8

; Recarrega este arquivo .ini sem reiniciar o jogo (padrao: F10)
reload_key = F10

; Emite um bipe discreto ao alternar entre 60 FPS e 30 FPS (true/false)
beep_on_toggle = true

; Mostra o modo e o FPS medido na barra de titulo da janela (true/false)
show_fps_in_title = true

; Grava diagnosticos em okami_60fps.log na pasta do jogo (true/false)
enable_log = true

; Grava telemetria de movimento a cada 500ms no log para diagnostico (true/false)
debug_telemetry = false
"#;

impl ModConfig {
    /// Loads config from `path`, creating the default `.ini` file if it does not exist.
    pub fn load_or_create(path: &Path) -> Self {
        if !path.exists() {
            let _ = fs::write(path, DEFAULT_INI_CONTENT);
            return Self::default();
        }
        match fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut cfg = Self::default();
        for raw_line in text.lines() {
            let no_comment = strip_comment(raw_line).trim();
            if no_comment.is_empty() || no_comment.starts_with('[') {
                continue;
            }
            let Some((k, v)) = no_comment.split_once('=') else {
                continue;
            };
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            match key.as_str() {
                "enabled" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.enabled = b;
                    }
                }
                "fix_movement_physics" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.fix_movement_physics = b;
                    }
                }
                "disable_motion_blur" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.disable_motion_blur = b;
                    }
                }
                "disable_dof_blur" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.disable_dof_blur = b;
                    }
                }
                "disable_bloom" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.disable_bloom = b;
                    }
                }
                "toggle_key" => {
                    if let Some(vk) = parse_vk(val) {
                        cfg.toggle_key = vk;
                    }
                }
                "hold_30fps_key" => {
                    if let Some(vk) = parse_vk(val) {
                        cfg.hold_30fps_key = vk;
                    }
                }
                "reload_key" => {
                    if let Some(vk) = parse_vk(val) {
                        cfg.reload_key = vk;
                    }
                }
                "beep_on_toggle" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.beep_on_toggle = b;
                    }
                }
                "show_fps_in_title" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.show_fps_in_title = b;
                    }
                }
                "enable_log" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.enable_log = b;
                    }
                }
                "debug_telemetry" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.debug_telemetry = b;
                    }
                }
                _ => {}
            }
        }
        cfg
    }
}

fn strip_comment(line: &str) -> &str {
    let idx = line.find([';', '#']);
    match idx {
        Some(i) => &line[..i],
        None => line,
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

pub fn parse_vk(s: &str) -> Option<i32> {
    let norm = s.trim().to_ascii_uppercase();
    match norm.as_str() {
        "NONE" | "DISABLED" | "0" => return Some(0),
        "F1" => return Some(0x70),
        "F2" => return Some(0x71),
        "F3" => return Some(0x72),
        "F4" => return Some(0x73),
        "F5" => return Some(0x74),
        "F6" => return Some(0x75),
        "F7" => return Some(0x76),
        "F8" => return Some(0x77),
        "F9" => return Some(0x78),
        "F10" => return Some(0x79),
        "F11" => return Some(0x7A),
        "F12" => return Some(0x7B),
        "INSERT" | "INS" => return Some(0x2D),
        "DELETE" | "DEL" => return Some(0x2E),
        "HOME" => return Some(0x24),
        "END" => return Some(0x23),
        "PAGEUP" | "PGUP" => return Some(0x21),
        "PAGEDOWN" | "PGDN" => return Some(0x22),
        "LSHIFT" => return Some(0xA0),
        "RSHIFT" => return Some(0xA1),
        "LCTRL" | "LCONTROL" => return Some(0xA2),
        "RCTRL" | "RCONTROL" => return Some(0xA3),
        "LALT" | "LMENU" => return Some(0xA4),
        "RALT" | "RMENU" => return Some(0xA5),
        _ => {}
    }
    if let Some(hex) = norm.strip_prefix("0X") {
        if let Ok(v) = i32::from_str_radix(hex, 16) {
            if (0..=0xFE).contains(&v) {
                return Some(v);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_ini_cleanly() {
        let cfg = ModConfig::parse(DEFAULT_INI_CONTENT);
        assert_eq!(cfg, ModConfig::default());
    }

    #[test]
    fn parses_custom_keys_comments_and_case() {
        let ini = r#"
            [General]
            ENABLED = false ; start at 30
            fix_movement_physics = false
            disable_motion_blur = false
            disable_dof_blur = true
            disable_bloom = false
            toggle_key = f11 # comment
            hold_30fps_key = NONE
            reload_key = 0x2D
            beep_on_toggle = 0
            show_fps_in_title = off
            enable_log = yes
            debug_telemetry = true
        "#;
        let cfg = ModConfig::parse(ini);
        assert!(!cfg.enabled);
        assert!(!cfg.fix_movement_physics);
        assert!(!cfg.disable_motion_blur);
        assert!(cfg.disable_dof_blur);
        assert!(!cfg.disable_bloom);
        assert_eq!(cfg.toggle_key, 0x7A);
        assert_eq!(cfg.hold_30fps_key, 0);
        assert_eq!(cfg.reload_key, 0x2D);
        assert!(!cfg.beep_on_toggle);
        assert!(!cfg.show_fps_in_title);
        assert!(cfg.enable_log);
        assert!(cfg.debug_telemetry);
    }

    #[test]
    fn parse_vk_handles_named_and_hex() {
        assert_eq!(parse_vk("F8"), Some(0x77));
        assert_eq!(parse_vk("f9"), Some(0x78));
        assert_eq!(parse_vk("F10"), Some(0x79));
        assert_eq!(parse_vk("none"), Some(0));
        assert_eq!(parse_vk("0x78"), Some(0x78));
        assert_eq!(parse_vk("invalid_key"), None);
    }
}
