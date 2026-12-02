//! Plugin system: plugin.toml manifest, semver compatibility, libloading dynamic loader

use crate::core::Context;
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const CLI_PLUGIN_API_VERSION: &str = "0.1.0";

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("Plugin '{0}' not found")]
    NotFound(String),

    #[error("Incompatible plugin API version '{0}' (CLI requires {1})")]
    IncompatibleApi(String, String),

    #[error("Failed to load dynamic library: {0}")]
    Load(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub api_version: String,
    pub description: String,
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub library_path: Option<String>,
}

fn default_true() -> bool {
    true
}

pub struct PluginManager {
    plugins_dir: PathBuf,
}

impl PluginManager {
    pub fn new(ctx: &Context) -> crate::Result<Self> {
        let plugins_dir = ctx.plugins_dir();
        std::fs::create_dir_all(&plugins_dir)?;
        Ok(Self { plugins_dir })
    }

    pub fn list(&self) -> crate::Result<Vec<PluginManifest>> {
        let mut out = Vec::new();
        if !self.plugins_dir.exists() {
            return Ok(out);
        }
        for entry in std::fs::read_dir(&self.plugins_dir)? {
            let entry = entry?;
            let manifest_path = entry.path().join("plugin.toml");
            if manifest_path.exists() {
                let raw = std::fs::read_to_string(&manifest_path)?;
                if let Ok(m) = toml::from_str::<PluginManifest>(&raw) {
                    out.push(m);
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    pub fn load_all(&self) -> crate::Result<usize> {
        let cli_ver = Version::parse(CLI_PLUGIN_API_VERSION).unwrap();
        let mut loaded = 0usize;
        for m in self.list()? {
            if !m.enabled {
                continue;
            }
            if let Ok(req) = VersionReq::parse(&m.api_version) {
                if !req.matches(&cli_ver) {
                    tracing::warn!(
                        "Skipping plugin '{}': API '{}' incompatible with {}",
                        m.name,
                        m.api_version,
                        CLI_PLUGIN_API_VERSION
                    );
                    continue;
                }
            }
            if let Some(lib_path) = &m.library_path {
                let p = self.plugins_dir.join(&m.name).join(lib_path);
                if p.exists() {
                    // Safety: loading a declared plugin shared library at startup
                    unsafe {
                        let _lib = libloading::Library::new(&p)
                            .map_err(|e| PluginError::Load(e.to_string()))?;
                    }
                    loaded += 1;
                }
            }
        }
        Ok(loaded)
    }

    pub fn install_local(&self, source: &Path) -> crate::Result<PluginManifest> {
        let manifest_path = if source.is_dir() {
            source.join("plugin.toml")
        } else {
            source.to_path_buf()
        };
        if !manifest_path.exists() {
            return Err(PluginError::NotFound(manifest_path.display().to_string()).into());
        }
        let raw = std::fs::read_to_string(&manifest_path)?;
        let manifest: PluginManifest =
            toml::from_str(&raw).map_err(|e| PluginError::Load(e.to_string()))?;
        let dest_dir = self.plugins_dir.join(&manifest.name);
        std::fs::create_dir_all(&dest_dir)?;
        std::fs::write(dest_dir.join("plugin.toml"), raw)?;
        Ok(manifest)
    }

    pub fn set_enabled(&self, name: &str, enabled: bool) -> crate::Result<PluginManifest> {
        let manifest_path = self.plugins_dir.join(name).join("plugin.toml");
        if !manifest_path.exists() {
            return Err(PluginError::NotFound(name.to_string()).into());
        }
        let raw = std::fs::read_to_string(&manifest_path)?;
        let mut manifest: PluginManifest =
            toml::from_str(&raw).map_err(|e| PluginError::Load(e.to_string()))?;
        manifest.enabled = enabled;
        let updated =
            toml::to_string_pretty(&manifest).map_err(|e| PluginError::Load(e.to_string()))?;
        std::fs::write(manifest_path, updated)?;
        Ok(manifest)
    }

    pub fn remove(&self, name: &str) -> crate::Result<()> {
        let dir = self.plugins_dir.join(name);
        if !dir.exists() {
            return Err(PluginError::NotFound(name.to_string()).into());
        }
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    pub fn scaffold_plugin(dir: &Path, name: &str, template: &str) -> crate::Result<PathBuf> {
        let target = dir.join(name);
        std::fs::create_dir_all(target.join("src"))?;
        let manifest = PluginManifest {
            name: name.to_string(),
            version: "0.1.0".to_string(),
            api_version: "^0.1.0".to_string(),
            description: format!("Quanteon {template} plugin: {name}"),
            commands: vec![name.to_string()],
            enabled: true,
            library_path: None,
        };
        std::fs::write(
            target.join("plugin.toml"),
            toml::to_string_pretty(&manifest).map_err(|e| PluginError::Load(e.to_string()))?,
        )?;
        std::fs::write(
            target.join("Cargo.toml"),
            format!(
                "[package]\nname = \"qnt-plugin-{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n"
            ),
        )?;
        std::fs::write(
            target.join("src/lib.rs"),
            format!(
                "//! Quanteon plugin: {name} ({template})\n\n#[no_mangle]\npub extern \"C\" fn qnt_plugin_name() -> *const u8 {{\n    b\"{name}\\0\".as_ptr()\n}}\n"
            ),
        )?;
        Ok(target)
    }
}
