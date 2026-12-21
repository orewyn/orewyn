//! The providers that the server links in.

use std::sync::Arc;

use anyhow::Context as _;
use loam_config::Config;

use crate::world_providers::WorldProviders;

/// Adds the first-party providers that a world names and the caller did not give.
pub(crate) fn add(p: &mut WorldProviders, config: &Config) -> anyhow::Result<()> {
    const LIGHT: &str = "vanilla:lighting";
    let wants = config
        .worlds
        .worlds
        .iter()
        .any(|w| w.lighting.as_deref() == Some(LIGHT));
    if wants && !p.lightings.contains_key(LIGHT) {
        let path = config
            .data_dir
            .join(loam_edge::VERSION_NAME)
            .join("reports/light.json");
        let text = std::fs::read_to_string(&path).with_context(|| {
            format!("reading {}: run `cargo xtask extract-data`", path.display())
        })?;
        let props = loam_light::LightProps::from_report(&text)
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        p.lightings.insert(
            LIGHT.to_owned(),
            Arc::new(loam_light::VanillaLighting::new(Arc::new(props))),
        );
    }
    Ok(())
}
