mod config;

use config::LocalConfig;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const TARGET: &str = "riscv32im-unknown-none-elf";
const ELF_NAME: &str = "niosv-app.elf";

const HELP: &str = "Usage: cargo xtask <command> [options]

Commands:
  jtag        Find the USB-Blaster, FPGA, Nios V cores, and JTAG UARTs
  program     Configure the FPGA with a .sof file
  build       Build niosv-app.elf
  download    Load and run the last built ELF on Nios V
  console     Stream the JTAG UART in a separate terminal

From software, use 'cargo xtask help <command>' for options.
Local tool paths and programming defaults go in xtask.local.properties.
For Rust-only changes, build and download again.";
const PROGRAM_HELP: &str =
    "cargo xtask program [--sof <file>] [--cable <number>] [--device <number>]

Omitted values come from xtask.local.properties.
  --sof       Quartus programming file (usually in hardware/output_files)
  --cable     Number beside the USB-Blaster in 'cargo xtask jtag'
  --device    Position of the FPGA under that cable, counting from 1

Example: cargo xtask program --sof ../hardware/output_files/niosv_base.sof --cable 1 --device 2";
const DOWNLOAD_HELP: &str =
    "cargo xtask download [--reset] [--cable <number>] [--device <number>] [--instance <number>]

With one Nios V core, run without options to auto-detect it.
  --reset      Request a debug reset before starting the ELF
  --cable      USB-Blaster number shown by 'cargo xtask jtag'
  --device     Device selector used by niosv-download
  --instance   Nios V # number shown by 'cargo xtask jtag'

The downloader's device selector can differ from the FPGA position for 'program'.";
const CONSOLE_HELP: &str =
    "cargo xtask console [--cable <number>] [--device <number>] [--instance <number>]

With one JTAG UART, run without options to auto-detect it.
  --cable      USB-Blaster number shown by 'cargo xtask jtag'
  --device     Position of the FPGA in that cable's chain, counting from 1
  --instance   JTAG UART # number shown by 'cargo xtask jtag'

Open this in a separate terminal before running 'download'. Ctrl+C closes it.";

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
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let Some((action, options)) = args.split_first() else {
        println!("{HELP}");
        return Ok(());
    };

    match (action.to_str(), options) {
        (Some("help" | "--help" | "-h"), []) => println!("{HELP}"),
        (Some("help"), [command]) => print_help(command)?,
        (_, [help]) if help == "--help" || help == "-h" => print_help(action)?,
        (Some("build"), []) => build(software)?,
        (Some("jtag"), []) => {
            run_command(
                LocalConfig::read(software)?
                    .command("jtagconfig")?
                    .arg("-n"),
            )?;
        }
        (Some("program"), options) => program(LocalConfig::read(software)?, options)?,
        (Some("download"), options) => download(software, options)?,
        (Some("console"), options) => {
            run_command(
                LocalConfig::read(software)?
                    .command("juart-terminal")?
                    .args(options),
            )?;
        }
        (Some("build" | "jtag" | "help"), _) => {
            return Err(format!(
                "unexpected arguments for '{}'. See 'cargo xtask --help'.",
                action.to_string_lossy()
            )
            .into());
        }
        _ => {
            return Err(format!(
                "unknown command '{}'. See 'cargo xtask --help'.",
                action.to_string_lossy()
            )
            .into());
        }
    }
    Ok(())
}

fn print_help(action: &OsStr) -> Result<(), Box<dyn Error>> {
    let help = match action.to_str() {
        Some("program") => PROGRAM_HELP,
        Some("download") => DOWNLOAD_HELP,
        Some("console") => CONSOLE_HELP,
        Some("build") => {
            "cargo xtask build\n\nBuild the release firmware and print the path to niosv-app.elf."
        }
        Some("jtag") => {
            "cargo xtask jtag\n\nList connected cables, chips in chain order, and Nios V/JTAG UART nodes."
        }
        _ => {
            return Err(format!(
                "unknown command '{}'. See 'cargo xtask --help'.",
                action.to_string_lossy()
            )
            .into());
        }
    };
    println!("{help}");
    Ok(())
}

fn release_dir(software: &Path) -> PathBuf {
    software.join("target").join(TARGET).join("release")
}

fn build(software: &Path) -> Result<(), Box<dyn Error>> {
    run_command(
        Command::new(env!("CARGO"))
            .current_dir(software.join("niosv-app"))
            .args(["build", "--release", "--target", TARGET, "--target-dir"])
            .arg(software.join("target")),
    )?;
    let release = release_dir(software);
    let elf = release.join(ELF_NAME);
    fs::copy(release.join("niosv-app"), &elf)
        .map_err(|error| format!("could not write {}: {error}", elf.display()))?;
    println!("{}", elf.display());
    Ok(())
}

fn download(software: &Path, options: &[OsString]) -> Result<(), Box<dyn Error>> {
    let release = release_dir(software);
    if !release.join(ELF_NAME).is_file() {
        return Err("firmware ELF is missing. Run cargo xtask build first.".into());
    }
    // GDB interprets backslashes in the path supplied by niosv-download.
    run_command(
        LocalConfig::read(software)?
            .command("niosv-download")?
            .current_dir(release)
            .arg("-g")
            .args(options)
            .arg(ELF_NAME),
    )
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
        let mut options = options.iter().peekable();
        while let Some(option) = options.next() {
            let option = option.to_string_lossy();
            if !matches!(option.as_ref(), "--sof" | "--cable" | "--device") {
                return Err(format!("unknown program option {option}\n\n{PROGRAM_HELP}").into());
            }
            let value = options
                .next_if(|value| !value.to_string_lossy().starts_with("--"))
                .ok_or_else(|| format!("missing value for {option}"))?;
            match option.as_ref() {
                "--sof" => config.sof = Some(value.into()),
                "--cable" => config.cable = Some(value.clone()),
                "--device" => config.device = Some(value.clone()),
                _ => unreachable!(),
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
    let result = command.status();
    let program = command.get_program().to_string_lossy();
    let status = result.map_err(|error| format!("could not start {program}: {error}"))?;
    if !status.success() {
        return Err(format!("{program} failed with {status}").into());
    }
    Ok(())
}
