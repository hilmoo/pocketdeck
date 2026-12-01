use std::time::Duration;

use anyhow::{anyhow, ensure};
use async_trait::async_trait;

use super::{Action, ParamKind, ParamSpec};

const MAX_DELAY_MS: u64 = 10_000;

pub struct Delay;

#[async_trait]
impl Action for Delay {
    fn kind(&self) -> &'static str {
        "delay"
    }

    fn label(&self) -> &'static str {
        "Wait"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &[
            ParamSpec { name: "ms", label: "Milliseconds", help: "Pause before the next action", kind: ParamKind::Integer { min: 0, max: MAX_DELAY_MS }, required: true },
        ]
    }

    fn validate(&self, params: &serde_json::Value) -> anyhow::Result<()> {
        millis(params).map(|_| ())
    }

    async fn run(&self, params: &serde_json::Value) -> anyhow::Result<()> {
        tokio::time::sleep(Duration::from_millis(millis(params)?)).await;
        Ok(())
    }
}

fn millis(params: &serde_json::Value) -> anyhow::Result<u64> {
    let ms = params
        .get("ms")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| anyhow!("delay needs a whole number \"ms\""))?;
    ensure!(ms <= MAX_DELAY_MS, "delay is limited to {MAX_DELAY_MS} ms");
    Ok(ms)
}
