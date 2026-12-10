use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const TARGET: &str = "riscv32im-unknown-none-elf";
const LOCAL_CONFIG: &str = "xtask.local.properties";
const HELP: &str = "Run from the software directory:
  cargo xtask build       Build niosv-app.elf
  cargo xtask jtag        List connected cables, chips, and Nios V/JTAG UART nodes
  cargo xtask program     Program the FPGA with a .sof file
  cargo xtask download    Load and run the last built ELF on Nios V
  cargo xtask console     Stream the JTAG UART (Ctrl+C closes the console)

Run a command with --help for examples. Set local paths and programming defaults
in xtask.local.properties (see xtask.local.properties.example).";
const PROGRAM_HELP: &str =
    "cargo xtask program [--sof <file>] [--cable <number>] [--device <number>]

Omitted values come from xtask.local.properties.
Run cargo xtask jtag to see the cable number and chip order.
The device number is the FPGA's position under that cable, counting from 1.
Example: cargo xtask program --sof ../hardware/output_files/niosv_base.sof --cable 1 --device 2";
const DOWNLOAD_HELP: &str =
    "cargo xtask download [--reset] [--cable <number>] [--device <number>] [--instance <number>]

With one Nios V core, run without options to auto-detect it.
--reset requests a debug reset before the program starts.
The selection options go to niosv-download. Its device selector can differ
from the FPGA position used by 'program'. The instance is the Nios V # number.
Run cargo xtask jtag to see the available nodes.";
const CONSOLE_HELP: &str =
    "cargo xtask console [--cable <number>] [--device <number>] [--instance <number>]

With one JTAG UART, run without options to auto-detect it.
The selection options go to juart-terminal. The instance is the JTAG UART # number.
Run cargo xtask jtag to see the available nodes. Ctrl+C closes the terminal.";

#[derive(Default)]
struct LocalConfig {
    quartus_root: Option<PathBuf>,
    sof: Option<PathBuf>,
    cable: Option<OsString>,
    device: Option<OsString>,
}

impl LocalConfig {
    fn read(software: &Path) -> Result<Self, Box<dyn Error>> {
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

    fn command(&self, tool: &str) -> Result<Command, Box<dyn Error>> {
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

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let software = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask is inside the software workspace");
    let target_dir = software.join("target");
    let release_dir = target_dir.join(TARGET).join("release");
    let binary = release_dir.join("niosv-app");
    let elf = release_dir.join("niosv-app.elf");
    let mut args = std::env::args_os().skip(1);
    let action = args.next();
    let options: Vec<OsString> = args.collect();
    let action = action.as_deref().and_then(|arg| arg.to_str());

    match (action, options.as_slice()) {
        (Some(command), [help]) if help == "--help" || help == "-h" => {
            println!(
                "{}",
                match command {
                    "program" => PROGRAM_HELP,
                    "download" => DOWNLOAD_HELP,
                    "console" => CONSOLE_HELP,
                    "build" =>
                        "cargo xtask build — build the release firmware and write niosv-app.elf.",
                    "jtag" =>
                        "cargo xtask jtag — list USB-Blaster cables, JTAG chips, and debug nodes.",
                    _ => return Err(format!("unknown command {command}\n\n{HELP}").into()),
                }
            );
        }
        (Some("build"), []) => {
            run_command(
                Command::new(env!("CARGO"))
                    .current_dir(software.join("niosv-app"))
                    .args(["build", "--release", "--target", TARGET, "--target-dir"])
                    .arg(target_dir),
            )?;
            fs::copy(&binary, &elf)
                .map_err(|error| format!("could not write {}: {error}", elf.display()))?;
            println!("{}", elf.display());
        }
        (Some("program"), options) => program(LocalConfig::read(software)?, options)?,
        (Some("jtag"), []) => {
            run_command(
                LocalConfig::read(software)?
                    .command("jtagconfig")?
                    .arg("-n"),
            )?;
        }
        (Some("download"), options) => {
            if !elf.is_file() {
                return Err("firmware ELF is missing. Run cargo xtask build first.".into());
            }
            // The downloader passes this filename to GDB, which interprets backslashes.
            run_command(
                LocalConfig::read(software)?
                    .command("niosv-download")?
                    .current_dir(release_dir)
                    .arg("-g")
                    .args(options)
                    .arg("niosv-app.elf"),
            )?;
        }
        (Some("console"), options) => {
            run_command(
                LocalConfig::read(software)?
                    .command("juart-terminal")?
                    .args(options),
            )?;
        }
        (None | Some("help" | "--help" | "-h"), []) => println!("{HELP}"),
        _ => return Err(format!("invalid arguments\n\n{HELP}").into()),
    }
    Ok(())
}

fn program(mut config: LocalConfig, options: &[OsString]) -> Result<(), Box<dyn Error>> {
    // Keep the original positional form usable in existing commands.
    if let [sof, cable, device] = options
        && !sof.to_string_lossy().starts_with('-')
    {
        config.sof = Some(sof.into());
        config.cable = Some(cable.clone());
        config.device = Some(device.clone());
    } else {
        let mut options = options.iter();
        while let Some(option) = options.next() {
            let value = options
                .next()
                .ok_or_else(|| format!("missing value for {}", option.to_string_lossy()))?;
            match option.to_str() {
                Some("--sof") => config.sof = Some(value.into()),
                Some("--cable") => config.cable = Some(value.clone()),
                Some("--device") => config.device = Some(value.clone()),
                _ => {
                    return Err(format!(
                        "unknown program option {}\n\n{PROGRAM_HELP}",
                        option.to_string_lossy()
                    )
                    .into());
                }
            }
        }
    }
    let (Some(sof), Some(cable), Some(device)) = (&config.sof, &config.cable, &config.device)
    else {
        return Err(
            format!("program needs a SOF path, cable, and device\n\n{PROGRAM_HELP}").into(),
        );
    };
    if !sof.is_file() {
        return Err(format!("cannot find SOF file: {}", sof.display()).into());
    }
    for (name, index) in [("cable", cable), ("device", device)] {
        if !index
            .to_str()
            .and_then(|value| value.parse::<u32>().ok())
            .is_some_and(|value| value > 0)
        {
            return Err(format!("{name} must be a positive number. Run cargo xtask jtag.").into());
        }
    }
    let mut operation = OsString::from("p;");
    operation.push(sof);
    operation.push("@");
    operation.push(device);
    run_command(
        config
            .command("quartus_pgm")?
            .arg("-c")
            .arg(cable)
            .args(["-m", "JTAG", "-o"])
            .arg(operation),
    )
}

fn run_command(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let program = command.get_program().to_os_string();
    let status = command
        .status()
        .map_err(|error| {
            format!("could not start {}: {error}. For vendor tools, set quartus_root in {LOCAL_CONFIG} or use a Nios V shell.", program.to_string_lossy())
        })?;
    if !status.success() {
        return Err(format!("{} failed with {status}", program.to_string_lossy()).into());
    }
    Ok(())
}
