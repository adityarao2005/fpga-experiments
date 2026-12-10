# Phase 1: Rust firmware on Nios V

Updated: December 7, 2026. Proposed procedure; no Rust firmware, FPGA build,
ELF download, or board test has been completed in this repository. Begin with
[shared setup Step 0](implementation-guide.md#step-0-inventory-the-board-and-establish-a-reproducible-setup).
The exact Nios V variant, tool release, runtime, and memory map are still open.

## 1. Identify the system being programmed

Nios V is a soft processor implementing a RISC-V ISA. Quartus configures FPGA
logic containing that processor, its memory/interconnect, and the accelerator.
A subsequent ELF download loads software into memory reachable by that system.
An ELF download alone cannot create a Nios V processor in the FPGA.

Inspect the supplied Quartus/Platform Designer reference project and record:

- Board revision, FPGA part, Quartus edition/release, and Nios V IP version.
- Processor variant (such as /c, /m, or /g), enabled ISA extensions, and ABI.
- Reset/exception vectors, instruction and data memory ranges, and RAM size.
- Debug/JTAG configuration, console peripheral, and all peripheral addresses.
- Any external memory controller and initialization required before loading.

Do not infer these from the board name or a generic RISC-V tutorial. For
example, the documented [Nios V/m instruction set](https://docs.altera.com/r/docs/683632/26.3/nios-v-processor-reference-manual/instruction-set-reference?contentId=p5D6gnjEFFBYClWDyeqXlA)
is RV32I with Zicsr, while [Nios V/g](https://docs.altera.com/r/docs/683632/25.3/nios-v-processor-reference-manual/instruction-set-reference)
has different extensions. Match the manual to the installed IP release.

Build the reference unchanged first, check timing, and program its `.sof`
with Quartus Programmer over USB-Blaster/JTAG. Run its supplied software example
if available to verify the processor, memory, debug path, and console before
introducing Rust. A vendor C example is useful for isolating hardware problems;
it does not establish Rust runtime compatibility.

## 2. Establish the minimal hardware path

In Platform Designer, retain or create the following connected system:

1. Nios V with debug enabled and suitable clock/reset connections.
2. Instruction/data memory accessible by the processor and download/debug flow.
   On-chip RAM is a simple first option if the firmware fits. Do not assume
   HPS DDR is automatically available to Nios V.
3. A known-readable System ID or version register and writable scratch/LED PIO.
4. A console connected to Nios V, for example JTAG UART, with a matching driver.
5. Later, the custom Avalon-MM matrix peripheral from
   [shared Steps 4–5](implementation-guide.md#shared-step-4-implement-a-small-matrix-addition-accelerator).

Assign non-overlapping ranges, generate HDL, integrate the system into the
Quartus top level, and retain board-correct pin/clock constraints. Compile,
review timing and resource reports, and program the matching `.sof`. Save
`.qsys`/`.sopcinfo` and other generated software handoff metadata as appropriate
for the chosen flow; regenerate software constants when the map changes.

The separate HPS USB-UART is not automatically a Nios V console. If using JTAG
UART, use a compatible host terminal from the selected tool release and keep it
connected when required by the driver. Avoid blocking forever on an absent host.
A fabric UART instead requires explicit wiring, pin assignments, and a driver.

## 3. Build a Rust ELF for that system

This is a bare-metal firmware project, normally using `#![no_std]` and
`#![no_main]`. A desktop Rust CLI using `std`, files, threads, or sockets needs
adaptation; changing the target triple alone is insufficient. Share portable
matrix types/reference math with the later Linux CLI where useful.

Choose a target from [Rust's supported targets](https://doc.rust-lang.org/rustc/platform-support.html)
whose generated instructions are supported by the instantiated core:

| Candidate target | When it may be appropriate |
| --- | --- |
| `riscv32i-unknown-none-elf` | Base RV32I firmware without assuming hardware multiply/divide, atomics, or compressed instructions |
| `riscv32im-unknown-none-elf` | Only when the actual core supports the M extension |

Confirm ABI and required CSR instructions separately. Do not assume A, C, or
floating-point extensions are available. A generic RISC-V runtime also needs
review against Nios V reset, trap, interrupt, and timer behavior.

Before building, provide and review:

- A linker script derived from this system's memory map, locating code, data,
  stack, any heap, and entry point within accessible memory without overlap.
- Startup code that initializes the stack and any required global pointer,
  initializes `.data`/`.bss`, installs appropriate trap handling, and enters Rust.
- A panic handler and a defined halt/reset behavior when the application ends.
- Drivers for the chosen console and aligned MMIO; explicit device ordering
  and cache policy for the selected Nios V implementation.

Use a verified Nios V runtime integration or implement this small startup layer
deliberately. A generated vendor BSP describes the system but is not itself a
Rust runtime. If linking BSP C code, match its ISA/ABI and satisfy its startup,
linker, and library requirements without duplicating initialization.

Build the current RV32IM firmware from the `software` workspace:

```sh
rustup target add riscv32im-unknown-none-elf
cd software
cargo xtask build
```

The task builds `niosv-app` and copies the ELF unchanged to
`software/target/riscv32im-unknown-none-elf/release/niosv-app.elf`.
The Cargo build generates `memory.x` and the Rust base and span constants in
`OUT_DIR` from `hardware/nios_system.sopcinfo`. The linker layout in
`software/niosv-app/memory.x.in` uses the on-chip RAM shared by the Nios V
instruction and data managers. Peripheral constants use the data manager map.
After changing the Platform Designer system, regenerate the `.sopcinfo` and
use the `.sof` built from that same design.

Inspect the ELF with the installed RISC-V `readelf`/`objdump` tools: confirm
ELF32 RISC-V, ISA attributes/ABI, entry point, loadable segment addresses, and
stack/data capacity against the hardware memory map. Confirm linked libraries
and startup code also use supported instructions. Successful linking is not a
board execution test.

## 4. Program hardware, then download and start firmware

From `software`, copy `xtask.local.properties.example` to
`xtask.local.properties` and set `quartus_root` to your local installation.
The local file is ignored by Git. Alternatively, run the tasks in the Nios V
command shell with the vendor tools on `PATH`.

Use `cargo xtask jtag` to see your cable number, the FPGA's position in the
chain, and the Nios V and JTAG UART nodes. The example programming indices
below may differ for your chain. Save the SOF path and programming indices
in the local file if you want to run just `cargo xtask program`.

```powershell
cargo xtask jtag
cargo xtask program --sof '../hardware/output_files/niosv_base.sof' --cable 1 --device 2
# Run the console in a second shell from the same directory.
cargo xtask console
# Back in the first shell, load and run the ELF from the last xtask build.
cargo xtask download
```

With one Nios V core and one JTAG UART, let `download` and `console`
auto-detect their targets. Use `cargo xtask download --help` or
`cargo xtask console --help` for explicit selectors.

For direct tool usage, check release-specific options:

```sh
niosv-download --help
```

1. Power the board and connect its USB-Blaster/JTAG interface according to the
   revision's manual. Select the detected device/cable in Quartus Programmer.
2. Program the compiled `.sof` containing the matching Nios V system. Confirm
   clocks, reset release, and any memory initialization needed by the design.
3. Open the appropriate console if needed, then download the Rust ELF. From
   the directory containing the prepared `app.elf`:

   ```sh
   niosv-download -g -r app.elf
   ```

   Substitute the actual Cargo ELF path, or copy that ELF to `app.elf` first.
   `-r` requests processor debug reset and `-g` resumes execution at the entry
   point. With multiple targets, select cable/device/instance using the options
   reported by the installed tool; do not assume sample indices match your chain.
   See the official [niosv-download reference](https://docs.altera.com/r/docs/743810/25.3.1/nios-v-processor-software-developer-handbook/niosv-download?contentId=rHpPa7bSv0BAs3umgxrHNA).
4. Verify a firmware message and hardware ID, then repeated scratch/LED accesses.
   If execution fails, first compare the loaded `.sof`, ELF memory layout,
   entry/startup, ISA/ABI, reset state, and console configuration.

For software-only changes with the same hardware contract, rebuild and reload
the ELF. Hardware changes require a new `.sof` and matching software map.
Programming the FPGA again discards the running soft processor's state.

This is a development download flow. The JTAG-loaded `.sof` and RAM-loaded ELF
are not a persistent power-on installation. After power loss, repeat hardware
programming and software loading; autonomous configuration/firmware boot is a
separate milestone with its own storage and initialization design.

**Completion check:** rebuild/program/load from recorded steps, observe the
Rust message, read the expected ID, and exercise a writable register repeatedly.
Record actual tool versions, commands, artifact hashes, and observations.

## 5. Add and validate the shared matrix accelerators

Implement the register ABI and arithmetic from shared Steps 4–5, starting with
4×4 integer addition, then subtraction and naive multiplication. Nios V accesses
the peripheral at its own generated base address; no HPS bridge is needed here.
Keep the core separate from the Avalon-MM wrapper so Phase 2 can reuse both.

Keep unsafe Rust access code small, bounds checked, and documented. Volatile
loads/stores do not establish device ordering or prevent cached MMIO: use the
core's documented uncached access/memory configuration and I/O barriers where
required. Write operands, apply required ordering, issue START, poll with a
deadline, then read results after DONE. A timeout needs a defined recovery path.

Compare against a software reference in simulation and on the board. Exercise
reset, repeated commands, boundary/overflow inputs, invalid opcodes, BUSY
behavior, and bus handshakes. Record input/output transfer costs and total
latency as well as compute cycles.

**Phase 1 completion:** the Nios V Rust firmware drives all three accelerators
and results match the reference. Preserve that tested baseline before moving
to the [Phase 2 HPS Linux flow](implementation-guide.md#phase-2-step-1-boot-linux-and-run-a-rust-cli-on-the-arm).
Phase 2 reuses the register contract but gets a separately derived HPS address
map, Linux mapping backend, and ARM build. Keep one processor as accelerator
owner initially; concurrent Nios V/HPS access requires explicit arbitration.
