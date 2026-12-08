# Rust on FPGA

Hardware/software computation on the Terasic DE1-SoC, built in two phases:

1. **Nios V firmware:** program the FPGA design with Quartus, compile bare-metal
   Rust for its Nios V RISC-V processor, then load and run the ELF with
   `niosv-download`. Control custom matrix accelerators through MMIO.
2. **ARM Linux CLI:** boot embedded Linux on the hard Cortex-A9 HPS, initially
   from microSD, and run a Rust CLI controlling the same accelerator RTL through
   the HPS-to-FPGA bridges. Debian is a candidate; the image is not selected yet.

Start with the [implementation guide](docs/implementation-guide.md) for shared
setup, the register contract, and Phase 2. The [Phase 1 Nios V guide](docs/nios-v-bring-up.md)
covers the hardware, Rust ELF requirements, and download/run workflow.

The project is currently in the planning stage; hardware and software have not
yet been implemented or validated on a board.
