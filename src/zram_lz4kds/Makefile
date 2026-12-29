# SPDX-License-Identifier: GPL-2.0-only
# Out-of-tree Kbuild for PKR110 (6.6.118-android15-8-4k) oplus_bsp_hybridswap_zram.ko
# Upstream dependency isolation: depends only on vmlinux + oplus_bsp_zsmalloc.ko
# (no panel_event_notifier / mm_osvelte / sched_assist / qcom_dma_heaps coupling).

ccflags-y += -I$(src)/..
ccflags-y += -DCONFIG_CRYSTAL_HYBRIDSWAP_SDDC=1
ccflags-y += -DCONFIG_HYBRIDSWAP=1
ccflags-y += -DCONFIG_HYBRIDSWAP_SWAPD=1
ccflags-y += -DCONFIG_HYBRIDSWAP_CORE=1
ccflags-y += -DCONFIG_KCOMPRESSD=1
ccflags-y += -DCONFIG_CRYPTO_LZ4K=1
ccflags-y += -DCONFIG_CRYPTO_ZSTDN=1
ccflags-y += -DCONFIG_CRYPTO_ZSTDN_O=1
ifeq ($(OPLUS_C16_VARIANT),1)
ccflags-y += -DOPLUS_C16_VARIANT=1
endif

obj-m := oplus_bsp_hybridswap_zram.o

oplus_bsp_hybridswap_zram-y := \
	zcomp.o \
	zram_drv.o \
	kcompressd.o \
	hybridswap/hybridmain.o \
	hybridswap/hybridswapd.o \
	hybridswap/hybridswap.o \
	hybridswap/display.o \
	lz4kd/lz4kd_encode.o \
	lz4kd/lz4kd_decode.o \
	lz4kd/lz4kd_encode_delta.o \
	sddc/crystal_sddc_codec.o \
	sddc/crystal_sddc.o

ifeq ($(CONFIG_ARM64)$(CONFIG_KERNEL_MODE_NEON),yy)
oplus_bsp_hybridswap_zram-y += lz4kd/lz4kd_neon.o
CFLAGS_REMOVE_lz4kd/lz4kd_neon.o += -mgeneral-regs-only
CFLAGS_lz4kd/lz4kd_neon.o += -ffreestanding -isystem $(shell $(CC) -print-file-name=include)
endif
