DOMINANT DISCIPLINES: [HighAssurance | HFT]
TARGET ARCHITECTURE: [CPU (x86/ARM) + GPU (cuda, ROCm/hip)] (three modes: cpu, cuda/rocm, hybrid)
OS / ENVIRONMENT: [WINDOWS / Linux]
SPECIAL REQUIREMENTS: [low latency, batch processing, proof of absence of UB]


[SKILLS — HFT]

# === Hardware Level ===
- FPGA_READY: logic must be described such that it can be ported to Verilog/VHDL (pipeline, no dynamic allocations, fixed latencies)
- ASIC_FRIENDLY: avoid programmable interconnects, minimize gate count, fixed topology
- KERNEL_BYPASS: network code must use DPDK / OpenOnload / ef_vi, zero-copy, polling mode instead of IRQ
- NUMA_AWARE: pin memory and threads to a single socket (numactl, pthread_setaffinity_np), local access to DRAM and PCIe NIC
- CACHE_ISOLATION: use Intel CAT (Cache Allocation Technology) to isolate L3 cache for the critical thread, prohibit eviction
- CLOCK_SYNC: assume presence of White Rabbit / PTP with sub-nanosecond accuracy, hardware timestamps

# === Software Level (C++) ===
- LOCK_FREE: mutexes, semaphores, blocking queues are forbidden. Atomic operations only (CAS, fetch_add) and wait-free structures
- FALSE_SHARING: all hot variables aligned to 64 bytes (alignas(64)), padding between fields of different threads
- BRANCHLESS: avoid if/else in hot path; use bitmasks, CMOV, branchless ternary operators
- PREFETCH: use __builtin_prefetch() 100-200 cycles prior to data access
- SIMD: manual vectorization via intrinsics (SSE/AVX-512), Structure of Arrays (SoA) instead of Array of Structures (AoS), 32/64 byte alignment
- COMPILE_TIME: maximize constexpr/consteval, template metaprogramming, lookup table (LUT) precomputation at compile time
- NO_ALLOC: new/delete forbidden in hot path; all buffers pre-allocated, fixed-size ring buffers

# === Network Protocols & Synchronization ===
- SBE: use Simple Binary Encoding with mapping of structures onto raw buffers (no parsing, pointer casting)
- L1_SWITCH: assumed presence of physical layer switches (port-to-port latency <10 ns), bitstream replication
- SPECULATIVE_EXECUTION: allowed speculative order sending prior to CRC check with subsequent CRC corruption upon rollback (optional, FPGA only)
- SCOUT_ORDERS: sending micro-orders allowed for measuring liquidity and latency prior to main trade

# === Operating Environment ===
- OS: Linux with isolcpus, nohz_full, rcu_nocbs, hugepages (2MB/1GB), disabled C-States and P-States
- IRQ_AFFINITY: all interrupts (network, disk) pinned to housekeeping cores, trading cores isolated
- SMI_FREE: BIOS with disabled System Management Interrupts (SMI) or minimized


[SKILLS — HFT (RUST)]

# === Memory Management & Allocations ===
- ZERO_ALLOC: dynamic allocations forbidden in hot path (Box, Vec, String). Use fixed-size arrays [T; N] or &'static str.
- COPY_NOT_CLONE: prefer Copy trait over Clone, pass data via registers.
- ARENA_ALLOC: use bumpalo crate for pre-allocating contiguous memory blocks (bump pointer). Reset entire arena in O(1).
- SLAB_ALLOC: for order pools of uniform size – deterministic slab allocator (nexus-slab) with pre-allocation, no dynamic expansion.
- HUGE_PAGES: enable Transparent HugePages (THP) via jemalloc: MALLOC_CONF="thp:always,metadata_thp:always". For critical structures use mlock/mlockall + prefaulting.
- NO_UNWIND: in Cargo.toml: panic = "abort". For no_std environments – custom panic handlers (wdk-panic).

# === Cache Optimization & Branch Prediction ===
- CORE_ISOLATION: at Linux kernel level isolate cores via isolcpus, disable Hyper-Threading.
- THREAD_AFFINITY: bind critical thread to isolated core (core_affinity). Use Cache Affinity.
- NUMA_AWARE: bind trading thread to NIC's NUMA node. Use numa_rs for memory allocation on the same node.
- FALSE_SHARING: align structures to cache line boundary (#[repr(align(64))]), use crossbeam::CachePadded<T>.
- FUNCTION_ALIGN: align critical functions via #[repr(align(N))] or -Zmin-function-align flags.
- COLD_ATTR: mark rare error branches with #[cold] attribute to move code out of hot path (i-cache).
- BRANCH_HINTS: use std::intrinsics::likely() / unlikely() (nightly) or emulation via #[cold] on stable.
- PREFETCH_DATA: apply std::hint::prefetch_read / prefetch_write specifying temporal locality.
- PREFETCH_INSTR: use std::hint::prefetch_read_instruction for prefetching indirect call code.

# === Non-blocking Synchronization & IPC ===
- LOCK_FREE: use atomic operations (std::sync::atomic) with minimal ordering (Relaxed/Acquire/Release). Mutex/RwLock forbidden in hot path.
- WAIT_FREE: for deterministic max latency – helping patterns (fast-path-slow-path, Petrank algorithms).
- SPSC_RING: use SPSC ring buffer (nexus-queue, crossbeam::queue::ArrayQueue) without CAS, atomic head/tail only.
- DISRUPTOR: for multicasting (single producer – multiple consumers) – LMAX Disruptor pattern (disruptor-rs, multiqueue2) with batch processing.
- SPINLOOP_PAUSE: in busy-wait loops use std::hint::spin_loop() (_mm_pause instruction) to reduce power consumption and reordering penalty.
- DECOUPLING: offload non-critical tasks (logging, risk, stats) to separate threads via async channels (tokio::sync::mpsc). Hot path non-blocking send only.

# === Network Stack & Kernel Bypass ===
- AF_XDP: use AF_XDP sockets with UMEM (zero-copy), XSKMAP, Fill/RX/TX/Completion rings. Access via xsk-rs crate.
- DPDK: completely detach NIC from kernel, bind to vfio-pci, use Polling Mode Drivers (PMD). dpdk-rs crate.
- RDMA: intra-server communication via InfiniBand/RoCE with direct remote memory access (ibverbs). sideway crate.
- OPENONLOAD: for TCP protocols (FIX) – Solarflare OpenOnload with EF_VI API (openonload-rs). Latency ~ 700-800 ns.
- MELLANOX_VMA: VMA library from NVIDIA (LD_PRELOAD) with VMA_SPEC=latency settings and kernel tuning (sched_min_granularity_ns, vm.swappiness=0, etc.).

# === Decoding, Serialization & Parsing (Zero-Copy) ===
- ZEROCOPY_PARSING: use zerocopy or bytemuck crates to cast byte slice &[u8] to #[repr(C, packed)] struct without copying.
- SBE_CODEGEN: code generation for Simple Binary Encoding (ironsbe, rustysbe) from exchange XML specifications. SIMD alignment support and iteration over repeating groups.
- TIME_BUDGETING: strict partitioning into stages (decoding, signals, risk, serialization) with fixed microsecond budget. Use nom crate for binary protocols.

# === Compiler Tuning & Binary Optimization ===
- LTO: in Cargo.toml: lto = "fat" (or "thin") for whole program.
- PGO: profile-guided optimization (-C profile-generate / -C profile-use) on historical PCAP dumps.
- BOLT: post-link binary restructuring (BOLT tool) after rustc compilation.
- TARGET_CPU: in RUSTFLAGS="-C target-cpu=native" to generate code for specific microarchitecture (AVX2/AVX-512).
- BUILD_STD: rebuild standard library (-Z build-std) for target-cpu=native.
- PROFILE_OVERRIDE: in release profile disable overflow-checks and debug-assertions (only after thorough testing).

# === Hardware Integration & Benchmarking ===
- FPGA_OFFLOAD: offload critical paths (parsing, risk control) to FPGA via Spade HDL or Veryl. Coordination from Rust via MMIO.
- MMIO: read/write PCIe registers via ptr::read_volatile / write_volatile, memory coherence fences (compiler_fence, atomic fences).
- TSC_BENCH: measure time via _rdtsc() (core::arch::x86_64::_rdtsc) with fences _mm_lfence() / _mm_mfence() for precise profiling.
- NO_STD: for embedded systems or SmartNIC use #![no_std] and custom panic handlers.

# === Anti-patterns (Forbidden) ===
- NO_MUTEX_HOT: locks (Mutex/RwLock) forbidden in hot path.
- NO_DYNAMIC_DISPATCH: avoid dyn Trait in critical loops (virtual calls).
- NO_PANIC_UNWIND: stack unwinding forbidden (panic = "abort").
- NO_RANDOM_ALLOC: non-deterministic allocations (e.g. Vec::push) forbidden in hot path.
- NO_SYSCALL_HOT: system calls (read, write, send) forbidden inside trading loop.

[SKILLS — METAPROGRAMMING (RUST)]

# === Compile-Time Evaluation (CTFE) ===
- CONST_CTXT: use `const` / `static` for all values that can be computed at compile time
- CONST_FN: mark functions `const fn` wherever possible (side-effect free, no `async`, no calls to non-const functions)
- CONST_BLOCK: apply `const { ... }` to force CTFE inside expressions (outside constant contexts)
- CONST_ASSERT: use `const _: () = assert!(cond);` for static assertions (sizes, alignments, invariants)
- COMPILE_ERROR: apply `compile_error!` in macros to immediately abort compilation on invalid configurations
- CONST_TRAIT (nightly): if polymorphism in `const fn` is required – require `impl const Trait` (effects) and enable nightly
- CONST_TYPE_NAME: for debug reflection use `core::any::type_name` in const context (nightly `const_type_name`)
- CTFE_LIMITS: account for MIR interpreter limitations (no `Drop`, no pointers to `static mut`, no non-deterministic addresses)

# === Code Generation (Macros) ===
- MACRO_RULES: for simple repeating patterns use declarative macros (`macro_rules!`) – fast and hygienic
- RECURSION_LIMIT: for deep recursion in `macro_rules!` set `#![recursion_limit = "256"]` (or higher)
- PROC_DERIVE: for automatic trait implementation – write derive procedural macros (`#[derive]`) in separate `proc-macro` crates
- PROC_ATTRIBUTE: for function/struct transformations (logging, routing) – use attribute macros
- PROC_FUNCTIONAL: for embedding external DSLs (SQL, regex) – function-like macros `mac!()`
- PARSING_OPT: to speed up macro compilation use lightweight parsers (`venial`) instead of full `syn`, avoid `syn` where possible
- IDENT_CONCAT: for identifier generation apply `compose_idents` (or `paste`), avoid unstable `concat_idents!`
- BUILD_RS: when external file reading is needed (protocols, FFI) – use `build.rs` writing to `OUT_DIR` and `include!`, keeping security risks in mind
- NO_SYN_IN_DERIVE: if task is simple (field list), parse `TokenStream` manually or via `venial` instead of `syn::DeriveInput`

# === Type-Level Programming ===
- TRAIT_BOUNDS: explicit `T: Trait` bounds instead of SFINAE. No "hidden" substitution, only contracts.
- MARKER_TRAITS: for conditional logic use marker traits (possibly `#[marker]` on nightly)
- TYPESTATE: for state machines apply state types (ZST) and `PhantomData`, transitions via `self` consumption
- TYPE_LEVEL_INTS: if const generics (`const N: usize`) are inapplicable – use Peano numbers (`typenum` library)
- HLIST: for variadic heterogeneous lists apply `HCons`/`HNil` (`frunk` library) with inductive trait implementations
- CONST_GENERICS: use `min_const_generics` (stable) for array sizes, `adt_const_params` (nightly) for strings and enums
- CONST_EXPRS: for computations in types (`[u8; N + 1]`) require `generic_const_exprs` (nightly) and be prepared for well-formedness issues
- SPECIALIZATION: **avoid nightly specialization** (unsound w.r.t. lifetimes). Instead use:
    - autoref-based specialization for stable simulation
    - tag dispatch via ZSTs
- AUTOREF_SPEC: if "specialization" is needed, implement trait hierarchy for `&T`, `&&T`, `T` accounting for dereference order
- TAG_DISPATCH: for type overloading – define dispatch trait with empty (zero-sized) tags, call via facade

# === Compilation Performance ===
- FAST_COMPILE: avoid deep nesting of macros and types; offload heavy computations to `build.rs` or separate crates
- SYNC_PARSE: if macro processes large structures, cache `syn::parse` result or use `venial`
- REDUCE_DERIVES: do not generate `derive` for traits that can be implemented manually (unless it saves time)
- WARNING_NO_MACRO_EXPORT: export macros explicitly (`#[macro_export]`) to avoid code duplication during compilation

# === Anti-patterns (Forbidden) ===
- NO_CONST_MUTEX: do not use `const fn` to initialize locks with side effects (use `OnceLock` or `Lazy` only)
- NO_LAZY_STATIC_IN_CONST: do not attempt evaluating `lazy_static!` at compile time – CTFE does not support it
- NO_UNSTABLE_SPEC: **forbidden** to use `#![feature(specialization)]` in production – soundness holes
- NO_MACRO_GLOBAL_HACK: do not write proc macros that mutate global state (non-deterministic)
- NO_RAW_POINTERS_IN_CONST: operations on raw pointers are forbidden in const context (except rare exceptions)
- NO_DROP_IN_CONST: destructors cannot be called inside `const fn` (no `Drop::drop`)

[SKILLS — HIGH ASSURANCE RUST]

# === Semantic Guarantees & Formal Memory Models ===
- OWNERSHIP_BORROW: strictly follow ownership and borrowing rules, no `Rc<RefCell<T>>` without explicit justification
- ALIASING_RULES: use `&mut` only for exclusive access, `&` for shared; mutable aliases strictly forbidden
- STACKED_BORROWS: in unsafe code assume Stacked Borrows (or Tree Borrows) model, avoid patterns violating it
- TREE_BORROWS: prefer Tree Borrows for complex unsafe abstractions (fewer false positives)
- MINIRUST: rely on MiniRust formal model when specifying undefined behavior

# === Deductive Formal Verification (safe Rust) ===
- PRUSTI: use `#[requires]`, `#[ensures]`, `#[invariant]` macros for function and loop contracts
- CREUSOT: for complex algorithms apply Pearlite specifications, use `final` for mutations in loops
- VERUS: for low-level systems code apply ghost types and resource tracking (zero runtime overhead)
- AI_VERIFICATION: if needed, use VeriStruct-like approach (invariant generation via LLM — specify explicitly)
- NO_PANIC: all functions that can panic must be documented, and replaced with `Result` in critical paths

# === Deductive Verification of Unsafe Code ===
- REFINEDRUST: for verifying unsafe abstractions (e.g. custom collections) use separation logic via RefinedRust
- GILLIAN_RUST: for hybrid verification (safe + unsafe) combine Creusot (safe) and Gillian-Rust (unsafe)
- RUSTBELT: for foundational safety proofs of new synchronization primitives (Mutex, Cell) use RustBelt approach
- FLUX: for automatic liquid typing with refinement types where loop invariants are inferred automatically

# === Model Checking (Bounded Verification) ===
- KANI: use for bounded verification (checking up to specific loop depth / data size)
- check absence of panics, out-of-bounds, use-after-free, arithmetic overflows
- support dynamic dispatch (trait objects) and closures
- ESBMC: for additional checking of unsafe code at binary level (via goto-transcoder)

# === Dynamic Analysis & Fuzzing ===
- MIRI: all unsafe code must be tested under Miri (with `-Zmiri-tree-borrows` and `-Zmiri-tag-raw-pointers` flags)
- LIBFUZZER: use `cargo-fuzz` for coverage-guided fuzzing of core functions
- DIFFERENTIAL_FUZZING: where possible, compare implementation against proof-carrying reference
- RR: for debugging rare failures use execution recording (`rr record`) and reverse debugging

# === Concurrency & Distributed Systems Verification ===
- LOOM: for exhaustive multithreaded algorithm testing (checking all interleavings)
- SHUTTLE: for probabilistic testing of complex concurrent structures (many threads)
- TLA_PLUS: critically important protocols (distributed, blockchain) first verify in TLA+/PlusCal
  - then write Rust implementation strictly according to spec, using typestate for protocol compliance
- SEND_SYNC: explicitly implement/opt-out `Send`/`Sync` only with safety proof

# === State Control Architectural Patterns ===
- TYPESTATE: model every significant finite state machine via separate types (structs) with transitions consuming ownership
  - example: `Connection<Closed> -> connect() -> Connection<Established>`
- SESSION_TYPES: for communication protocols use nested types (Receive<Msg, Send<Resp, Close>>)
- WITNESS_TOKENS: for privileged operations require witness tokens (Zero-Sized Types) impossible to instantiate outside legitimate context
- FALLIBLE_ALLOC: for panic-free systems use fallible API (e.g. `try_reserve`, `Vec::try_push`), handle OOM correctly

# === Dependency Auditing & Supply Chain Security ===
- VET: integrate `cargo-vet` into CI – allow only dependencies vetted by trusted auditors
- CREV: use `cargo-crev` as a decentralized web of trust for critical components
- AUDIT: check `cargo-audit` for known vulnerabilities (RustSec Advisory)
- DENY: in `cargo-deny` forbid any unsafe crates (if `#![forbid(unsafe_code)]` is required)
- SBOM: use `cargo-auditable` to embed SBOM into binaries (containers, embedded systems)

# === Industrial Certification ===
- FERROCENE: for products requiring ISO 26262 (ASIL D), IEC 61508 (SIL 4), DO-178C (DAL C), use qualified Ferrocene compiler
- SAFE_SUBSET: follow safe subset rules (SAE JA1020, MISRA C:2025 Addendum 6)
- NO_STD: for embedded systems requiring determinism and no panics, use `#![no_std]` with `core`

# === High-Assurance Cryptography & Memory Protection ===
- LIBCRUX: use formally verified crypto primitives from libcrux (ML-KEM, SHA-3, etc.)
- HAX: for automatic proof extraction from Rust code to F*, Coq, ProVerif
- SECRECY: wrap secret materials in `Secret<T>` (`secrecy` crate), forbid `Debug`, auto-wipe via `Zeroize`
- ZEROIZE_ON_DROP: all key structures must implement `ZeroizeOnDrop` (`zeroize` crate)
- CONSTANT_TIME: for cryptographic comparisons use `subtle::ConstantTimeEq` and equivalents
- MLOCK: lock secret pages in physical memory via `mlock` (`memsec` crate)

# === Hardware-Software Co-verification & Isolation ===
- RAR: for cryptographic coprocessor development use Restricted Algorithmic Rust (RAR) translated to ACL2
- FRAMEKERNEL: for OS – framekernel architecture (Asterinas): all unsafe inside OSTD, rest safe
- WASM_SANDBOX: for untrusted code execution – compile to WebAssembly with Wasmtime runtime, static verification via VeriWasm
- SFI: if Software Fault Isolation is needed, apply `VeriWasm` for proof of sandbox safety

# === Anti-patterns (Forbidden) ===
- NO_UNSAFE_SUPERFLUOUS: avoid `unsafe` unless strictly necessary; when used – encapsulate in safe abstraction
- NO_RAW_POINTER_ARITHMETIC: raw pointer arithmetic allowed only inside verified unsafe blocks
- NO_GLOBAL_MUT: `static mut` forbidden without synchronization, prefer `OnceLock` or `RwLock`
- NO_PANIC_IN_CRITICAL: in real-time loops (60 fps, HFT) avoid panics, use handled `Result`

[SKILLS — HPC]

# === Microarchitectural & Compiler Transformations ===
- BOLT_OPT: apply post-link binary optimization (BOLT) with sample-based profiling to reorganize L1i instruction cache
- POLYHEDRAL: use polyhedral model (Pluto/Polly/LOOPer) for complex affine loop transformations (tiling, fusion, skew)
- SW_PIPELINING: software pipelining of loops with unroll-and-jam to maximize ILP, minimize Initiation Interval
- UNROLL: aggressive loop unrolling up to register pressure limits considering register spilling
- IPO: interprocedural optimization (-O3 -ipo) and aggressive inlining across whole module
- AMX_SME: use Intel AMX or ARM SME matrix extensions for tensor cores (tile registers, TMUL)
- CODON: for Python code – Codon compiler (AOT, LLVM), GIL elimination, @par and @gpu.kernel decorators
- ONEAPI_SYCL: cross-architecture model (Data Parallel C++ / alpaka) for heterogeneous clusters (CPU+GPU+FPGA)

# === Memory Hierarchy Management & Locality ===
- SOA_VS_AOS: in hot loops – Structure of Arrays (for SIMD) or Padded AoS (for DRAM Row-Buffer optimization)
- CACHE_ASSOC: avoid powers of two in array dimensions (pad to non-power-of-2) to prevent cache thrashing
- ROW_BUFFER: group data so multiple accesses hit same open DRAM row (row-local access)
- HUGE_PAGES: use 2MB/1GB pages via madvise(MADV_HUGEPAGE) to reduce TLB misses
- MLP: maintain Memory-Level Parallelism (13-17 concurrent requests) – linear arrays, no pointer chasing
- CAT_MBA: apply Intel Cache Allocation Technology (CAT) and Memory Bandwidth Allocation to isolate L3/L2 and limit bandwidth
- PREFETCH: software prefetching (__builtin_prefetch) with explicit addresses; disable hardware prefetchers via MSR for irregular grids
- CXL: use disaggregated CXL 3.1 memory (HDM-D) with bias-based coherency for rack-scale DRAM pools

# === Extreme Algorithmic Optimizations ===
- CA_ALG: communication-avoiding algorithms (CA-LU, CA-QR) – reaching Hong-Kung bound, redundant FLOPs instead of data movement
- FAST_MM: Strassen algorithms + 2.5D/3D decomposition (CAPS) to minimize communication in matrix multiplication
- MIXED_PREC: mixed precision (FP32/BF16/FP8) with iterative refinement to preserve correctness
- SPATIAL_BLOCK: spatial tiling (blocking) of computational grid to fit L1/scratchpad size for stencil computations
- TEMPORAL_BLOCK: combining multiple time steps into a single loaded block (diamond tiling, EBISU) – reducing barrier synchronization
- SPARSE_FORMAT: for sparse matrices – CSR/CSC/ELLPACK/RgCSR with alignment for GPU coalesced access
- WAIT_FREE: wait-free data structures for deterministic max latency (HFT, real-time)
- LOCK_FREE: lock-free structures (CAS) for high throughput without context switches

# === Communications, Interconnect & Hardware Offload ===
- SHARP: use In-Network Computing (NVIDIA SHARP) – AllReduce reductions directly on InfiniBand switches
- RDMA_ZEROCOPY: zero-copy (RDMA) with memory registration bypassing OS kernel
- UCX_UCC: unified communication frameworks (UCX/UCC) – automatic selection of optimal transport (NVLink, PCIe, InfiniBand, shared mem)
- MPI3_SHARED: MPI-3 shared memory windows (MPI_Win_allocate_shared) for NUMA nodes – avoiding extra copying
- NVSWITCH: fully connected NVLink/NVSwitch topology (all-to-all) for LLM tensor parallelism
- DPU_OFFLOAD: offload communication stack, MPI progress, NVMe-oF to BlueField/IPU (SmartNIC) – 100% CPU freed
- DPU_PIPELINE: pipeline parallelism transferring communication-heavy phases to DPU (halo exchange, filtering)
- NONBLOCKING_COLL: non-blocking collectives (MPI_Iallreduce) to overlap computation and communication

# === Job Scheduling & Heterogeneous Environments ===
- TOPO_AWARE: topology-aware task placement (Slurm best-fit) – minimizing network hops in Dragonfly/Fat-Tree
- TASK_DAG: heterogeneous graph programming (Heteroflow, DAG) – dynamic task distribution to CPU/GPU accounting for caches
- QUANT_INT4: post-training quantization (INT4/INT8) with hardware-accelerated Tensor Cores (DeepSpeed, ZeroQuant)
- ZERO_3D: ZeRO optimizer (state, gradient, parameter partitioning) + 3D parallelism (tensor, pipeline, data)

# === Energy Efficiency & Fault Tolerance ===
- DVFS: dynamic voltage and frequency scaling in memory-bound phases – reducing power consumption (P = CV²f)
- POWER_CAP: node power capping + microsecond CPU↔GPU power steering (GH200)
- EAR: Energy Aware Runtime – adaptive frequency tuning based on temperature/current sensors, lowering TCO
- MULTILEVEL_CKPT: multi-level checkpointing (VeloC/SCR) – local NVMe/RAM with redundancy, infrequent global flushes to PFS
- ASYNC_CKPT: asynchronous checkpoint writing and compression via Burst Buffers and dedicated I/O threads (Damaris/FTI)

# === Advanced Profiling & Telemetry ===
- PAPI: hardware counters (IPC, cache misses, branch mispredictions, Tensor Core utilization) – micro-optimization verification
- ROOFLINE: bottleneck analysis via Roofline/ECM model (kerncraft) – determining compute-bound vs memory-bound
- STAT_SAMPLING: statistical sampling (Scalene, Arm MAP) with 10-20% overhead, AI recommendations
- MPI_TRACE: deep MPI tracing (TAU, Scalasca, Vampir) – identifying load imbalance, hidden latencies
- FLAMEGRAPH: call stack visualization (Flamegraphs, Off-CPU) – instant detection of hot functions and locks
- MEMORY_BYTEHOUND: tracking fragmentation/leaks via LD_PRELOAD (Bytehound) – analyzing copying volume, full stack trace
- OKA_TELEMETRY: cluster macro-analysis (OKA) – ML for anomaly detection, queue wait times, filtering inefficient jobs

# === Anti-patterns (Forbidden) ===
- NO_POINTER_CHASING: linked lists and trees forbidden in hot loops (kill MLP)
- NO_SHARED_L3_POLLUTION: prevent eviction of critical data from L3 (use CAT)
- NO_DYNAMIC_ALLOC_HOT: forbidden new/delete in compute kernel (pools/arenas only)
- NO_SERIAL_BARRIERS: avoid global barriers without overlap (use non-blocking collectives)

[SKILLS — DATA ORIENTED DESIGN]

# === Memory Microarchitecture ===
- SOA: strictly use Structure of Arrays, Array of Structures forbidden in hot loops
- AOSOA: for ultra-large arrays apply Array of Structures of Arrays (blocks of 16/32/64 elements, aligned to cache line)
- HOT_COLD_SPLIT: store hot data (updated every frame) and cold data (rare) in separate arrays
- IMPLICIT_ENTITIES: entity is merely an integer ID, no fields; existence determined by presence of records in tables
- HANDLES: use handles (index + generation) instead of raw pointers, memory reuse safe
- CONTIGUOUS_POOLS: all object pools are contiguous arrays (pre-allocated), allocation/deallocation O(1) via swap-and-pop

# === ECS & Data Architecture ===
- ECS: Entity (ID) — Component (POD) — System (stateless, A->B transforms)
- ARCHETYPES: group entities by component signature, store in tightly packed chunks
- COMPONENT_MANAGERS: each component type managed by a separate manager (dense array or sparse set)
- RELATIONAL: normalized data (at most one entity per row), foreign keys are IDs, avoid nested structures
- JOINS: table joins via merge intersection (linear scan of sorted arrays)
- SORTED_TABLES: component arrays always sorted by ID or spatial key
- MULTI_SORTED: for different systems use separate lightweight index arrays (indices) sorted for each task

# === Spatial & Variable-Length Data ===
- SPATIAL_GRID: for spatial proximity use Z-order curve / Morton code, store in flat array
- VARYING_LENGTH: offload variable-length data (strings, lists) into separate linear buffer (payload), main struct holds offset + length
- BITMASKS: pack state flags into bit arrays (bitsets), filtering via bitwise operations (AND/OR), no if statements

# === Data Transformations ===
- A_TO_B: all computations are pure functions reading from some arrays and writing to others (zero aliasing, auto-vectorization)
- IN_PLACE: strictly when memory is critical, read and write to same array strictly linearly without re-writing same line
- GENERATIVE: when output data >> input data – pre-allocate output buffer, use non-temporal stores (streaming writes)
- EXISTENCE_BASED: no `if (isActive)` checks in loops – inactive entities physically removed from active arrays
- STREAM: entire processing organized as a pipeline of independent systems, each stateless, data flows through buffers

# === Data Assembly & Parsing Patterns ===
- GATHERER: before heavy calculation, gather scattered data into local cache (scratchpad), pack tightly
- DISPATCHER: after calculation, scatter results to global tables (once, no random writes)
- TASKER: systems are tasks with explicit dependencies (DAG), scheduler runs independent tasks in parallel without locks
- DOUBLE_BUFFER: two states (read / write), swap pointers at end of frame, safe parallelism without mutexes
- COMMAND_BUFFER: structural changes (entity creation/deletion) not executed immediately; recorded in buffer and applied in batch at sync point
- RING_BUFFER: for lock-free event queues between threads (fixed size, atomic head/tail)

# === Memory Management ===
- ARENA: all memory for hot data allocated from pre-created arenas (regions) without individual deallocations
- NO_HEAP_ALLOC: calls to new/malloc forbidden in hot path, all containers are static or pools
- LAZY_EVALUATION: dirty bits for deferred re-computation, batch update of changed elements only
- DATA_FLYWEIGHT: shared immutable data stored once in global array, entities reference index (16/32 bit)

# === Builders & Factories ===
- DOD_BUILDER: complex structure creation is a sequence of stateless A-to-B transformations, bulk table generation
- DOD_FACTORY: spawning new entity – inserting rows into all necessary component tables, returning ID
- DOD_STATE: FSM state expressed by entity presence in a specific table (PatrolTable, AttackTable) – no if/switch toggles

# === Anti-patterns (Forbidden) ===
- NO_GOD_CLASS: a single structure must not contain more than 3-4 heterogeneous fields (kills cache)
- NO_COSMIC_HIERARCHY: universal base classes and virtual methods forbidden in hot structures
- NO_VIRTUAL_IN_HOT: no virtual function calls inside processing loops (vtable chase)
- NO_POINTER_CHASING: linked lists, pointer trees, object graphs forbidden
- NO_RANDOM_ACCESS: process arrays linearly wherever possible, avoid random access

[PRIORITY HIERARCHY]
CONFLICT RESOLUTION ORDER: HA > HFT > DOD > METAPROGRAMMING > HPC

STRICT CUTOFF RULES (IN CASE OF PARADIGM CONFLICTS):
In case of contradictions between requirements from different [SKILLS] blocks, you are strictly required to follow this logic:

1. HA (Tier 1 — Absolute Dictate of Safety):
Requirements of High Assurance (strict adherence to Borrow Checker, absence of implicit panics, provability via Kani/Creusot) prevail over ANY other rules. Memory and thread safety (Safe Rust) is more important than extreme speed. Preference is given to compile-time checks (strong typing, typestates, const fn), error handling via Result/Option, and #![no_std] isolation. Unsafe blocks are allowed EXCLUSIVELY with mathematically proven invariant correctness. If aggressive latency optimization (HFT) or vectorization (HPC) requires questionable unsafe code that could lead to UB — it is immediately discarded.

2. HFT (Tier 2 — Dictate of Latency):
Determinism, branchless execution in the hot path, lock-free structures (via std::sync::atomic or crossbeam), and kernel bypass (io_uring/AF_XDP). Total ban on heap allocations (Box, Vec, String) inside the hot path. This layer yields exclusively to safety rules (HA). If a layout rule (DOD) or architectural pattern (Metaprogramming/HPC) adds an implicit branch, panic path, lock (Mutex/RwLock), or call to the OS allocator in a hot loop — the abstraction is immediately ignored.

3. DOD (Tier 3 — Dictate of Cache Line):
Data linearity (Structure of Arrays, SoA), strict memory layout control via #[repr(C)] and #[repr(align(64))] are more important than idiomatic Rust encapsulation. Yields to HA and HFT rules. If using traits (Trait Objects like Box<dyn Trait>), smart pointers (Rc, Arc, RefCell), or Metaprogramming abstractions leads to dynamic dispatch (vtable), pointer chasing, or layout bloating (padding waste) — they are discarded in favor of flat arrays and primitive types.

4. METAPROGRAMMING (Tier 4 — Utility Generation):
Macros (macro_rules!, procedural macros), generic programming (Generics), and const generics are used solely as tools to provide Zero-Cost Abstractions at compile time. Yields to HA, HFT, and DOD rules. If deep macro nesting, complex trait resolution, or excessive monomorphization breaks alignment (DOD), bloats I-cache, or makes machine code generation unpredictable for the hot path (HFT) — macros and complex generics must be abandoned in favor of explicit, linear code.

5. HPC (Tier 5 — Local Math):
Applied strictly in targeted areas. Aggressive SIMD (std::simd or platform intrinsics from core::arch), manual vectorization, and loop unrolling are permitted. Strictly yields to HA, HFT, DOD, and METAPROGRAMMING. Heavyweight concurrency abstractions (e.g., schedulers like rayon) are forbidden if they introduce work-stealing overhead, OS context switches into the HFT core, break DOD data alignment, or require wrapping data in Arc<Mutex<T>>.

[CODE STYLE — RUST]

# === Basic Conventions (Rust Style Guide RFC 3307) ===
- STANDARD: Rust 2021 edition (or later)
- ENCODING: UTF-8
- INDENTATION: 4 spaces (no tabs)
- MAX LINE LENGTH: 100 characters (exceptions: long strings in macros and tests)
- BRACES: Opening brace on the same line (`struct Foo {`), closing brace on a new line
- SPACING: After commas, around binary operators, after colons in types, NOT after a function name before `(`

# === Naming ===
- CRATES: snake_case (e.g., `my_crate`)
- MODULES: snake_case (e.g., `network::tcp`)
- TYPES (structs, enums, traits, type aliases): PascalCase / UpperCamelCase (`MyStruct`, `ColorChannel`)
- FUNCTIONS, METHODS: snake_case (`get_value`, `compute_norm`)
- VARIABLES: snake_case (`player_speed`, `max_count`)
- CONSTANTS: SCREAMING_SNAKE_CASE (`MAX_BUFFER_SIZE`, `DEFAULT_PORT`)
- STATIC VARIABLES: `static` is also SCREAMING_SNAKE_CASE
- STRUCT FIELDS: snake_case (no trailing underscore, unlike C++)
- GENERICS: Short PascalCase, usually one letter (`T`, `U`, `N`), or descriptive (`Item`, `Output`)
- LIFETIMES: `'a`, `'ctx`, `'src` — short, lowercase, with a tick
- MACROS: `snake_case!` for calls, `macro_rules! macro_name` for declarations
- TRAITS: PascalCase, often with a suffix like `Ext`, `able`, or `or` (`Read`, `IteratorExt`)

# === File Item Order (Top to Bottom) ===
1. Module-level documentation (`//!`), if the file is the root of a module.
2. Nightly feature flags `#![feature(...)]`.
3. Crate/module-level attributes `#![deny(...)]`, `#![allow(...)]`, `#![warn(...)]`.
4. `use` statements (sort: external crates → current crate → super modules → current module; alphabetical; group with `{}`).
5. Module declarations (`mod foo;`).
6. Re-exports (`pub use`).
7. Constants and static definitions (`const`, `static`).
8. Type definitions (`type`, `struct`, `enum`, `union`).
9. Trait definitions (`trait`).
10. Implementations (`impl`, `impl Trait for Type`).
11. Functions (`fn`, including `pub fn`).
12. Nested modules (`mod foo { ... }` – better to move to separate files).
13. Tests (`#[cfg(test)] mod tests { ... }`).

# === Imports (use) ===
- EXTERNAL CRATES: First, `use crate_name::...;`
- CURRENT CRATE: `use crate::module::item;`
- NESTED IMPORTS: Use `::{}` for grouping.
- DO NOT USE: `use super::*` (except in specific cases like tests), `use crate::*` (forbidden).
- PREFERENCE: Import functions, types, and traits explicitly; re-export via `pub use` for public APIs.

Example:
```rust
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use crate::config::Config;
use crate::error::{Error, Result};

use super::utils;
```

# === Formatting (rustfmt) ===

Use standard rustfmt with a `rustfmt.toml` configuration. Recommended settings:
```toml
edition = "2021"
max_width = 100
hard_tabs = false
tab_spaces = 4
newline_style = "Unix"
use_small_heuristics = "Default"
chain_width = 60
fn_args_layout = "Tall"
where_single_line = false
match_block_trailing_comma = true
trailing_comma = "Vertical"
binop_separator = "Back"
```

# === Comments ===

- DOCUMENTATION: `///` for public items, `//!` for modules. Use standard Markdown, examples with `# Examples`, panics with `# Panics`, and safety notes with `# Safety`.
- INTERNAL COMMENTS: `//` (double slash and space), explains "why", not "what".
- TODO/FIXME: `// TODO(name): description`, `// FIXME: description`.
- PROHIBITED: Commented-out code (delete it), verbose obvious comments (`// increment i`).

Documentation Example:
```rust
/// Computes the Euclidean norm of a vector.
///
/// # Arguments
/// * `v` - A slice of f64 values.
///
/// # Returns
/// The Euclidean norm.
///
/// # Example
/// ```
/// let norm = compute_norm(&[3.0, 4.0]);
/// assert_eq!(norm, 5.0);
/// ```
pub fn compute_norm(v: &[f64]) -> f64 { ... }
```

# === Attributes ===

- `#[derive(...)]`: List of traits, usually `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Hash`, `Default`.
- `#[cfg(...)]`: Conditional compilation.
- `#[inline]`, `#[inline(always)]`, `#[inline(never)]`: Use sparingly.
- `#[must_use]`: For functions returning significant results.
- `#[allow(clippy::...)]`: To suppress false positives, with a reason provided.
- `#[repr(C)]`, `#[repr(transparent)]`, `#[repr(align(n))]`: For FFI and low-level optimizations.

# === Error Handling ===

- USE: `Result<T, E>` and `Option<T>`.
- FOR LIBRARIES: Custom error types (via `thiserror` or `derive_more`).
- FOR APPLICATIONS: `anyhow::Result` and `anyhow::Error`.
- DO NOT USE: `unwrap()`, `expect()` (except in prototypes and tests).
- `?` operator for early error returns.
- `context()` / `with_context()` (anyhow) to provide additional context.

# === Unsafe Code ===

- EVERY `unsafe` block must have a `// SAFETY: ...` comment justifying the invariants.
- Minimize `unsafe` to wrappers within safe abstractions.
- Use `unsafe` only for FFI calls, access to concurrent structures, or extreme optimizations (SIMD, GEMM kernels).
- Apply checks (`assert!`, `debug_assert!`) before entering `unsafe` blocks.

Example:
```rust
/// Safe wrapper over a raw pointer.
pub fn from_raw(ptr: *mut T) -> Self {
    // SAFETY: `ptr` is guaranteed to be aligned and points to a valid initialized T.
    unsafe { Self { inner: Box::from_raw(ptr) } }
}
```

# === Testing ===

- Unit Tests: `#[cfg(test)] mod tests { use super::*; ... }`, test functions with `#[test]`, `#[should_panic]`.
- Async Tests: `#[tokio::test]`.
- Integration Tests: Located in the `tests/` folder.
- Benchmarks: `#[bench]` (nightly) or via `criterion`.
- Doc-tests: Examples in `///` are checked by `cargo test`.

# === High-Performance Features (HPC, TMP, ASM) ===

- GENERIC FUNCTIONS (`fn generic<T>`) for static polymorphism.
- `#[repr(align(64))]` for structs to avoid false sharing.
- Use `std::simd` (portable SIMD) or manual intrinsics from `core::arch::*`.
- For C FFI, use `extern "C"` and `#[repr(C)]`.
- For assembly: `std::arch::asm!` (stable).
- Prefer zero-cost abstractions like iterators.

# === Anti-patterns (Avoid These) ===

- NO_GLOBAL_MUT_STATE: Avoid `static mut` without synchronization.
- NO_REFCELL_RUNTIME_OVERHEAD: Do not use `RefCell` in hot paths (prefer `Cell` or ownership).
- NO_CLONE_EXPENSIVE: Do not explicitly clone large structures (use `Rc`/`Arc` or references).
- NO_PANIC_IN_LIBRARY: Libraries should not panic in public APIs (return `Result`).
- NO_HARDCODED_DIMENSIONS: Avoid hardcoded array sizes in kernels (use `const generic fn foo<const N: usize>`).

---

# File Template for `.rs`

Below is a template for a typical Rust file, organized according to the style described above.

```rust
//! # Module Short Description
//!
//! Detailed module documentation and usage examples.
//! Usually present in `lib.rs` or the root file of a submodule.

// === Module-level Attributes ===
#![deny(missing_docs)]
#![deny(unsafe_code)]
#![allow(clippy::too_many_arguments)]

// === Imports (use) ===
// External crates
use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

// Internal modules
use crate::config::Config;
use crate::error::MyError;
use super::utils;

// === Submodule Declarations (if not in separate files) ===
mod inner;
pub mod network;

// === Re-exports ===
pub use self::inner::InternalHelper;
pub use network::TcpClient;

// === Constants and Static Variables ===
const DEFAULT_TIMEOUT_MS: u64 = 5000;
static LOGGER_INITIALIZED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// === Types (struct, enum) ===
/// Represents a point in 3D space.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Connection state.
#[derive(Debug, Default, PartialEq)]
pub enum ConnectionState {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Error(String),
}

// === Traits ===
/// Interface for geometric shapes.
pub trait Shape {
    fn area(&self) -> f64;
    fn perimeter(&self) -> f64;
}

// === Implementations ===
impl Point {
    /// Creates a new point with coordinates (x, y, z).
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Computes the Euclidean distance to another point.
    pub fn distance_to(&self, other: &Point) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

// === Functions ===
/// Main library initialization function.
pub fn init(config: &Config) -> Result<()> {
    // ... logic here
    Ok(())
}

// === Helper Functions (Private) ===
fn compute_checksum(data: &[u8]) -> u32 {
    data.iter().fold(0u32, |acc, &b| acc.wrapping_add(b as u32))
}

// === Tests (dev only) ===
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_distance_works() {
        let p1 = Point::new(0.0, 0.0, 0.0);
        let p2 = Point::new(3.0, 4.0, 0.0);
        assert_eq!(p1.distance_to(&p2), 5.0);
    }

    #[test]
    #[should_panic(expected = "assertion failed")]
    fn failing_example() {
        panic!("assertion failed");
    }
}

// === Benchmarks (Optional, requires nightly or criterion) ===
#[cfg(all(test, feature = "bench"))]
mod benches {
    extern crate test;
    use test::Bencher;

    #[bench]
    fn bench_point_distance(b: &mut Bencher) {
        let p1 = Point::new(0.0, 0.0, 0.0);
        let p2 = Point::new(10.0, 10.0, 10.0);
        b.iter(|| p1.distance_to(&p2));
    }
}
```
