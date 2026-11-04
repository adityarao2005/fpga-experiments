# Project direction

Build a hardware/software computation platform on the Terasic DE1-SoC
(Altera Cyclone V SoC), eventually supporting inference workloads. Initial
accelerators cover matrix addition, subtraction, and naive multiplication;
later work may explore cryptographic primitives and concurrent computation.

## Preferred architecture

- Prefer a Rust application on the hard ARM Cortex-A9 HPS, initially under
  Linux, communicating with custom Verilog/SystemVerilog accelerators through
  memory-mapped HPS-to-FPGA bridges.
- Nios II or another soft processor is an exploratory alternative, not the
  default. Keep compute cores separable from the processor-facing interface.
- Use the lightweight bridge for control/status registers and small initial
  transfers. Introduce buffered bulk transfers or DMA only after a working,
  measured baseline exists.
- Use the separate USB-to-UART connection for initial host communication;
  Ethernet is a candidate for larger transfers. Keep USB-Blaster/JTAG available
  for programming and debugging. Verify connector details against the board
  revision before giving physical setup instructions.

## Implementation principles

- Start with a minimal end-to-end register read/write and a small matrix
  operation before building a general accelerator framework.
- Specify matrix dimensions, layout, element types, signedness, overflow,
  accumulator width, and rounding before implementing an operation. Begin
  with integer arithmetic; choose fixed point or floating point deliberately.
- Document the hardware/software register contract: offsets, access widths,
  reset values, commands, completion/error behavior, and hardware version.
  Take physical addresses from the generated hardware design, not assumptions.
- Keep Rust MMIO unsafe code small and documented. Volatile access alone does
  not establish device-memory attributes, CPU/device ordering, or DMA cache
  coherency. Address these explicitly when relevant.
- Verify bridge enablement, clocks, resets, FPGA configuration, and the Linux
  memory mapping/device-tree setup during bring-up. A temporary /dev/mem
  prototype is acceptable; prefer UIO or a suitable driver as the interface
  matures. Reserve DMA buffers and handle coherency before enabling DMA.
- Compare RTL results with a software reference and test reset, repeated
  commands, boundary sizes, overflow semantics, and bus handshakes. Use
  simulation for RTL and board tests for integration; report which ran.
- Measure end-to-end latency and transfer cost alongside compute throughput.
  Do not assume hardware acceleration beats CPU execution for small workloads.
- Treat cryptographic accelerators as experimental unless separately
  validated for their intended security properties.

## Repository conventions

The repository starts empty. Introduce directories and tooling only as needed;
likely areas are hardware, Rust software, simulation, and documentation.
Document exact Quartus/Platform Designer, simulator, Rust target, Linux image,
and board revision when selected. Do not claim builds, timing closure, or board
validation without actually performing them. Avoid committing generated build
outputs, vendor installations, or board images.
