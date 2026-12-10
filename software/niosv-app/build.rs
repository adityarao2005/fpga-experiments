use roxmltree::{Document, Node};
use std::{env, fmt::Write, fs, path::PathBuf};

const SOPCINFO: &str = "../../hardware/nios_system.sopcinfo";
const MEMORY_TEMPLATE: &str = "memory.x.in";
const CPU: &str = "intel_niosv_g_0";
const CPU_CLOCK: &str = "embeddedsw.dts.params.clock-frequency";

#[derive(Debug, PartialEq, Eq)]
struct AddressRange {
    base: u32,
    span: u32,
}

fn main() {
    println!("cargo:rerun-if-changed={SOPCINFO}");
    println!("cargo:rerun-if-changed={MEMORY_TEMPLATE}");
    generate().unwrap_or_else(|error| {
        panic!("could not generate Nios V memory map from {SOPCINFO}: {error}")
    });
}

fn generate() -> Result<(), Box<dyn std::error::Error>> {
    let xml = fs::read_to_string(SOPCINFO)?;
    let document = Document::parse(&xml)?;
    let system = document.root_element();
    let cpu = named_child(system, "module", CPU)?;
    let instruction = named_child(cpu, "interface", "instruction_manager")?;
    let data = named_child(cpu, "interface", "data_manager")?;
    let clock = assignment(cpu, CPU_CLOCK)?;
    // Platform Designer may append a C-style unsigned integer suffix.
    let clock_hz = number(clock.strip_suffix(['u', 'U']).unwrap_or(clock))
        .map_err(|error| format!("{CPU} {CPU_CLOCK}: {error}"))?;
    if clock_hz == 0 {
        return Err(format!("{CPU} clock frequency must be greater than zero").into());
    }

    let reset_slave = assignment(cpu, "embeddedsw.configuration.resetSlave")?;
    let ram = memory_block(instruction, reset_slave)?;
    if ram != memory_block(data, reset_slave)? {
        return Err(
            format!("{reset_slave} must have the same range on both Nios V managers").into(),
        );
    }
    let (ram_module, _) = reset_slave
        .split_once('.')
        .ok_or("invalid reset slave name")?;
    let ram_module = named_child(system, "module", ram_module)?;
    if ram_module.attribute("kind") != Some("altera_avalon_onchip_memory2") {
        return Err(format!("{reset_slave} must be on-chip RAM for this linker layout").into());
    }
    let memory_size = named_child(ram_module, "parameter", "memorySize")?;
    let ram_length = ram.span.min(number(child_text(memory_size, "value")?)?);
    if ram_length == 0 {
        return Err("on-chip RAM has zero usable length".into());
    }
    let reset = number(assignment(cpu, "embeddedsw.dts.params.altr,reset-addr")?)?;
    if reset != ram.base {
        return Err(format!(
            "reset address {reset:#010x} must match RAM base {:#010x} for this linker layout",
            ram.base
        )
        .into());
    }

    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("Cargo did not set OUT_DIR")?);
    let memory = fs::read_to_string(MEMORY_TEMPLATE)?
        .replace("@RAM_BASE@", &format!("{:#010x}", ram.base))
        .replace("@RAM_LENGTH@", &format!("{ram_length:#x}"));
    let mut hardware = String::from("// Generated from nios_system.sopcinfo.\n");
    writeln!(hardware, "pub const CPU_CLOCK_HZ: u32 = {clock_hz};")?;
    for (symbol, interface) in [
        ("LEDS", "LEDs.s1"),
        ("SWITCHES", "switches.s1"),
        ("JTAG_UART", "jtag_uart_0.avalon_jtag_slave"),
        ("MACHINE_TIMER", "intel_niosv_g_0.timer_sw_agent"),
    ] {
        let block = memory_block(data, interface)?;
        writeln!(
            hardware,
            "pub const {symbol}_BASE: usize = {:#010x};",
            block.base
        )?;
        writeln!(
            hardware,
            "pub const {symbol}_SPAN: usize = {:#x};",
            block.span
        )?;
    }
    let memory_path = out.join("memory.x");
    fs::write(&memory_path, memory)?;
    fs::write(out.join("hardware.rs"), hardware)?;

    if env::var("CARGO_CFG_TARGET_OS")?.as_str() == "none" {
        println!(
            "cargo:rustc-link-arg-bin=niosv-app=-T{}",
            memory_path.display()
        );
        println!("cargo:rustc-link-arg-bin=niosv-app=-Tlink.x");
    }
    Ok(())
}

fn named_child<'a, 'input>(
    parent: Node<'a, 'input>,
    tag: &str,
    name: &str,
) -> Result<Node<'a, 'input>, String> {
    parent
        .children()
        .find(|child| child.has_tag_name(tag) && child.attribute("name") == Some(name))
        .ok_or_else(|| format!("missing <{tag} name=\"{name}\">"))
}

fn child_text<'a>(parent: Node<'a, '_>, tag: &str) -> Result<&'a str, String> {
    parent
        .children()
        .find(|child| child.has_tag_name(tag))
        .and_then(|child| child.text())
        .map(str::trim)
        .ok_or_else(|| format!("missing <{tag}> value in <{}>", parent.tag_name().name()))
}

fn assignment<'a>(cpu: Node<'a, '_>, name: &str) -> Result<&'a str, String> {
    let assignment = cpu
        .children()
        .find(|child| {
            child.has_tag_name("assignment") && child_text(*child, "name").ok() == Some(name)
        })
        .ok_or_else(|| format!("missing {CPU} assignment {name}"))?;
    child_text(assignment, "value")
}

fn memory_block(manager: Node<'_, '_>, name: &str) -> Result<AddressRange, String> {
    let block = manager
        .children()
        .find(|child| {
            child.has_tag_name("memoryBlock") && child_text(*child, "name").ok() == Some(name)
        })
        .ok_or_else(|| {
            format!(
                "missing {name} on {CPU}.{}",
                manager.attribute("name").unwrap_or("?")
            )
        })?;
    let base = number(child_text(block, "baseAddress")?)?;
    let span = number(child_text(block, "span")?)?;
    if span == 0 || base.checked_add(span - 1).is_none() {
        return Err(format!(
            "invalid address range for {name}: base {base:#x}, span {span:#x}"
        ));
    }
    Ok(AddressRange { base, span })
}

fn number(value: &str) -> Result<u32, String> {
    let parsed = match value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => value.parse(),
    };
    parsed.map_err(|error| format!("invalid 32-bit address or size {value:?}: {error}"))
}
