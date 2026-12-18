# Building the RYuneROM kernel (RayCore-KRNL v2.0, SM-G973F)

This is the kernel in `boot.img` of **RYuneROM v16** for the Galaxy S10 (SM-G973F, `beyond1lte`), One UI 5.1:
RayCore-KRNL v2.0 with KernelSU-Next (v3.4.0) and SUSFS, branch `ryunerom-oneui5.1` of this repository.

> **Do not use `./build.sh` for RYuneROM.** It builds its configuration from `exynos9820_defconfig` + `beyond1lte.config`, which is
> not the RYuneROM kernel: the One UI 7 brightness workaround is switched on (`CONFIG_ONEUI7_WORKAROUND`, wrong brightness on One UI 5.1),
> the CPU/GPU overclock command line is missing, and it expects a separate SAR ramdisk. Use the steps below.

## 1. Toolchain

The compiler is the AOSP prebuilt `clang-r547379` (LLVM, integrated assembler): folder `clang-r547379` of the AOSP repository
`platform/prebuilts/clang/host/linux-x86`. It is not part of this repository: `toolchain/` is in `.gitignore`, only
`toolchain/mkbootimg` and `toolchain/mkdtimg` are committed. `clang --version` of the build:
`Android (13174946, +pgo, +bolt, +lto, +mlgo, based on r547379) clang version 20.0.0`.

```sh
cd <this repository>
export PATH=/path/to/clang-r547379/bin:$PATH
OUT=../ryunerom-kernel-out          # any empty folder outside the source tree
mkdir -p "$OUT"
```

## 2. Configuration

The full configuration of the release is `yurom/configs/SM-G973F.config`, with `arch/arm64/configs/ksu.config` (KernelSU-Next and
SUSFS) merged on top:

```sh
cp yurom/configs/SM-G973F.config "$OUT/base.config"
ARCH=arm64 ./scripts/kconfig/merge_config.sh -m -O "$OUT" "$OUT/base.config" arch/arm64/configs/ksu.config
make ARCH=arm64 O="$OUT" LLVM=1 LLVM_IAS=1 olddefconfig
```

Checked on 2026-12-06: the `.config` these three commands give is identical (all 5,330 settings) to the one the RYuneROM v16 kernel was
built with. It keeps, among others:

- `# CONFIG_ONEUI7_WORKAROUND is not set`
- `CONFIG_CMDLINE="exynos9820_cpu_oc=3016000 exynos9820_cluster_oc=1 exynos9820_gpu_oc=806000"` with `CONFIG_CMDLINE_EXTEND=y`
- `# CONFIG_ANDROID_SAR_RAMDISK is not set`, `CONFIG_INITRAMFS_SOURCE=""`
- `CONFIG_LOCALVERSION="-RayCore-KRNL-v2.0"`
- `CONFIG_KSU=y` and the `CONFIG_KSU_SUSFS_*` options

The KernelSU-Next version the manager sees is pinned in `KernelSU-Next/kernel/Kbuild` (`KSU_VERSION_OVERRIDE ?= 33294`, tag `v3.4.0`);
nothing has to be passed on the `make` line for it.

## 3. Build

```sh
make ARCH=arm64 O="$OUT" LLVM=1 LLVM_IAS=1 -j"$(nproc)"
```

Result: `$OUT/arch/arm64/boot/Image` (the release kernel is 52,981,784 bytes).

## 4. `boot.img`

The release `boot.img` is an Android boot image, header version 1, that holds only this `Image`: no ramdisk, no second stage, no recovery
DTBO. Its header:

| Field | Value |
| --- | --- |
| header version | 1 (header size 1648) |
| page size | 2048 |
| base / kernel offset / tags offset | `0x10000000` / `0x00008000` / `0x00000100` (kernel at `0x10008000`, tags at `0x10000100`) |
| ramdisk and second | size 0, address 0 |
| board | `SRPRI28B016KU` |
| OS version / patch level | 12.0.0 / 2023-03 |
| command line | `androidboot.selinux=permissive androidboot.selinux=permissive loop.max_part=7` |

The image is padded with zeros to 57,671,680 bytes (55 MiB, the size of the S10's `boot` partition).

For the release, the kernel was put into an existing boot image with exactly this header; only the kernel bytes were replaced. With the
`mkbootimg` of this repository the same header values are:

```sh
./toolchain/mkbootimg --header_version 1 --pagesize 2048 \
  --base 0x10000000 --kernel_offset 0x00008000 --tags_offset 0x00000100 \
  --ramdisk_offset 0xF0000000 --second_offset 0xF0000000 \
  --board SRPRI28B016KU --os_version 12.0.0 --os_patch_level 2023-03 \
  --cmdline 'androidboot.selinux=permissive androidboot.selinux=permissive loop.max_part=7' \
  --kernel "$OUT/arch/arm64/boot/Image" -o boot.img
```

(`0xF0000000` added to the base wraps to address 0, as in `build.sh`.) This command was **not** compared byte for byte with the release
image; the header `id` field of the release image was not recomputed when its kernel was replaced.

`dtb.img` and `dtbo.img` of RYuneROM are not built from this repository: they are the S10's own (the vibrator driver falls back to the
`haptic,period` value of the stock DTBO, commit `65eda05`).

## 5. Branch `o2.5` (Project O2.5)

Branch `o2.5` is the kernel of Project O2.5 (One UI 2.5, Android 10, on the same phone; https://github.com/RayShocker/Project-O2.5,
patch P18). The steps above apply, with these differences:

- Configuration: `yurom/configs/SM-G973F_O25.config` instead of `SM-G973F.config`, with `arch/arm64/configs/ksu.config` merged on top
  the same way. It sets `CONFIG_LOCALVERSION="-RayCore-KRNL-v2.0-O2.5"`, `CONFIG_RT_GROUP_SCHED=y`,
  `# CONFIG_ANDROID_BINDERFS is not set` and `CONFIG_PROC_SPOOF_CMDLINE_RUST=y`.
- Rust: with `CONFIG_PROC_SPOOF_CMDLINE_RUST=y` the command line flag replacement is `rust/rycmdline`, built by `fs/proc/Makefile`.
  It needs `cargo` and `rustc` on `PATH` (built with `rustc` 1.99.1 through `rustup`) and the `rust-src` component:

  ```sh
  rustup component add rust-src
  ```

  The Makefile calls `cargo` itself (`aarch64-unknown-none-softfloat`, `-Zbuild-std=core`, `-Zfixed-x18`, `RUSTC_BOOTSTRAP=1`);
  nothing has to be passed on the `make` line.
- `boot.img`: the `Image` goes into the Project O2.5 boot image (P18), not into the RYuneROM v16 header of section 4.

## Licenses of the parts

- The kernel: GPL-2.0 (see `COPYING`), based on Samsung's Exynos 9820 kernel source, via the YuROM Ultra kernel.
- KernelSU-Next: the part built into the kernel, `KernelSU-Next/kernel/`, is GPL-2.0 (its own `LICENSE`);
  the rest of the KernelSU-Next project is GPL-3.0.
- SUSFS (`fs/susfs.c`, `include/linux/susfs.h`, `include/linux/susfs_def.h` and its hooks in the kernel):
  from susfs4ksu by simonpunk (https://gitlab.com/simonpunk/susfs4ksu), licensed GPL-3.0-or-later
  (Copyright (C) 2024 simonpunk, see the `LICENSE` of susfs4ksu).
  Taken from the copy at https://github.com/kutemeikito/susfs4ksu, branch `kernel-4.14`, commit `77905b5` (v1.5.5);
  `fs/susfs.c` was changed for KernelSU-Next, the two headers are unchanged.

Note on transparency: SUSFS (GPL-3.0-or-later) is built into this kernel, whose core is GPL-2.0-only.
This is common practice in the Android kernel community, but in the reading of the Free Software Foundation
the two licenses are not compatible, so the license status of the combined kernel binary is not settled.
This repository does not claim otherwise: the complete source of every part is published here,
with each part's license and authors kept.
