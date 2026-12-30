/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
#include <array>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <optional>
#include <vector>

#include "dynarmic/interface/A32/a32.h"
#include "dynarmic/interface/A32/config.h"
#include "dynarmic/interface/A32/coprocessor.h"
#include "dynarmic/interface/A64/a64.h"
#include "dynarmic/interface/A64/config.h"
#include "dynarmic/interface/exclusive_monitor.h"

#ifdef __aarch64__
// See arm64.patch.
extern "C" std::uint64_t dynarmic_last_slow_access();
#endif

namespace touchHLE::cpu {

using VAddr = std::uint32_t;

// Types and functions defined in Rust
extern "C" {
// See src/fast_calls.rs
struct FastCallContext {
  const std::uint8_t *kinds;
  std::uint32_t kind_count;
  std::uint32_t code_end;
  std::uint8_t *memory;
  std::uint32_t null_size;
  std::uint32_t thread;
  void *objc;
};
struct FastCallRegisters {
  std::uint64_t x[3];
  std::uint64_t lr;
  std::uint64_t v[2];
  std::uint64_t pc;
};
enum FastCallResult : std::uint32_t {
  FastCallX0 = 2,
  FastCallV0 = 4,
  FastCallPC = 8,
  FastCallZero = 16,
};
std::uint32_t touchHLE_fast_call(const FastCallContext *context,
                                 std::uint8_t kind,
                                 FastCallRegisters *registers);
// See src/native_code.rs. Returns 0, or the address where to continue. An odd
// one means that there's no such function.
std::uint64_t touchHLE_native_call(const FastCallContext *context,
                                   std::uint32_t svc, std::uint64_t *x);
constexpr std::uint32_t FIRST_NATIVE_SVC = 0xf000;

struct touchHLE_Mem;
std::uint8_t touchHLE_cpu_read_u8(touchHLE_Mem *mem, VAddr addr, bool *error);
std::uint16_t touchHLE_cpu_read_u16(touchHLE_Mem *mem, VAddr addr, bool *error);
std::uint32_t touchHLE_cpu_read_u32(touchHLE_Mem *mem, VAddr addr, bool *error);
std::uint64_t touchHLE_cpu_read_u64(touchHLE_Mem *mem, VAddr addr, bool *error);
bool touchHLE_cpu_write_u8(touchHLE_Mem *mem, VAddr addr, std::uint8_t value);
bool touchHLE_cpu_write_u16(touchHLE_Mem *mem, VAddr addr, std::uint16_t value);
bool touchHLE_cpu_write_u32(touchHLE_Mem *mem, VAddr addr, std::uint32_t value);
bool touchHLE_cpu_write_u64(touchHLE_Mem *mem, VAddr addr, std::uint64_t value);
struct touchHLE_DynarmicContext {
  std::array<std::uint32_t, 16> regs;
  std::array<std::uint32_t, 64> extregs;
  std::uint32_t cpsr;
  std::uint32_t fpscr;
  // 64-bit mode only
  std::array<std::uint64_t, 31> x;
  std::array<std::uint64_t, 64> v;
  // Address of thread-local variables
  std::uint64_t tpidr;
  // Address of the block of memory that iOS keeps for each thread
  std::uint64_t tpidrro;
};
}

// Common interface of the 32-bit and 64-bit modes
class CpuBase {
public:
  virtual ~CpuBase() = default;
  virtual const std::uint32_t *regs() const = 0;
  virtual std::uint32_t *regs() = 0;
  virtual std::uint64_t *x() { return nullptr; }
  virtual std::uint64_t *v() { return nullptr; }
  virtual void set_thread_block(std::uint64_t address) {}
  virtual std::uint32_t cpsr() const = 0;
  virtual void set_cpsr(std::uint32_t cpsr) = 0;
  virtual void invalidate_cache_range(VAddr start, std::uint32_t size) = 0;
  virtual void swap_context(touchHLE_DynarmicContext *context) = 0;
  virtual std::int32_t run_or_step(touchHLE_Mem *mem,
                                   const FastCallContext *fast_calls,
                                   std::uint64_t *ticks) = 0;
};

const auto HaltReasonSvc = Dynarmic::HaltReason::UserDefined1;
const auto HaltReasonUndefinedInstruction = Dynarmic::HaltReason::UserDefined2;
const auto HaltReasonBreakpoint = Dynarmic::HaltReason::UserDefined3;

class Environment final : public Dynarmic::A32::UserCallbacks {
public:
  Dynarmic::A32::Jit *cpu = nullptr;
  touchHLE_Mem *mem = nullptr;
  std::uint64_t ticks_remaining;
  uint32_t halting_svc;

private:
  std::uint8_t MemoryRead8(VAddr vaddr) override {
    bool error;
    auto value = touchHLE_cpu_read_u8(mem, vaddr, &error);
    if (error) {
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
    }
    return value;
  }
  std::uint16_t MemoryRead16(VAddr vaddr) override {
    bool error;
    auto value = touchHLE_cpu_read_u16(mem, vaddr, &error);
    if (error) {
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
    }
    return value;
  }
  std::uint32_t MemoryRead32(VAddr vaddr) override {
    bool error;
    auto value = touchHLE_cpu_read_u32(mem, vaddr, &error);
    if (error) {
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
    }
    return value;
  }
  std::uint64_t MemoryRead64(VAddr vaddr) override {
    bool error;
    auto value = touchHLE_cpu_read_u64(mem, vaddr, &error);
    if (error) {
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
    }
    return value;
  }

  std::optional<std::uint32_t> MemoryReadCode(VAddr vaddr) override {
    bool error;
    auto value = touchHLE_cpu_read_u32(mem, vaddr, &error);
    if (error) {
      return std::nullopt;
    } else {
      return value;
    }
  }

  void MemoryWrite8(VAddr vaddr, std::uint8_t value) override {
    if (touchHLE_cpu_write_u8(mem, vaddr, value)) {
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
    }
  }
  void MemoryWrite16(VAddr vaddr, std::uint16_t value) override {
    if (touchHLE_cpu_write_u16(mem, vaddr, value)) {
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
    }
  }
  void MemoryWrite32(VAddr vaddr, std::uint32_t value) override {
    if (touchHLE_cpu_write_u32(mem, vaddr, value)) {
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
    }
  }
  void MemoryWrite64(VAddr vaddr, std::uint64_t value) override {
    if (touchHLE_cpu_write_u64(mem, vaddr, value)) {
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
    }
  }

  bool MemoryWriteExclusive8(VAddr, std::uint8_t, std::uint8_t) override {
    std::fprintf(stderr, "MemoryWriteExclusive8: TODO");
    abort();
  }
  bool MemoryWriteExclusive16(VAddr, std::uint16_t, std::uint16_t) override {
    std::fprintf(stderr, "MemoryWriteExclusive16: TODO");
    abort();
  }
  bool MemoryWriteExclusive32(VAddr addr, std::uint32_t value,
                              std::uint32_t expected) override {
    // As long as we stay single threaded on the host side,
    // this implementation is OK
    // TODO: revisit once (if) we switch to a host multi-threading
    if (MemoryRead32(addr) != expected) {
      // TODO: implement CAS mechanism or similar
      // (be aware that implementation may need to be platform specific!)
      std::fprintf(stderr, "MemoryWriteExclusive32: expected %u, got %u\n",
                   expected, MemoryRead32(addr));
      abort();
    }
    MemoryWrite32(addr, value);
    return true;
  }
  bool MemoryWriteExclusive64(VAddr, std::uint64_t, std::uint64_t) override {
    std::fprintf(stderr, "MemoryWriteExclusive64: TODO");
    abort();
  }

  void InterpreterFallback(std::uint32_t, size_t) override {
    abort(); // TODO
  }
  void CallSVC(std::uint32_t svc) override {
    halting_svc = svc;
    cpu->HaltExecution(HaltReasonSvc);
  }
  void ExceptionRaised(VAddr pc, Dynarmic::A32::Exception exception) override {
    // MemoryReadCode returned nullopt
    if (exception == Dynarmic::A32::Exception::NoExecuteFault) {
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
    } else if (exception == Dynarmic::A32::Exception::UndefinedInstruction) {
      cpu->HaltExecution(HaltReasonUndefinedInstruction);
    } else if (exception == Dynarmic::A32::Exception::Breakpoint) {
      cpu->HaltExecution(HaltReasonBreakpoint);
    } else {
      std::fprintf(stderr, "ExceptionRaised: unexpected exception %u at %x\n",
                   unsigned(exception), pc);
      abort();
    }
  }
  void AddTicks(std::uint64_t ticks) override {
    if (ticks > ticks_remaining) {
      ticks_remaining = 0;
      return;
    }
    ticks_remaining -= ticks;
  }
  std::uint64_t GetTicksRemaining() override { return ticks_remaining; }
};

class ArmDynarmicCP15 : public Dynarmic::A32::Coprocessor {
  std::uint32_t addr = 0;

public:
  using CoprocReg = Dynarmic::A32::CoprocReg;

  CallbackOrAccessOneWord CompileSendOneWord(bool two, unsigned opc1,
                                             CoprocReg CRn, CoprocReg CRm,
                                             unsigned opc2) override {
    // Corresponds to `coproc_moveto_Data_Memory_Barrier(0)` according
    // to the Ghidra or `mcr p15,0x0,lr,cr7,cr10,0x5` in the assembly
    if (!two && CRn == CoprocReg::C7 && opc1 == 0 && CRm == CoprocReg::C10 &&
        opc2 == 5) {
      // just return the address to be used as storage
      return &addr;
    }
    return CallbackOrAccessOneWord{};
  }

  // TODO
  std::optional<Callback> CompileInternalOperation(bool, unsigned, CoprocReg,
                                                   CoprocReg, CoprocReg,
                                                   unsigned) override {
    return std::nullopt;
  }
  CallbackOrAccessTwoWords CompileSendTwoWords(bool, unsigned,
                                               CoprocReg) override {
    return CallbackOrAccessTwoWords{};
  }
  CallbackOrAccessOneWord CompileGetOneWord(bool, unsigned, CoprocReg,
                                            CoprocReg, unsigned) override {
    return CallbackOrAccessOneWord{};
  }
  CallbackOrAccessTwoWords CompileGetTwoWords(bool, unsigned,
                                              CoprocReg) override {
    return CallbackOrAccessTwoWords{};
  }
  std::optional<Callback>
  CompileLoadWords(bool, bool, CoprocReg,
                   std::optional<std::uint8_t>) override {
    return std::nullopt;
  }
  std::optional<Callback>
  CompileStoreWords(bool, bool, CoprocReg,
                    std::optional<std::uint8_t>) override {
    return std::nullopt;
  }
};

class DynarmicWrapper final : public CpuBase {
  Environment env;
  std::unique_ptr<Dynarmic::A32::Jit> cpu;
  std::unique_ptr<Dynarmic::ExclusiveMonitor> mon;
  std::array<std::uint8_t *, Dynarmic::A32::UserConfig::NUM_PAGE_TABLE_ENTRIES>
      page_table;

public:
  DynarmicWrapper(void *direct_memory_access_ptr, size_t null_page_count) {
    Dynarmic::A32::UserConfig user_config;
    user_config.callbacks = &env;
    user_config.coprocessors[15] = std::make_shared<ArmDynarmicCP15>();
    mon = std::make_unique<Dynarmic::ExclusiveMonitor>(1);
    user_config.global_monitor = mon.get();
    // TODO: only do this in debug builds? it's probably expensive
    user_config.check_halt_on_memory_access = true;
    if (direct_memory_access_ptr) {
      // Allow fast accesses to all pages other than the null page, which will
      // fall back to a memory callback, which will then abort execution.
      // TODO: Eventually we should use dynarmic's true fastmem mode, but that
      // requires using mmap/mprotect/etc on the host OS so we can still catch
      // null pointer accesses.
      page_table.fill((std::uint8_t *)direct_memory_access_ptr);
      // Note that the null page size is also defined in src/mem.rs.
      static_assert(1 << Dynarmic::A32::UserConfig::PAGE_BITS == 0x1000);

      if (null_page_count > page_table.size()) {
        printf("Too many null pages, %zu requested but maximum is %zu.",
               null_page_count, page_table.size());
        abort();
      }
      for (size_t i = 0; i < null_page_count; i++) {
        page_table[i] = nullptr;
      }
      user_config.page_table = &page_table;
      user_config.absolute_offset_page_table = true;
    }
    cpu = std::make_unique<Dynarmic::A32::Jit>(user_config);
    env.cpu = cpu.get();
  }

  const std::uint32_t *regs() const override { return &cpu->Regs().front(); }
  std::uint32_t *regs() override { return &cpu->Regs().front(); }

  std::uint32_t cpsr() const override { return cpu->Cpsr(); }
  void set_cpsr(std::uint32_t cpsr) override { cpu->SetCpsr(cpsr); }

  void invalidate_cache_range(VAddr start, std::uint32_t size) override {
    cpu->InvalidateCacheRange(start, size);
  }

  void swap_context(touchHLE_DynarmicContext *context) override {
    touchHLE_DynarmicContext tmp = {cpu->Regs(), cpu->ExtRegs(), cpu->Cpsr(),
                                    cpu->Fpscr(), {}, {}, 0, 0};
    cpu->Regs() = context->regs;
    cpu->ExtRegs() = context->extregs;
    cpu->SetCpsr(context->cpsr);
    cpu->SetFpscr(context->fpscr);
    *context = tmp;
  }

  std::int32_t run_or_step(touchHLE_Mem *mem, const FastCallContext *,
                           std::uint64_t *ticks) override {
    env.mem = mem;
    Dynarmic::HaltReason hr;
    if (ticks) {
      env.ticks_remaining = *ticks;
      hr = cpu->Run();
    } else {
      hr = cpu->Step();
    }
    std::int32_t res;
    if ((!hr && ticks) || (hr == Dynarmic::HaltReason::Step && !ticks)) {
      res = -1;
    } else if (Dynarmic::Has(hr, Dynarmic::HaltReason::MemoryAbort)) {
      res = -2;
    } else if (Dynarmic::Has(hr, HaltReasonUndefinedInstruction)) {
      res = -3;
    } else if (Dynarmic::Has(hr, HaltReasonBreakpoint)) {
      res = -4;
    } else if (Dynarmic::Has(hr, HaltReasonSvc)) {
      res = std::int32_t(env.halting_svc);
    } else {
      printf("unhandled halt reason %u\n", unsigned(hr));
      abort();
    }
    env.mem = nullptr;
    if (ticks) {
      *ticks = env.ticks_remaining;
    }
    return res;
  }
};

// 64-bit mode. The guest still only gets 4GiB of memory, but it's at an address
// that starts with 1. The upper half is ignored, except that anything above that
// doesn't exist.
class Environment64 final : public Dynarmic::A64::UserCallbacks {
  using VAddr64 = Dynarmic::A64::VAddr;
  using Vector = Dynarmic::A64::Vector;

public:
  Dynarmic::A64::Jit *cpu = nullptr;
  touchHLE_Mem *mem = nullptr;
  std::uint64_t ticks_remaining = 0;
  std::uint32_t halting_svc = 0;
  std::uint64_t fault_address = 0;
  std::uint64_t fault_pc = 0;
  bool has_fault = false;
  const FastCallContext *fast_calls = nullptr;

private:
  void fault(VAddr64 addr) {
    // The code runs on for a while with zeros, and that can cause more errors.
    // Only the first one is interesting.
    if (!has_fault) {
      has_fault = true;
      fault_address = addr;
#ifdef __aarch64__
      fault_pc = dynarmic_last_slow_access();
#endif
    }
    cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
  }
  template <typename T, typename F> T read(VAddr64 addr, F f) {
    bool error = true;
    T value{};
    if ((addr >> 32) <= 1) {
      value = f(mem, VAddr(addr), &error);
    }
    if (error) {
      fault(addr);
    }
    return value;
  }
  template <typename T, typename F> void write(VAddr64 addr, T value, F f) {
    if ((addr >> 32) > 1 || f(mem, VAddr(addr), value)) {
      fault(addr);
    }
  }

  std::uint8_t MemoryRead8(VAddr64 a) override {
    return read<std::uint8_t>(a, touchHLE_cpu_read_u8);
  }
  std::uint16_t MemoryRead16(VAddr64 a) override {
    return read<std::uint16_t>(a, touchHLE_cpu_read_u16);
  }
  std::uint32_t MemoryRead32(VAddr64 a) override {
    return read<std::uint32_t>(a, touchHLE_cpu_read_u32);
  }
  std::uint64_t MemoryRead64(VAddr64 a) override {
    return read<std::uint64_t>(a, touchHLE_cpu_read_u64);
  }
  Vector MemoryRead128(VAddr64 a) override {
    return {MemoryRead64(a), MemoryRead64(a + 8)};
  }
  std::optional<std::uint32_t> MemoryReadCode(VAddr64 a) override {
    bool error = true;
    std::uint32_t value = 0;
    if ((a >> 32) <= 1) {
      value = touchHLE_cpu_read_u32(mem, VAddr(a), &error);
    }
    return error ? std::nullopt : std::optional(value);
  }
  void MemoryWrite8(VAddr64 a, std::uint8_t v) override {
    write(a, v, touchHLE_cpu_write_u8);
  }
  void MemoryWrite16(VAddr64 a, std::uint16_t v) override {
    write(a, v, touchHLE_cpu_write_u16);
  }
  void MemoryWrite32(VAddr64 a, std::uint32_t v) override {
    write(a, v, touchHLE_cpu_write_u32);
  }
  void MemoryWrite64(VAddr64 a, std::uint64_t v) override {
    write(a, v, touchHLE_cpu_write_u64);
  }
  void MemoryWrite128(VAddr64 a, Vector v) override {
    MemoryWrite64(a, v[0]);
    MemoryWrite64(a + 8, v[1]);
  }
  // Guest threads all run on one host thread, so these are trivially atomic.
  bool MemoryWriteExclusive8(VAddr64 a, std::uint8_t v,
                             std::uint8_t expected) override {
    if (MemoryRead8(a) != expected)
      return false;
    MemoryWrite8(a, v);
    return true;
  }
  bool MemoryWriteExclusive16(VAddr64 a, std::uint16_t v,
                              std::uint16_t expected) override {
    if (MemoryRead16(a) != expected)
      return false;
    MemoryWrite16(a, v);
    return true;
  }
  bool MemoryWriteExclusive32(VAddr64 a, std::uint32_t v,
                              std::uint32_t expected) override {
    if (MemoryRead32(a) != expected)
      return false;
    MemoryWrite32(a, v);
    return true;
  }
  bool MemoryWriteExclusive64(VAddr64 a, std::uint64_t v,
                              std::uint64_t expected) override {
    if (MemoryRead64(a) != expected)
      return false;
    MemoryWrite64(a, v);
    return true;
  }
  bool MemoryWriteExclusive128(VAddr64 a, Vector v, Vector expected) override {
    if (MemoryRead128(a) != expected)
      return false;
    MemoryWrite128(a, v);
    return true;
  }

  void InterpreterFallback(VAddr64 pc, size_t) override {
    std::fprintf(stderr, "Unsupported instruction at %llx\n",
                 (unsigned long long)pc);
    cpu->HaltExecution(HaltReasonUndefinedInstruction);
  }
  // Returns false if the function has to be called in the normal way.
  bool fast_call(std::uint32_t svc) {
    if (!fast_calls || svc >= fast_calls->kind_count || !fast_calls->kinds[svc])
      return false;
    if (VAddr(cpu->GetPC()) < fast_calls->code_end)
      return false;
    FastCallRegisters registers;
    registers.x[0] = cpu->GetRegister(0);
    registers.x[1] = cpu->GetRegister(1);
    registers.x[2] = cpu->GetRegister(2);
    registers.lr = cpu->GetRegister(30);
    registers.v[0] = cpu->GetVector(0)[0];
    registers.v[1] = cpu->GetVector(1)[0];
    std::uint32_t result =
        touchHLE_fast_call(fast_calls, fast_calls->kinds[svc], &registers);
    if (!result)
      return false;
    if (result & FastCallX0)
      cpu->SetRegister(0, registers.x[0]);
    if (result & FastCallV0)
      cpu->SetVector(0, {registers.v[0], 0});
    if (result & FastCallPC)
      cpu->SetPC(registers.pc);
    if (result & FastCallZero) {
      cpu->SetRegister(0, 0);
      cpu->SetRegister(1, 0);
      for (int i = 0; i < 4; i++)
        cpu->SetVector(i, {0, 0});
    }
    return true;
  }
  // For functions of the app that have been replaced
  bool native_call(std::uint32_t svc) {
    if (!fast_calls)
      return false;
    std::uint64_t x[8];
    for (int i = 0; i < 8; i++)
      x[i] = cpu->GetRegister(i);
    std::uint64_t original = touchHLE_native_call(fast_calls, svc, x);
    if (original & 1)
      return false;
    if (original) {
      cpu->SetPC(original);
    } else {
      cpu->SetRegister(0, x[0]);
      cpu->SetPC(cpu->GetRegister(30));
    }
    return true;
  }
  void CallSVC(std::uint32_t svc) override {
    if (svc >= FIRST_NATIVE_SVC ? native_call(svc) : fast_call(svc))
      return;
    halting_svc = svc;
    cpu->HaltExecution(HaltReasonSvc);
  }
  void ExceptionRaised(VAddr64 pc, Dynarmic::A64::Exception exception) override {
    using Dynarmic::A64::Exception;
    switch (exception) {
    case Exception::NoExecuteFault:
      cpu->HaltExecution(Dynarmic::HaltReason::MemoryAbort);
      break;
    case Exception::Breakpoint:
      cpu->HaltExecution(HaltReasonBreakpoint);
      break;
    case Exception::WaitForInterrupt:
    case Exception::WaitForEvent:
    case Exception::SendEvent:
    case Exception::SendEventLocal:
    case Exception::Yield:
      break;
    default:
      std::fprintf(stderr, "Unsupported instruction at %llx\n",
                   (unsigned long long)pc);
      cpu->HaltExecution(HaltReasonUndefinedInstruction);
    }
  }
  void AddTicks(std::uint64_t ticks) override {
    ticks_remaining = ticks > ticks_remaining ? 0 : ticks_remaining - ticks;
  }
  std::uint64_t GetTicksRemaining() override { return ticks_remaining; }
  std::uint64_t GetCNTPCT() override {
    return std::uint64_t(
        std::chrono::steady_clock::now().time_since_epoch().count());
  }
};

class DynarmicWrapper64 final : public CpuBase {
  static constexpr size_t ADDRESS_BITS = 33;
  static constexpr std::uint64_t UPPER = std::uint64_t(1) << 32;

  Environment64 env;
  std::unique_ptr<Dynarmic::A64::Jit> cpu;
  std::unique_ptr<Dynarmic::ExclusiveMonitor> mon;
  std::uint64_t tpidr_el0 = 0;
  std::uint64_t tpidrro_el0 = 0;

  // While the guest isn't running, these hold its registers. The first one is
  // a view that the code written for 32-bit mode understands: r7, r13, r14 and
  // r15 stand in for x29, sp, x30 and pc. The other elements are meaningless.
  std::array<std::uint32_t, 16> regs32{};
  std::array<std::uint64_t, 31> x_regs{};
  std::array<std::uint64_t, 64> v_regs{};
  std::uint32_t pstate = 0;

public:
  DynarmicWrapper64(void *direct_memory_access_ptr, size_t null_page_count) {
    Dynarmic::A64::UserConfig config;
    config.callbacks = &env;
    mon = std::make_unique<Dynarmic::ExclusiveMonitor>(1);
    config.global_monitor = mon.get();
    // Otherwise it would have to keep the registers in memory up to date before
    // every access, which makes everything a lot slower. The price is that code
    // runs on until the end of its block after a bad access.
    config.check_halt_on_memory_access = false;
    config.define_unpredictable_behaviour = true;
    config.cntfrq_el0 = 1000000000;
    config.tpidr_el0 = &tpidr_el0;
    config.tpidrro_el0 = &tpidrro_el0;
    if (direct_memory_access_ptr) {
      // The host's memory protection finds bad accesses: there's nothing below
      // the memory that belongs to addresses that start with 1, and the area
      // around the null pointer is inaccessible, see src/mem/host.rs.
      // Those accesses go to the callbacks after all.
      (void)null_page_count;
      config.fastmem_pointer = std::uintptr_t(direct_memory_access_ptr) - UPPER;
      config.fastmem_address_space_bits = ADDRESS_BITS;
      config.silently_mirror_fastmem = false;
      // Guest threads all run on one host thread, so there's no need to watch
      // what others do with the memory in the meantime.
      config.fastmem_exclusive_access = true;
      config.unsafe_optimizations = true;
      config.optimizations |=
          Dynarmic::OptimizationFlag::Unsafe_IgnoreGlobalMonitor;
      // On x86, making sure that results that aren't numbers have exactly the
      // same bits as on ARM takes several times as long as the calculation.
      config.optimizations |= Dynarmic::OptimizationFlag::Unsafe_InaccurateNaN;
    }
    cpu = std::make_unique<Dynarmic::A64::Jit>(config);
    env.cpu = cpu.get();
  }

  static std::uint64_t address(std::uint32_t value) {
    return value ? UPPER | value : 0;
  }
  // x29 and x30 usually contain addresses, but code that needs many registers
  // uses them for other things too. So the upper half only gets filled in if
  // the emulator has changed the register.
  static void update(std::uint64_t &x, std::uint32_t value) {
    if (std::uint32_t(x) != value) {
      x = address(value);
    }
  }

  const std::uint32_t *regs() const override { return regs32.data(); }
  std::uint32_t *regs() override { return regs32.data(); }
  std::uint64_t *x() override { return x_regs.data(); }
  std::uint64_t *v() override { return v_regs.data(); }
  void set_thread_block(std::uint64_t address) override {
    tpidrro_el0 = address;
  }

  // Only the flags of conditions. The rest would be about 32-bit code.
  std::uint32_t cpsr() const override {
    return pstate & 0xf0000000;
  }
  void set_cpsr(std::uint32_t cpsr) override {
    pstate = (pstate & 0x0fffffff) | (cpsr & 0xf0000000);
  }

  void invalidate_cache_range(VAddr start, std::uint32_t size) override {
    cpu->InvalidateCacheRange(UPPER | start, size);
  }

  void swap_context(touchHLE_DynarmicContext *context) override {
    std::swap(context->regs, regs32);
    std::swap(context->x, x_regs);
    std::swap(context->v, v_regs);
    std::swap(context->cpsr, pstate);
    std::swap(context->tpidr, tpidr_el0);
    std::swap(context->tpidrro, tpidrro_el0);
    cpu->ClearExclusiveState();
  }

  std::int32_t run_or_step(touchHLE_Mem *mem,
                           const FastCallContext *fast_calls,
                           std::uint64_t *ticks) override {
    env.fast_calls = fast_calls;
    update(x_regs[29], regs32[7]);
    update(x_regs[30], regs32[14]);
    cpu->SetRegisters(x_regs);
    std::array<Dynarmic::A64::Vector, 32> vectors;
    static_assert(sizeof(vectors) == sizeof(v_regs));
    std::memcpy(&vectors, &v_regs, sizeof(vectors));
    cpu->SetVectors(vectors);
    cpu->SetSP(address(regs32[13]));
    cpu->SetPC(address(regs32[15]));
    cpu->SetPstate(pstate);

    env.mem = mem;
    env.has_fault = false;
    env.fault_pc = 0;
    Dynarmic::HaltReason hr;
    if (ticks) {
      env.ticks_remaining = *ticks;
      hr = cpu->Run();
      *ticks = env.ticks_remaining;
    } else {
      hr = cpu->Step();
    }
    env.mem = nullptr;

    x_regs = cpu->GetRegisters();
    vectors = cpu->GetVectors();
    std::memcpy(&v_regs, &vectors, sizeof(vectors));
    pstate = cpu->GetPstate();
    regs32[7] = std::uint32_t(x_regs[29]);
    regs32[13] = std::uint32_t(cpu->GetSP());
    regs32[14] = std::uint32_t(x_regs[30]);
    regs32[15] = std::uint32_t(cpu->GetPC());

    if (Dynarmic::Has(hr, Dynarmic::HaltReason::MemoryAbort)) {
      std::fprintf(stderr, "Bad memory access at 0x%llx, by the code at 0x%llx\n",
                   (unsigned long long)env.fault_address,
                   (unsigned long long)env.fault_pc);
      return -2;
    } else if (Dynarmic::Has(hr, HaltReasonUndefinedInstruction)) {
      return -3;
    } else if (Dynarmic::Has(hr, HaltReasonBreakpoint)) {
      return -4;
    } else if (Dynarmic::Has(hr, HaltReasonSvc)) {
      return std::int32_t(env.halting_svc);
    }
    return -1;
  }
};

extern "C" {

CpuBase *touchHLE_DynarmicWrapper_new(void *direct_memory_access_ptr,
                                      size_t null_page_count, bool is_64bit) {
  if (is_64bit) {
    return new DynarmicWrapper64(direct_memory_access_ptr, null_page_count);
  }
  return new DynarmicWrapper(direct_memory_access_ptr, null_page_count);
}
std::uint64_t *touchHLE_DynarmicWrapper_x(CpuBase *cpu) { return cpu->x(); }
std::uint64_t *touchHLE_DynarmicWrapper_v(CpuBase *cpu) { return cpu->v(); }
void touchHLE_DynarmicWrapper_set_thread_block(CpuBase *cpu,
                                               std::uint64_t address) {
  cpu->set_thread_block(address);
}
void touchHLE_DynarmicWrapper_delete(CpuBase *cpu) { delete cpu; }

const std::uint32_t *
touchHLE_DynarmicWrapper_regs_const(const CpuBase *cpu) {
  return cpu->regs();
}
std::uint32_t *touchHLE_DynarmicWrapper_regs_mut(CpuBase *cpu) {
  return cpu->regs();
}

std::uint32_t touchHLE_DynarmicWrapper_cpsr(const CpuBase *cpu) {
  return cpu->cpsr();
}
void touchHLE_DynarmicWrapper_set_cpsr(CpuBase *cpu,
                                       std::uint32_t cpsr) {
  cpu->set_cpsr(cpsr);
}

void touchHLE_DynarmicWrapper_swap_context(CpuBase *cpu,
                                           touchHLE_DynarmicContext *context) {
  cpu->swap_context(context);
}

void touchHLE_DynarmicWrapper_invalidate_cache_range(CpuBase *cpu,
                                                     VAddr start,
                                                     std::uint32_t size) {
  cpu->invalidate_cache_range(start, size);
}

std::int32_t touchHLE_DynarmicWrapper_run_or_step(CpuBase *cpu,
                                                  touchHLE_Mem *mem,
                                                  const FastCallContext *fast_calls,
                                                  std::uint64_t *ticks) {
  return cpu->run_or_step(mem, fast_calls, ticks);
}
}

} // namespace touchHLE::cpu
