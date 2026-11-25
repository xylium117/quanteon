//! CLI styles for clap 4

use clap::builder::styling::{AnsiColor, Styles};

pub fn default_styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::Yellow.on_default() | clap::builder::styling::Effects::BOLD)
        .usage(AnsiColor::Green.on_default() | clap::builder::styling::Effects::BOLD)
        .literal(AnsiColor::Blue.on_default() | clap::builder::styling::Effects::BOLD)
        .placeholder(AnsiColor::Cyan.on_default())
        .error(AnsiColor::Red.on_default() | clap::builder::styling::Effects::BOLD)
        .valid(AnsiColor::Green.on_default() | clap::builder::styling::Effects::BOLD)
        .invalid(AnsiColor::Red.on_default() | clap::builder::styling::Effects::BOLD)
}