#![allow(unused_crate_dependencies)]

use qvizz::{ChartConfig, ChartType, ConfigError, CONFIG_VERSION};

#[test]
fn test_json_and_toml_roundtrip() {
    let mut cfg = ChartConfig::new(ChartType::Histogram);
    cfg.layout.title = Some("Round-trip Test".to_string());
    cfg.layout.width = 1024;
    cfg.layout.height = 600;
    cfg.options.bins = Some(40);
    cfg.theme = Some("dark".to_string());

    let json = cfg.to_json().unwrap();
    let from_json = ChartConfig::from_json(&json).unwrap();
    assert_eq!(cfg, from_json);

    let toml_str = cfg.to_toml().unwrap();
    let from_toml = ChartConfig::from_toml(&toml_str).unwrap();
    assert_eq!(cfg, from_toml);
}

#[test]
fn test_unknown_fields_rejected() {
    let bad_json = r#"{"chart_type": "histogram", "typo_field": 123}"#;
    assert!(matches!(
        ChartConfig::from_json(bad_json),
        Err(ConfigError::JsonParse(_))
    ));

    let bad_toml = "chart_type = \"histogram\"\ntypo_field = 123\n";
    assert!(matches!(
        ChartConfig::from_toml(bad_toml),
        Err(ConfigError::TomlParse(_))
    ));
}

#[test]
fn test_invalid_version_and_bounds_rejected() {
    let bad_ver = r#"{"version": "99.0", "chart_type": "line"}"#;
    assert!(matches!(
        ChartConfig::from_json(bad_ver),
        Err(ConfigError::UnsupportedVersion { .. })
    ));

    let mut bad_bounds = ChartConfig::new(ChartType::Line);
    bad_bounds.layout.x_axis.min = Some(10.0);
    bad_bounds.layout.x_axis.max = Some(5.0);
    assert!(bad_bounds.validate().is_err());

    let mut zero_bins = ChartConfig::new(ChartType::Histogram);
    zero_bins.options.bins = Some(0);
    assert!(zero_bins.validate().is_err());
    assert_eq!(CONFIG_VERSION, "1.0");
}
