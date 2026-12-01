use std::{os::windows::process::CommandExt, process::Command};

use anyhow::Context;
use async_trait::async_trait;

use super::{params, Action, ParamKind, ParamSpec};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct RunCommand;

#[async_trait]
impl Action for RunCommand {
    fn kind(&self) -> &'static str {
        "command"
    }

    fn label(&self) -> &'static str {
        "Run command"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &[
            ParamSpec { name: "command", label: "Command", help: "Run through cmd /C", kind: ParamKind::Multiline, required: true },
            ParamSpec { name: "cwd", label: "Start in", help: "Working folder", kind: ParamKind::Text, required: false },
            ParamSpec { name: "hidden", label: "Hide window", help: "Run without showing a console window", kind: ParamKind::Bool, required: false },
        ]
    }

    fn validate(&self, params: &serde_json::Value) -> anyhow::Result<()> {
        params::required_str(params, "command")?;
        params::optional_str(params, "cwd")?;
        params::optional_bool(params, "hidden")?;
        Ok(())
    }

    async fn run(&self, params: &serde_json::Value) -> anyhow::Result<()> {
        let mut command = Command::new("cmd");
        command.args(["/C", params::required_str(params, "command")?]);
        if let Some(cwd) = params::optional_str(params, "cwd")? {
            command.current_dir(cwd);
        }
        if params::optional_bool(params, "hidden")? {
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command.spawn().context("starting command")?;
        Ok(())
    }
}
