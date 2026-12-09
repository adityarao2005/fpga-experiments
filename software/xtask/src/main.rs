use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

const TARGET: &str = "riscv32im-unknown-none-elf";
const HELP: &str = "Run from the software directory:
  cargo xtask build
  cargo xtask program <sof> <cable-index> <fpga-index>
  cargo xtask download [niosv-download options]
  cargo xtask console [juart-terminal options]";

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
    let binary = target_dir.join(TARGET).join("release").join("niosv-app");
    let elf = binary.with_extension("elf");
    let mut args = std::env::args_os().skip(1);
    let action = args.next();
    let options: Vec<OsString> = args.collect();

    match (
        action.as_deref().and_then(|arg| arg.to_str()),
        options.as_slice(),
    ) {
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
        (Some("program"), [sof, cable, device]) => {
            if !Path::new(sof).is_file() {
                return Err(format!("cannot find SOF file: {}", Path::new(sof).display()).into());
            }
            let mut operation = OsString::from("p;");
            operation.push(sof);
            operation.push("@");
            operation.push(device);
            run_command(
                Command::new("quartus_pgm")
                    .arg("-c")
                    .arg(cable)
                    .args(["-m", "JTAG", "-o"])
                    .arg(operation),
            )?;
        }
        (Some("download"), options) => {
            if !elf.is_file() {
                return Err("firmware ELF is missing. Run cargo xtask build first.".into());
            }
            run_command(
                Command::new("niosv-download")
                    .arg("-g")
                    .args(options)
                    .arg(elf),
            )?;
        }
        (Some("console"), options) => {
            run_command(Command::new("juart-terminal").args(options))?;
        }
        (None | Some("help" | "--help" | "-h"), []) => println!("{HELP}"),
        _ => return Err(format!("invalid arguments\n\n{HELP}").into()),
    }
    Ok(())
}

fn run_command(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let program = command.get_program().to_os_string();
    let status = command
        .status()
        .map_err(|error| format!("could not start {}: {error}", program.to_string_lossy()))?;
    if !status.success() {
        return Err(format!("{} failed with {status}", program.to_string_lossy()).into());
    }
    Ok(())
}
