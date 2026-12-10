use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LOCAL_CONFIG: &str = "xtask.local.properties";

#[derive(Default)]
pub struct LocalConfig {
    quartus_root: Option<PathBuf>,
    pub sof: Option<PathBuf>,
    pub cable: Option<OsString>,
    pub device: Option<OsString>,
}

impl LocalConfig {
    pub fn read(software: &Path) -> Result<Self, Box<dyn Error>> {
        let path = software.join(LOCAL_CONFIG);
        let mut config = Self::default();
        let contents = match fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(config),
            Err(error) => return Err(format!("could not read {}: {error}", path.display()).into()),
        };
        for (index, line) in contents.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let invalid = || format!("invalid setting in {LOCAL_CONFIG} line {}", index + 1);
            let (key, value) = line.split_once('=').ok_or_else(invalid)?;
            let value = value.trim();
            if value.is_empty() {
                return Err(invalid().into());
            }
            match key.trim() {
                "quartus_root" => config.quartus_root = Some(software.join(value)),
                "sof" => config.sof = Some(software.join(value)),
                "cable" => config.cable = Some(value.into()),
                "device" => config.device = Some(value.into()),
                key => return Err(format!("{}: unknown key {key}", invalid()).into()),
            }
        }
        Ok(config)
    }

    pub fn command(&self, tool: &str) -> Result<Command, Box<dyn Error>> {
        let Some(root) = &self.quartus_root else {
            return Ok(Command::new(tool));
        };
        let quartus = if cfg!(windows) {
            "quartus/bin64"
        } else {
            "quartus/bin"
        };
        let tool_dir = if tool == "niosv-download" {
            "niosv/bin"
        } else {
            quartus
        };
        let exe = root
            .join(tool_dir)
            .join(format!("{tool}{}", std::env::consts::EXE_SUFFIX));
        if !exe.is_file() {
            return Err(format!(
                "tool not found: {}. Check quartus_root in {LOCAL_CONFIG}.",
                exe.display()
            )
            .into());
        }
        let dirs = [
            "niosv/bin",
            quartus,
            "riscfree/debugger/gdbserver-riscv",
            "riscfree/toolchain/riscv32-unknown-elf/bin",
            "riscfree/RiscFree",
        ];
        let inherited_path = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            dirs.map(|dir| root.join(dir))
                .into_iter()
                .chain(std::env::split_paths(&inherited_path)),
        )?;
        let mut command = Command::new(exe);
        command
            .env("PATH", path)
            .env("QUARTUS_ROOTDIR", root.join("quartus"));
        Ok(command)
    }
}
