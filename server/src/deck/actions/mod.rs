mod command;
mod delay;
mod hotkey;
mod launch;
mod params;

pub use hotkey::{key_names, modifier_names};

use std::{collections::HashMap, sync::Arc};

use anyhow::anyhow;
use async_trait::async_trait;
use serde::Serialize;

use super::config::ActionSpec;

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamKind {
    Text,
    Multiline,
    Bool,
    Integer { min: u64, max: u64 },
    Hotkey,
}

#[derive(Serialize, Clone, Copy, Debug)]
pub struct ParamSpec {
    pub name: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: ParamKind,
    pub required: bool,
}

#[derive(Serialize)]
pub struct ActionSchema {
    pub kind: &'static str,
    pub label: &'static str,
    pub params: &'static [ParamSpec],
}

#[async_trait]
pub trait Action: Send + Sync {
    fn kind(&self) -> &'static str;
    fn label(&self) -> &'static str;
    /// Fields the config editor shows for this action; every one must be accepted by `validate`.
    fn params(&self) -> &'static [ParamSpec];
    fn validate(&self, params: &serde_json::Value) -> anyhow::Result<()>;
    async fn run(&self, params: &serde_json::Value) -> anyhow::Result<()>;
}

const BUILTIN_ORDER: [&str; 4] = ["hotkey", "launch", "command", "delay"];

pub struct ActionRegistry {
    by_kind: HashMap<&'static str, Arc<dyn Action>>,
}

impl ActionRegistry {
    pub fn builtin() -> Self {
        let builtin: Vec<Arc<dyn Action>> = vec![
            Arc::new(hotkey::Hotkey),
            Arc::new(launch::Launch),
            Arc::new(command::RunCommand),
            Arc::new(delay::Delay),
        ];
        Self { by_kind: builtin.into_iter().map(|a| (a.kind(), a)).collect() }
    }

    pub fn schema(&self) -> Vec<ActionSchema> {
        let mut schema: Vec<ActionSchema> = self
            .by_kind
            .values()
            .map(|a| ActionSchema { kind: a.kind(), label: a.label(), params: a.params() })
            .collect();
        schema.sort_by_key(|a| BUILTIN_ORDER.iter().position(|k| *k == a.kind).unwrap_or(usize::MAX));
        schema
    }

    pub fn validate(&self, spec: &ActionSpec) -> anyhow::Result<()> {
        self.lookup(spec)?.validate(&params_of(spec))
    }

    pub async fn run(&self, spec: &ActionSpec) -> anyhow::Result<()> {
        self.lookup(spec)?.run(&params_of(spec)).await
    }

    fn lookup(&self, spec: &ActionSpec) -> anyhow::Result<&Arc<dyn Action>> {
        self.by_kind
            .get(spec.kind.as_str())
            .ok_or_else(|| anyhow!("unknown action type {:?}", spec.kind))
    }
}

fn params_of(spec: &ActionSpec) -> serde_json::Value {
    serde_json::Value::Object(spec.params.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(param: &ParamSpec) -> serde_json::Value {
        match param.kind {
            ParamKind::Text | ParamKind::Multiline => "x".into(),
            ParamKind::Bool => true.into(),
            ParamKind::Integer { min, .. } => min.into(),
            ParamKind::Hotkey => "ctrl+a".into(),
        }
    }

    #[test]
    fn every_action_declares_params_the_validator_accepts() {
        let registry = ActionRegistry::builtin();
        let schema = registry.schema();
        assert_eq!(schema.len(), BUILTIN_ORDER.len());
        for action in schema {
            assert!(!action.params.is_empty(), "{} declares no params", action.kind);
            let mut params = serde_json::Map::new();
            for param in action.params.iter().filter(|p| p.required) {
                params.insert(param.name.to_owned(), sample(param));
            }
            let spec = ActionSpec { kind: action.kind.to_owned(), params };
            registry.validate(&spec).unwrap_or_else(|err| panic!("{}: {err}", action.kind));
        }
    }
}
