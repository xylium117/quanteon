//! Canonical color & palette system for QVizz.
//!
//! Includes colorblind-safe categorical, sequential, diverging, and status palettes,
//! sRGB/luminance contrast helpers, and explicit category overflow handling.

use serde::{Deserialize, Serialize};

use crate::config::PaletteRef;
use crate::encoding::OverflowPolicy;
use crate::error::PaletteError;

/// Semantic palette category.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PaletteKind {
    Categorical,
    Sequential,
    Diverging,
    Status,
}

/// Semantic status levels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum StatusLevel {
    Good,
    Warning,
    Serious,
    Critical,
}

/// sRGB color representation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Parse a `#RRGGBB` hex string.
    pub fn from_hex(hex: &str) -> Result<Self, PaletteError> {
        let s = hex.strip_prefix('#').unwrap_or(hex);
        if s.len() != 6 {
            return Err(PaletteError::InvalidColor(hex.to_string()));
        }
        let r = u8::from_str_radix(&s[0..2], 16)
            .map_err(|_| PaletteError::InvalidColor(hex.to_string()))?;
        let g = u8::from_str_radix(&s[2..4], 16)
            .map_err(|_| PaletteError::InvalidColor(hex.to_string()))?;
        let b = u8::from_str_radix(&s[4..6], 16)
            .map_err(|_| PaletteError::InvalidColor(hex.to_string()))?;
        Ok(Self { r, g, b })
    }

    /// Format as uppercase `#RRGGBB`.
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Relative luminance per WCAG 2.1.
    pub fn relative_luminance(self) -> f64 {
        fn channel(c: u8) -> f64 {
            let v = c as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    /// WCAG 2.1 contrast ratio against another color in `[1.0, 21.0]`.
    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// Linearly interpolate between `self` and `other` with `t` clamped to `[0, 1]`.
    pub fn lerp(self, other: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let interp = |a: u8, b: u8| -> u8 {
            ((a as f64) + ((b as f64) - (a as f64)) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Self {
            r: interp(self.r, other.r),
            g: interp(self.g, other.g),
            b: interp(self.b, other.b),
        }
    }
}

/// A named color palette.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Palette {
    pub name: String,
    pub kind: PaletteKind,
    pub colors: Vec<String>,
}

const NEUTRAL_OTHER_COLOR: &str = "#8C8C8C";

impl Palette {
    /// Look up a bundled palette by name.
    pub fn builtin(name: &str) -> Result<Self, PaletteError> {
        let (kind, hexes): (PaletteKind, &[&str]) = match name.to_ascii_lowercase().as_str() {
            // Categorical
            "okabe-ito" | "okabe_ito" => (
                PaletteKind::Categorical,
                &[
                    "#0072B2", "#E69F00", "#009E73", "#D55E00", "#CC79A7", "#56B4E9", "#F0E442",
                    "#332288",
                ],
            ),
            "colorblind8" => (
                PaletteKind::Categorical,
                &[
                    "#0072B2", "#D55E00", "#009E73", "#CC79A7", "#E69F00", "#56B4E9", "#F0E442",
                    "#4B4B4B",
                ],
            ),
            "tableau10" => (
                PaletteKind::Categorical,
                &[
                    "#4E79A7", "#F28E2B", "#E15759", "#76B7B2", "#59A14F", "#EDC948", "#B07AA1",
                    "#FF9DA7", "#9C755F", "#BAB0AC",
                ],
            ),
            // Sequential
            "viridis" => (
                PaletteKind::Sequential,
                &[
                    "#440154", "#482878", "#3E4989", "#31688E", "#26828E", "#1F9E89", "#35B779",
                    "#6ECE58", "#B5DE2B", "#FDE725",
                ],
            ),
            "plasma" => (
                PaletteKind::Sequential,
                &[
                    "#0D0887", "#46039F", "#7201A8", "#9C179E", "#BD3786", "#D8576B", "#ED7953",
                    "#FB9F3A", "#FDCA26", "#F0F921",
                ],
            ),
            "cividis" => (
                PaletteKind::Sequential,
                &[
                    "#00204D", "#19366B", "#3B496C", "#575D6D", "#707173", "#8A8779", "#A69D75",
                    "#C4B56C", "#E2CD5B", "#FFEA46",
                ],
            ),
            "blues" => (
                PaletteKind::Sequential,
                &[
                    "#EFF3FF", "#C6DBEF", "#9ECAE1", "#6BAED6", "#4292C6", "#2171B5", "#084594",
                ],
            ),
            "greens" => (
                PaletteKind::Sequential,
                &[
                    "#EDF8E9", "#C7E9C0", "#A1D99B", "#74C476", "#41AB5D", "#238B45", "#005A32",
                ],
            ),
            "oranges" => (
                PaletteKind::Sequential,
                &[
                    "#FEEDDE", "#FDD0A2", "#FDAE6B", "#FD8D3C", "#F16913", "#D94801", "#8C2D04",
                ],
            ),
            // Diverging
            "rdbu" => (
                PaletteKind::Diverging,
                &[
                    "#B2182B", "#D6604D", "#F4A582", "#FDDBC7", "#F7F7F7", "#D1E5F0", "#92C5DE",
                    "#4393C3", "#2166AC",
                ],
            ),
            "rgyb" => (
                PaletteKind::Diverging,
                &["#CA0020", "#F4A582", "#F7F7F7", "#92C5DE", "#0571B0"],
            ),
            "brbg" => (
                PaletteKind::Diverging,
                &[
                    "#8C510A", "#BF812D", "#DFC27D", "#F6E8C3", "#F5F5F5", "#C7EAE5", "#80CDC1",
                    "#35978F", "#01665E",
                ],
            ),
            "piyg" => (
                PaletteKind::Diverging,
                &[
                    "#C51B7D", "#DE77AE", "#F1B6DA", "#FDE0EF", "#F7F7F7", "#E6F5D0", "#B8E186",
                    "#7FBC41", "#4D9221",
                ],
            ),
            // Status
            "status" => (
                PaletteKind::Status,
                &["#1B7837", "#D95F02", "#E7298A", "#B2182B"],
            ),
            _ => return Err(PaletteError::UnknownPalette(name.to_string())),
        };

        Ok(Self {
            name: name.to_ascii_lowercase(),
            kind,
            colors: hexes.iter().map(|s| (*s).to_string()).collect(),
        })
    }

    /// Resolve a `PaletteRef` to a concrete `Palette` (handling reversal and status).
    pub fn from_ref(palette_ref: &PaletteRef) -> Result<Self, PaletteError> {
        match palette_ref {
            PaletteRef::Categorical { name } => {
                let p = Self::builtin(name)?;
                if p.kind != PaletteKind::Categorical {
                    return Err(PaletteError::KindMismatch {
                        name: name.clone(),
                        expected: "categorical".to_string(),
                        found: format!("{:?}", p.kind).to_lowercase(),
                    });
                }
                Ok(p)
            }
            PaletteRef::Sequential { name, reverse } => {
                let mut p = Self::builtin(name)?;
                if p.kind != PaletteKind::Sequential {
                    return Err(PaletteError::KindMismatch {
                        name: name.clone(),
                        expected: "sequential".to_string(),
                        found: format!("{:?}", p.kind).to_lowercase(),
                    });
                }
                if *reverse {
                    p.colors.reverse();
                }
                Ok(p)
            }
            PaletteRef::Diverging { name, reverse } => {
                let mut p = Self::builtin(name)?;
                if p.kind != PaletteKind::Diverging {
                    return Err(PaletteError::KindMismatch {
                        name: name.clone(),
                        expected: "diverging".to_string(),
                        found: format!("{:?}", p.kind).to_lowercase(),
                    });
                }
                if *reverse {
                    p.colors.reverse();
                }
                Ok(p)
            }
            PaletteRef::Status { level } => Ok(Self {
                name: "status".to_string(),
                kind: PaletteKind::Status,
                colors: vec![Self::status_color(*level).to_string()],
            }),
        }
    }

    /// Canonical color for a semantic status level.
    pub fn status_color(level: StatusLevel) -> &'static str {
        match level {
            StatusLevel::Good => "#1B7837",
            StatusLevel::Warning => "#D95F02",
            StatusLevel::Serious => "#C51B7D",
            StatusLevel::Critical => "#B2182B",
        }
    }

    /// Pick a discrete categorical color without cycling indefinitely.
    pub fn categorical_color(
        &self,
        index: usize,
        policy: OverflowPolicy,
    ) -> Result<String, PaletteError> {
        if index < self.colors.len() {
            return Ok(self.colors[index].clone());
        }
        match policy {
            OverflowPolicy::GroupIntoOther => Ok(NEUTRAL_OTHER_COLOR.to_string()),
            OverflowPolicy::Error => Err(PaletteError::CategoryOverflow {
                name: self.name.clone(),
                count: index + 1,
                capacity: self.colors.len(),
            }),
        }
    }

    /// Sample a continuous color along `[0.0, 1.0]` by piecewise linear RGB interpolation.
    pub fn sample_continuous(&self, t: f64) -> Result<String, PaletteError> {
        if self.colors.is_empty() {
            return Err(PaletteError::UnknownPalette(self.name.clone()));
        }
        if self.colors.len() == 1 || !t.is_finite() {
            return Ok(self.colors[0].clone());
        }
        let t = t.clamp(0.0, 1.0);
        let scaled = t * (self.colors.len() - 1) as f64;
        let idx = (scaled.floor() as usize).min(self.colors.len() - 2);
        let frac = scaled - idx as f64;
        let c0 = Rgb::from_hex(&self.colors[idx])?;
        let c1 = Rgb::from_hex(&self.colors[idx + 1])?;
        Ok(c0.lerp(c1, frac).to_hex())
    }
}
