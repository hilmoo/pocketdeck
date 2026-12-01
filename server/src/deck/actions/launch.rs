use std::iter::once;

use anyhow::bail;
use async_trait::async_trait;
use windows::{
    core::{w, PCWSTR},
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

use super::{params, Action, ParamKind, ParamSpec};

const SHELL_EXECUTE_SUCCESS_THRESHOLD: isize = 32;

pub struct Launch;

#[async_trait]
impl Action for Launch {
    fn kind(&self) -> &'static str {
        "launch"
    }

    fn label(&self) -> &'static str {
        "Open app, file or link"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &[
            ParamSpec { name: "target", label: "Target", help: "Program, file, folder or URL to open", kind: ParamKind::Text, required: true },
            ParamSpec { name: "args", label: "Arguments", help: "Command-line arguments", kind: ParamKind::Text, required: false },
            ParamSpec { name: "cwd", label: "Start in", help: "Working folder", kind: ParamKind::Text, required: false },
        ]
    }

    fn validate(&self, params: &serde_json::Value) -> anyhow::Result<()> {
        params::required_str(params, "target")?;
        params::optional_str(params, "args")?;
        params::optional_str(params, "cwd")?;
        Ok(())
    }

    async fn run(&self, params: &serde_json::Value) -> anyhow::Result<()> {
        let target = params::required_str(params, "target")?.to_owned();
        let args = params::optional_str(params, "args")?.map(str::to_owned);
        let cwd = params::optional_str(params, "cwd")?.map(str::to_owned);
        tokio::task::spawn_blocking(move || shell_open(&target, args.as_deref(), cwd.as_deref())).await?
    }
}

fn shell_open(target: &str, args: Option<&str>, cwd: Option<&str>) -> anyhow::Result<()> {
    let target_wide = wide(target);
    let args_wide = args.map(wide);
    let cwd_wide = cwd.map(wide);
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target_wide.as_ptr()),
            optional_pcwstr(&args_wide),
            optional_pcwstr(&cwd_wide),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code <= SHELL_EXECUTE_SUCCESS_THRESHOLD {
        bail!("could not open {target:?} (ShellExecute code {code})");
    }
    Ok(())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(once(0)).collect()
}

fn optional_pcwstr(text: &Option<Vec<u16>>) -> PCWSTR {
    text.as_ref().map_or(PCWSTR::null(), |t| PCWSTR(t.as_ptr()))
}
