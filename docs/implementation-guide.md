# DE1-SoC Rust + FPGA implementation guide

Updated: December 7, 2026. This is a proposed implementation plan, not a
record of completed hardware validation. Exact board revision, Nios V variant,
Quartus release, Linux image, and bootloader remain to be selected.

## Architecture and tool choices

Build in two phases, keeping the compute cores and register ABI reusable:

| Phase | Rust execution environment | Accelerator access | Software deployment |
| --- | --- | --- | --- |
| 1 | Bare-metal Nios V soft processor in FPGA fabric | Nios V data interface through Platform Designer interconnect | Program matching FPGA `.sof`, then download/run RISC-V ELF over JTAG |
| 2 | Linux on hard ARM Cortex-A9 HPS | Lightweight HPS-to-FPGA bridge, mapped through UIO or a driver | Copy an ARM Linux CLI binary to the running board |

Nios V is a processor family implementing RISC-V; the FPGA configuration
instantiates that processor and the digital logic. The ELF is software loaded
into its accessible instruction/data memory. The two phases require different
binaries and startup environments, even when they share Rust computation code.

Follow Step 0 below, then the [Phase 1 Nios V bring-up steps](nios-v-bring-up.md).
Implement the shared accelerator contract in Steps 4–5 during Phase 1. After
that baseline works, follow Phase 2 Steps 1–3 here and reuse the accelerator.
Steps 6–7 cover optional host communication and performance work.

In Phase 2, Linux runs on the board's HPS. The ARM schedules work and the FPGA
performs arithmetic. The existing diagram below describes Phase 2:

```mermaid
flowchart LR
    L[Laptop client] -->|USB serial or Ethernet| R[Rust application on HPS Linux]
    R -->|mmap via UIO or driver| B[HPS-to-FPGA bridge]
    B --> C[Control and status registers]
    B --> M[FPGA operand and result buffers]
    C --> A[Matrix compute core]
    M <--> A
```

Select a Quartus Lite or Standard release supporting both Cyclone V and the
chosen Nios V IP and software tools; device support alone is insufficient. Pro does not support this device family. Install
the Cyclone V device support matching the Quartus release. Check the
[edition comparison](https://www.altera.com/products/development-tools/quartus/compare)
and [device support table](https://www.altera.com/developers/software/device-support).

Prefer the Quartus version used by a working reference project for your board
revision initially. A newer tool may require IP migration and a different
bootloader flow. Do not combine old BSP instructions and new tool commands
without checking compatibility. Nios V support also differs by edition and
release; check [AN 980](https://docs.altera.com/r/docs/778829/current/an-980-nios-v-processor-quartus-prime-software-support/features-support-and-microarchitecture?contentId=hbe3roNb6v1IgHayire7Zw)
and first rebuild the supplied Nios V reference project with its matching tools.

| Tool | What you use it for |
| --- | --- |
| Quartus Prime | Project, pin assignments, synthesis, place and route, timing analysis, FPGA programming |
| Platform Designer, called Qsys in older examples | HPS configuration, bridges, interconnect, memories, custom peripheral integration |
| RTL simulator | Verify arithmetic and bus behavior before compiling for the board |
| Rust/Cargo + RISC-V bare-metal target/runtime | Build the Phase 1 Nios V ELF |
| Nios V command-line tools | Download, start, and debug Phase 1 firmware over JTAG |
| Rust/Cargo + ARM Linux cross linker | Compile the Phase 2 CLI and laptop client |
| Linux image + matching BSP/bootloader tools | Boot the HPS and describe devices and mappings |
| Serial terminal, SSH/SCP | Observe boot, deploy applications, communicate with the board |
| Signal Tap, when needed | Observe internal FPGA signals during board debugging |

You need Quartus for hardware work; you do not need to rebuild the FPGA every
time you change Rust software while keeping the hardware contract unchanged.
See the [Standard Edition Platform Designer guide](https://docs.altera.com/r/docs/683364/18.1/quartus-prime-standard-edition-user-guide-platform-designer/platform-designer-system-design-flow?contentId=MV_xOlTN7ls6x7JgwxoFww)
for the system integration workflow. Menu names vary by release.

## Step 0: inventory the board and establish a reproducible setup

1. Read the PCB revision and exact FPGA part marking. Download that revision's
   manual, System CD/reference designs, and Linux resources from
   [Terasic's resource page](https://www.terasic.com.tw/cgi-bin/page/archive.pl?CategoryNo=205&Language=English&No=836&PartNo=4).
   The [download directory](https://download.terasic.com/downloads/cd-rom/de1-soc/)
   also provides BSP resources. Match revisions explicitly.
2. Have the board power supply, microSD card and reader, USB-Blaster cable,
   USB-UART cable, and optionally Ethernet available. Identify connectors from
   the manual before plugging them in.
3. Install Quartus Lite and matching device support on a supported host OS.
   Configure USB-Blaster drivers/permissions and confirm Quartus Programmer
   detects the cable and JTAG chain. For a VM, configure USB passthrough.
4. Install a simulator suitable for your selected tool release. Confirm whether
   its edition needs a license; do not assume installing Quartus activates it.
5. Create `docs/environment.md` recording board revision, FPGA part, host OS,
   Quartus and simulator versions, reference project name, image checksum,
   kernel, bootloader, Nios V variant/IP version/ISA/ABI, Rust version and target,
   runtime, memory map, and cross-toolchain version as selected.

**Completion check:** Quartus can identify the FPGA over JTAG, and you have a
board-matched Nios V reference project. Select Linux boot resources for Phase 2;
Linux is not a prerequisite for Phase 1.

## Phase 2, Step 1: boot Linux and run a Rust CLI on the ARM

The Cortex-A9 is a hard CPU; you prepare boot storage rather than flash Linux
into the processor. The initial flow is Boot ROM → preloader/SPL → U-Boot →
Linux kernel + device tree → root filesystem and CLI. Use a boot chain and HPS
handoff compatible with the selected hardware design.

Use **microSD for the first Linux setup**. Debian armhf is a candidate root
filesystem, but a generic Debian installer/ISO alone does not supply the
DE1-SoC bootloader, kernel, device tree, and hardware settings. Select and record
a board-compatible image or assemble these pieces deliberately.

Cyclone V Boot ROM sources are SD/MMC, QSPI, NAND, and FPGA fabric; USB is not
a direct boot source. A suitably configured U-Boot may load later boot files
from USB storage, or Linux may use a USB root filesystem after booting from
microSD. Both require the appropriate controller/storage/filesystem support
and board-specific configuration; neither USB path is validated here. See
[Altera's boot-source reference](https://docs.altera.com/r/docs/683360/18.0/an-796-cyclone-v-and-arria-v-soc-device-design-guidelines/boot-source?contentId=65YfHuZ0dYmsKIX6fsF1iA).
USB-Blaster programs/debugs the FPGA, and USB-UART carries serial traffic;
neither substitutes for Linux boot storage.

Start with a board-matched Linux image rather than building an entire OS.
Keep a backup of the original image. Imaging a microSD overwrites its contents:
identify the removable device carefully and follow the image's instructions.
Use the manual's boot-switch settings and serial parameters for that image.

1. Write the image, connect USB-UART, open a terminal, and boot the board.
2. Save a boot log showing the bootloader, kernel, and successful login.
3. Record `uname -a`, `uname -m`, `cat /etc/os-release`, and the libc version
   if available. Check networking with the image's configuration tools.
4. Install a Rust target and an ARM hard-float Linux linker on the development
   machine. A likely target is `armv7-unknown-linux-gnueabihf`, but confirm the
   image's ABI and runtime compatibility first.

Example after installing an appropriate GNU cross-toolchain:

```sh
rustup target add armv7-unknown-linux-gnueabihf
cargo new software/board-app
```

In `software/board-app/.cargo/config.toml`:

```toml
[target.armv7-unknown-linux-gnueabihf]
linker = "arm-linux-gnueabihf-gcc"
```

Build from that crate's directory:

```sh
cargo build --release --target armv7-unknown-linux-gnueabihf
```

Copy the binary with SCP if SSH is available, or through the SD card filesystem
after shutting down/unmounting it correctly. Run it on the board.

`rustup target add` installs Rust target libraries; it does not install the
system linker or a compatible libc sysroot. A modern host cross-toolchain can
produce binaries requiring a newer glibc than an old vendor image supplies.
Use a matching sysroot/toolchain or deliberately update the image. Consult
[Rust ARMv7 target requirements](https://doc.rust-lang.org/rustc/platform-support/armv7-unknown-linux-gnueabi.html)
and [rustup cross-compilation guidance](https://github.com/rust-lang/rustup/blob/main/doc/user-guide/src/cross-compilation.md).

**Completion check:** an ARM Rust binary prints a message on the board after a
fresh boot. No accelerator is needed yet.

## Phase 2, Step 2: build the smallest HPS-to-FPGA system in Quartus

Begin with a working Terasic HPS reference design for your board revision.
Preserve its HPS DDR configuration and pin assignments. Start by compiling it
unchanged to distinguish tool installation problems from design changes.

Then use Platform Designer:

1. Open the reference `.qsys` system and its Cyclone V HPS component.
2. Enable the lightweight HPS-to-FPGA master interface if it is not enabled.
3. Add an Avalon-MM peripheral such as an output PIO connected to a spare
   FPGA user LED, and preferably a System ID component.
4. Connect the HPS lightweight master to those peripherals through the generated
   interconnect. Platform Designer handles the AXI-to-Avalon adaptation.
5. Connect each peripheral's clock and reset using the reference design's
   supported clock/reset scheme. Do not leave reset or bridge clocks floating.
6. Assign non-overlapping address ranges. Save the address map with the design.
7. Generate HDL, integrate the generated system into the Quartus top level,
   connect exported LED signals, and include the generated project files as
   directed by your release. Reuse verified board pin and I/O assignments.
8. Compile. Inspect errors, critical warnings, resource usage, clock constraints,
   and TimeQuest timing results. A successful synthesis alone is insufficient.
9. Program the resulting `.sof` through Quartus Programmer for initial testing.
   This configuration is volatile; boot-time loading is a separate task.

The lightweight bridge is a 32-bit interface intended for accesses to FPGA
peripherals. Use the [Cyclone V HPS bridge reference](https://docs.altera.com/r/docs/683126/21.2/cyclone-v-hard-processor-system-technical-reference-manual/hps-to-fpga-and-lightweight-hps-to-fpga-bridges?contentId=~nn50kFKs2zDCenAK1bFmQ)
when interpreting the CPU-visible address map.

### Keep the boot chain consistent

Cyclone V boot software consumes hardware handoff settings for HPS clocks,
pin multiplexing, and SDRAM. If you change those settings, regenerate/rebuild
the corresponding boot components using the flow for your chosen BSP. Keeping
the reference HPS settings intact simplifies initial bring-up. FPGA peripheral
changes still require the software/device tree to agree with the new map.
See the [Altera bootloader developer center](https://www.altera.com/developers/embedded-software/soc-bootloader).

Do not program an unrelated full design over a running HPS application accessing
the fabric. Stop accesses and follow the selected BSP's bridge isolation and
configuration sequence. Either use a documented boot-time FPGA load or a
supported Linux FPGA manager/region flow. The exact commands depend on the
kernel and image; there is no universal sysfs command sequence. The
[Linux FPGA subsystem documentation](https://cdn.kernel.org/doc/html/latest/driver-api/fpga/intro.html)
explains the manager, bridges, and regions.

**Completion check:** the new system meets its timing constraints, the FPGA
loads successfully, and Linux remains usable with the matching hardware/boot setup.

## Phase 2, Step 3: access a register from Rust

Accelerator registers occupy peripheral MMIO address space, not ordinary HPS
RAM. Linux maps that device resource into the CLI's virtual address space;
operand/result buffers can initially be FPGA-local memories behind the same
interface. Shared HPS DDR and DMA are later milestones.

First establish a known-readable register, then test a writable scratch or LED
register. A bad fabric access can hang the processor bus, so verify the loaded
design, clock, reset, and enabled bridge before trying an address.

1. Derive the CPU physical address from the HPS bridge window plus the
   Platform Designer peripheral offset. Check address units and the full span.
   The component's Avalon address signal may count words while documentation
   lists byte offsets; make that conversion explicit.
2. For a one-off controlled prototype, `/dev/mem` may be usable if the kernel
   permits it. Map the intended peripheral range, accounting for page alignment.
   Do not use a guessed physical address or map arbitrary RAM.
3. For the maintained interface, expose the register resource through UIO or a
   small platform driver. This requires kernel support and a device-tree node
   with the correct translated resource, compatible binding, and driver match.
   Adding a node alone does not guarantee a `/dev/uioN` device.
4. For UIO, identify the device by name and inspect its `maps/mapN` metadata in
   sysfs rather than assuming it is always `uio0`. Map the proper map index and
   honor its offset and size. See the [UIO HOWTO](https://www.kernel.org/doc/html/latest/driver-api/uio-howto.html).
5. Wrap mapping ownership and aligned 32-bit accesses in a small Rust module.
   Check offsets against the mapping bounds and unmap only when access stops.
   Read the hardware ID before allowing commands.

Use `read_volatile`/`write_volatile` for actual register loads/stores, not plain
pointer dereferences. Their guarantees concern compiler treatment of volatile
accesses; they do not configure ARM device-memory mappings or solve cache and
device ordering. Establish those through the mapping/driver and ARM-specific
I/O ordering requirements. A Rust atomic fence is not a substitute for a
documented device I/O barrier strategy. See
[Rust volatile access documentation](https://doc.rust-lang.org/std/ptr/fn.write_volatile.html?search=std%3A%3Avec).

**Completion check:** Rust reads a stable expected hardware ID and controls a
scratch register/LED repeatedly across reset and reboot.

## Shared Step 4: implement a small matrix addition accelerator

Use this section during Phase 1 through the Nios V data interface, then reuse
it during Phase 2 through the HPS bridge. Preserve byte offsets and semantics;
record each processor's separately generated peripheral base. The Phase 2
integration references below apply when that phase is reached.

The following contract is a project proposal, not a vendor-provided IP block.
Start with fixed 4×4 matrices and signed 32-bit integer operands. Use row-major
layout and define addition/subtraction as wrapping modulo 2^32. The Rust
reference must use matching wrapping arithmetic.

Use local FPGA buffers and a simple state machine. Initially, Rust writes
operands through MMIO, starts the engine, polls with a deadline, and reads back
the result. No DMA or HPS DDR access is required.

Proposed register and buffer layout, all offsets in **bytes** relative to your
custom peripheral base:

| Offset | Register | Proposed semantics |
| --- | --- | --- |
| `0x000` | ID_VERSION | Read-only, fixed project signature and ABI version |
| `0x004` | COMMAND | Write bit 0 START; bit 1 ACK clears sticky completion/error; not simultaneously |
| `0x008` | STATUS | Read-only: bit 0 BUSY, bit 1 DONE, bit 2 ERROR |
| `0x00C` | OPCODE | 0 addition, 1 subtraction; reserve 2 for multiplication |
| `0x010` | ERROR_CODE | Read-only, 0 means no error |
| `0x014` | CYCLES | Read-only, compute cycles for last completed command |
| `0x100–0x13F` | A | Sixteen signed 32-bit operands |
| `0x200–0x23F` | B | Sixteen signed 32-bit operands |
| `0x300–0x37F` | C | Reserved for sixteen signed 64-bit results, low word then high word |

For add/subtract, sign-extend each wrapped 32-bit result into its 64-bit result
slot. The larger output slots let multiplication reuse the layout later. Specify
little-endian word encoding and have software combine the two words explicitly.

Define before coding: reset clears status, opcode, counters, and control state;
buffer contents are unspecified until written/computed. Accept START only when
idle and after prior completion is acknowledged. Ignore operand/config writes
while busy; ignore a second START while busy. Reject invalid opcodes while idle
with a sticky error and no execution. Define unsupported/misaligned accesses and
byte-enable behavior explicitly. Read results only after DONE; lock ownership to
one application initially. A software deadline detects failure but does not
cancel computation: recovery requires a documented reset path.

Implementation tasks:

1. Build and simulate the compute core independently of Avalon.
2. Add the register/buffer wrapper. Use a short read latency and document it.
   Never hold a bus read pending for the entire matrix operation.
3. Package it with Component Editor, including clock, reset, Avalon-MM signal
   roles, address units, read timing, and span. Keep the generated `_hw.tcl`
   component definition under version control with the RTL.
4. In Phase 1, extend the Nios V peripheral system and reload its matching
   hardware/ELF. In Phase 2, extend the Step 2 HPS system and use the established
   bridge-safe sequence. Regenerate, compile, and check timing in either case.
5. Extend Rust: acknowledge old status, write A/B and opcode, apply required I/O
   ordering, START, poll until DONE/ERROR/deadline, then read and compare C.

Use [Creating Platform Designer components](https://docs.altera.com/r/docs/683364/18.1/quartus-prime-standard-edition-user-guide-platform-designer/creating-platform-designer-components?contentId=w61jF0iMoT3CoW~BUKu9ug)
and the [Avalon interface specification](https://cdrdv2-public.intel.com/667068/mnl_avalon_spec-683091-667068.pdf)
for the wrapper, especially transfer acceptance, byte enables, wait states, and
read-response timing. Match the wrapper to its declared interface properties.

**Completion check:** simulation and board results match Rust for zeros,
negative values, boundary values, overflow, repeated commands, and reset.
Exercise writes during BUSY and invalid commands in simulation too.

## Shared Step 5: add subtraction and naive matrix multiplication

Subtraction can reuse the add datapath with the wrapping semantics above.
For multiplication, begin with a single multiply-accumulate datapath reused
across the three nested loops:

```text
for i in 0..4:
    for j in 0..4:
        accumulator = 0
        for k in 0..4:
            accumulator += A[i,k] * B[k,j]
        C[i,j] = accumulator
```

Use signed 32×32-bit products with a signed 64-bit accumulator and explicitly
define accumulator addition to wrap modulo 2^64. Even four full-range signed
32-bit products can exceed a signed 64-bit sum. Use an i128 software reference
with explicit final wrapping, or carefully matched wrapping i64 operations.
Extend operands correctly in RTL; expression sizing and signedness need review.

Account for memory-read and multiplier pipeline latency in the state machine.
Verify index progression, accumulator clearing for every output, final product
inclusion, and completion after the final result write. Review Quartus reports
to see whether multipliers infer DSP resources and whether timing closes.

Test identity, zero, signed values, asymmetric input matrices that reveal
transposition, random cases, and overflow. If adding variable dimensions later,
version the ABI and validate shapes, capacities, and indices before START.

**Completion check:** the same board command path supports all three operations,
and hardware results match the software reference across repeated jobs.

## Step 6: add the laptop protocol

The board has separate USB-Blaster and USB-UART connections. Use USB-Blaster
for Quartus/JTAG and USB-UART for serial traffic. Its Type-A USB connectors are
host ports, not a ready-made laptop-to-board USB device link. Confirm the
physical layout in the [Terasic board specifications](https://www.terasic.com.tw/cgi-bin/page/archive.pl?CategoryNo=165&Language=China&No=836&PartNo=2)
and your revision's manual.

After the Phase 2 local CLI works, optionally add a Rust service on the HPS
and a laptop client. Define a framed
request containing protocol version, request ID, opcode, dimensions, payload
length, operands, and a checksum if using serial. Responses carry the matching
request ID, status, output shape/type, and results. Bound all lengths before
allocating or writing MMIO. Serialize accelerator access initially.

If using the HPS UART also used as the Linux console, a terminal, login getty,
and application cannot safely own it simultaneously. Establish another access
path such as SSH, then configure console/getty ownership deliberately. Keep
serial for bring-up and use a TCP service over Ethernet for larger jobs if that
is simpler. TCP still requires application message framing.

**Completion check:** the laptop submits a matrix job, receives a verified
result, and can recover from a malformed request or disconnected client.

## Step 7: measure first, then improve data movement and parallelism

Record CPU reference time, input transfer time, FPGA cycles, result transfer
time, and total laptop round-trip time. Benchmark both tiny and larger batches;
keep the CPU implementation optimized enough for a meaningful comparison.

Only after those measurements, choose the next change:

- Larger FPGA buffers or tiled matrix multiplication to reuse operands.
- Multiple MAC units, pipelining, and banking/duplicating memories to supply
  enough operands each cycle. More multipliers alone do not supply bandwidth.
- Bulk transfers through a suitable wider bridge or a DMA engine, keeping
  control on the lightweight bridge.
- Interrupt-driven completion if polling overhead matters.

DMA is a separate integration milestone. Select the engine and fabric-to-HPS
memory path, reserve/allocate buffers through an appropriate kernel mechanism,
use DMA-visible addresses, define ownership, and implement cache maintenance
and barriers through the Linux DMA API/driver as required. A Rust heap pointer
or userspace virtual address is not a DMA address. Start with a verified memory
copy before letting the accelerator access HPS DDR.

**Completion check:** report an end-to-end improvement, resource use, timing
results, and correctness for the optimized design against the baseline.

## Later: inference and cryptography

For inference, first implement a small fixed-point dense layer using the matrix
path plus bias and activation. Specify quantization scale, accumulation,
rounding, and saturation, and compare outputs with a software model.

For crypto, keep experimental cores behind the same command shell and validate
against official known-answer vectors for the selected primitive. Mathematical
correctness alone does not establish side-channel resistance or secure key
handling.

## What to commit and what to record

Suggested layout as implementation begins:

```text
hardware/rtl/             Compute cores and register wrappers
hardware/platform/        Platform Designer source and custom IP metadata
hardware/quartus/         Project, board assignments, timing constraints
sim/                      Testbenches and reference vectors
software/niosv-app/       Bare-metal Nios V firmware, startup, linker script
software/board-app/       ARM Linux Rust CLI and MMIO mapping wrapper
software/common/          Shared no_std-compatible types/reference math, if needed
software/host-cli/        Laptop client
docs/                     Environment, register ABI, boot/load instructions
```

Commit source `.qsys`, custom `_hw.tcl`, project/settings, constraints, RTL,
software, and reproducible build/load instructions. Keep vendor-generated
build caches, SD images, and tool installations out of source control. Record
how to regenerate derived files and preserve handoff artifacts with a release
when needed to reproduce its bootloader. Associate each tested bitstream with
its software ABI version, image, and source revision.

The next concrete task is to inspect the existing Nios V reference design,
record its exact processor variant and memory map, and rebuild/program it
unchanged. Then establish a compatible Rust startup/linker configuration and
load a hello-world ELF before integrating the shared matrix accelerator.
Fill in exact artifact paths, tool versions, addresses, and later Linux boot
commands as those environments are selected and verified.
