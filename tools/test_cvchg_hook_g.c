// SPDX-License-Identifier: GPL-2.0-only
/*
 * Host-side C unit test for src/cvchg.c Hook G (pps_ibat canary & restore).
 *
 * Compiled against the live Hook G implementation extracted directly from
 * src/cvchg.c by tools/test_cvchg_hook_g.py. Covers:
 *   1. Neighbor oplus change while patched -> immediate restore + poisoned + restore_unconfirmed=0
 *   2. External third value modification -> refuse blind overwrite + poisoned + restore_unconfirmed=1
 *   3. Work pointer / address drift -> zero dereference of old addr + poisoned + restore_unconfirmed=1
 *   4. Normal enable/disable/target=0/unload restore + cvchg_exiting tail-write rejection
 */

#include <assert.h>
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef int32_t s32;
typedef uint32_t u32;
typedef struct { int v; } atomic_t;

#define ATOMIC_INIT(x) { (x) }
static inline int atomic_read(const atomic_t *a) { return a->v; }
static inline void atomic_set(atomic_t *a, int v) { a->v = v; }
static inline void atomic_inc(atomic_t *a) { a->v++; }
static inline int atomic_xchg(atomic_t *a, int v) { int old = a->v; a->v = v; return old; }

#define READ_ONCE(x) (*(volatile __typeof__(x) *)&(x))
#define WRITE_ONCE(x, val) (*(volatile __typeof__(x) *)&(x) = (val))
#define smp_load_acquire(p) READ_ONCE(*(p))
#define smp_store_release(p, v) WRITE_ONCE(*(p), (v))

static atomic_t cvchg_exiting = ATOMIC_INIT(0);

static inline void cv_irq_lock(atomic_t *lockv, unsigned long *flags)
{
	(void)lockv;
	*flags = 0;
}

static inline void cv_irq_unlock(atomic_t *lockv, unsigned long flags)
{
	(void)lockv;
	(void)flags;
}

static inline bool kaddr_valid(unsigned long a)
{
	return a >= 0x1000UL;
}

static unsigned long g_forbidden_addr_a;
static unsigned long g_forbidden_addr_b;
static int g_forbidden_hits;

static inline u32 puc_rd_u32(const void *p)
{
	unsigned long addr = (unsigned long)p;

	if ((g_forbidden_addr_a && addr == g_forbidden_addr_a) ||
	    (g_forbidden_addr_b && addr == g_forbidden_addr_b)) {
		g_forbidden_hits++;
		fprintf(stderr, "FATAL: dereferenced forbidden stale address %p\n", p);
		abort();
	}
	return *(const volatile u32 *)p;
}

static int int_str(char *buf, int v)
{
	return sprintf(buf, "%d", v);
}

static int kstrtoint(const char *s, unsigned int base, int *res)
{
	char *end = NULL;
	long val;

	if (!s || !*s)
		return -EINVAL;
	errno = 0;
	val = strtol(s, &end, (int)base);
	if (errno || end == s || (*end != '\0' && *end != '\n'))
		return -EINVAL;
	*res = (int)val;
	return 0;
}

struct kernel_param { int dummy; };
struct kernel_param_ops {
	int (*set)(const char *val, const struct kernel_param *kp);
	int (*get)(char *buf, const struct kernel_param *kp);
};
struct pt_regs { unsigned long regs[31]; };
struct kprobe {
	const char *symbol_name;
	int (*pre_handler)(struct kprobe *kp, struct pt_regs *regs);
};

static inline void test_pr_noop(const char *fmt, ...)
{
	(void)fmt;
}

#define module_param_cb(name, ops, arg, perm)
#define MODULE_PARM_DESC(name, desc)
#define pr_info(fmt, ...) test_pr_noop((fmt), ##__VA_ARGS__)
#define pr_warn(fmt, ...) test_pr_noop((fmt), ##__VA_ARGS__)

#include "hook_g_extracted.inc"

struct fake_pps_chip {
	u32 pad[64];
	s32 ibat_over_third;
	s32 ibat_over_oplus;
};

struct parsed_stat {
	int cols;
	int scan_ok;
	int captured;
	int active;
	int orig_ma;
	int cur_ma;
	int target_ma;
	int canary;
	int patched;
	int restore_unconfirmed;
};

static struct parsed_stat read_stat(void)
{
	char buf[256];
	struct parsed_stat st;
	int n;

	memset(buf, 0, sizeof(buf));
	memset(&st, 0, sizeof(st));
	n = pps_unlock_stat_get(buf, NULL);
	assert(n > 0 && n < (int)sizeof(buf));
	st.cols = sscanf(buf, "%d %d %d %d %d %d %d %d %d",
			 &st.scan_ok, &st.captured, &st.active,
			 &st.orig_ma, &st.cur_ma, &st.target_ma,
			 &st.canary, &st.patched, &st.restore_unconfirmed);
	return st;
}

static void reset_hook_g(struct fake_pps_chip *chip, s32 orig_third, s32 orig_oplus)
{
	memset(&pps_ibat, 0, sizeof(pps_ibat));
	atomic_set(&pps_ibat_lockv, 0);
	atomic_set(&pps_ibat_patched, 0);
	atomic_set(&cvchg_exiting, 0);
	pps_unlock_55w = 0;
	pps_ibat_target_ma = 0;
	g_forbidden_addr_a = 0;
	g_forbidden_addr_b = 0;
	g_forbidden_hits = 0;

	memset(chip, 0, sizeof(*chip));
	chip->ibat_over_third = orig_third;
	chip->ibat_over_oplus = orig_oplus;
	g_pps_ibat_third_off = (int)((unsigned long)&chip->ibat_over_third - (unsigned long)chip);
	g_pps_ibat_oplus_off = (int)((unsigned long)&chip->ibat_over_oplus - (unsigned long)chip);
	pps_ibat_scan_ok = true;
}

static void arm_hook_g_on_chip(struct fake_pps_chip *chip)
{
	struct pt_regs regs;
	struct parsed_stat st;

	memset(&regs, 0, sizeof(regs));
	regs.regs[0] = (unsigned long)chip;

	/* First capture */
	assert(pps_ibat_mon_pre(&pps_ibat_mon_kp, &regs) == 0);
	assert(pps_ibat_target_ma_set("6400", NULL) == 0);
	assert(pps_unlock_55w_set("1", NULL) == 0);
	assert(chip->ibat_over_third == 6400);

	st = read_stat();
	assert(st.cols >= 8);
	assert(st.scan_ok == 1 && st.captured == 1 && st.active == 1);
	assert(st.orig_ma == 4400 && st.cur_ma == 6400 && st.target_ma == 6400);
	assert(st.canary == 0 && st.patched >= 1 && st.restore_unconfirmed == 0);
}

static void test_case1_oplus_neighbor_change_restores_immediately(void)
{
	struct fake_pps_chip chip;
	struct parsed_stat st;

	reset_hook_g(&chip, 4400, 6800);
	arm_hook_g_on_chip(&chip);

	/* Neighbor oplus threshold changes while our 6400mA write is live */
	chip.ibat_over_oplus = 6900;
	pps_ibat_handle((unsigned long)&chip);

	/* Must poison against new writes AND immediately restore third -> 4400 */
	assert(chip.ibat_over_third == 4400);
	st = read_stat();
	assert(st.cols == 9);
	assert(st.active == 0);
	assert(st.canary == 1);
	assert(st.cur_ma == 4400);
	assert(st.restore_unconfirmed == 0);

	/* Subsequent enable attempts must remain blocked (fail-closed) */
	assert(pps_unlock_55w_set("1", NULL) == 0);
	assert(pps_ibat_target_ma_set("6400", NULL) == 0);
	pps_ibat_handle((unsigned long)&chip);
	assert(chip.ibat_over_third == 4400);

	/* Unload restore stays clean */
	pps_ibat_restore();
	assert(chip.ibat_over_third == 4400);
	st = read_stat();
	assert(st.restore_unconfirmed == 0);
	printf("PASS test_case1_oplus_neighbor_change_restores_immediately\n");
}

static void test_case2_third_external_overwrite_sets_unconfirmed(void)
{
	struct fake_pps_chip chip;
	struct parsed_stat st;

	reset_hook_g(&chip, 4400, 6800);
	arm_hook_g_on_chip(&chip);

	/* External code modifies third to an unexpected value 5500 */
	chip.ibat_over_third = 5500;
	pps_ibat_handle((unsigned long)&chip);

	/* Must NOT blindly overwrite 5500; must poison and flag restore_unconfirmed=1 */
	assert(chip.ibat_over_third == 5500);
	st = read_stat();
	assert(st.cols == 9);
	assert(st.active == 0);
	assert(st.canary == 1);
	assert(st.cur_ma == 5500);
	assert(st.restore_unconfirmed == 1);

	/* Disabling and unloading must still preserve 5500 and restore_unconfirmed=1 */
	assert(pps_unlock_55w_set("0", NULL) == 0);
	assert(pps_ibat_target_ma_set("0", NULL) == 0);
	pps_ibat_restore();
	assert(chip.ibat_over_third == 5500);
	st = read_stat();
	assert(st.restore_unconfirmed == 1);
	printf("PASS test_case2_third_external_overwrite_sets_unconfirmed\n");
}

static void test_case3_address_drift_never_derefs_old_and_sets_unconfirmed(void)
{
	struct fake_pps_chip chip1, chip2;
	struct parsed_stat st;

	reset_hook_g(&chip1, 4400, 6800);
	memset(&chip2, 0, sizeof(chip2));
	chip2.ibat_over_third = 4400;
	chip2.ibat_over_oplus = 6800;

	arm_hook_g_on_chip(&chip1);

	/* Mark chip1's addresses forbidden to prove zero dereference on address drift */
	g_forbidden_addr_a = (unsigned long)&chip1.ibat_over_third;
	g_forbidden_addr_b = (unsigned long)&chip1.ibat_over_oplus;

	pps_ibat_handle((unsigned long)&chip2);

	assert(g_forbidden_hits == 0);
	assert(chip1.ibat_over_third == 6400);
	assert(chip2.ibat_over_third == 4400);

	st = read_stat();
	assert(g_forbidden_hits == 0);
	assert(st.cols == 9);
	assert(st.active == 0);
	assert(st.canary == 1);
	assert(st.cur_ma == 0);
	assert(st.restore_unconfirmed == 1);

	/* Subsequent restore / toggle must also avoid touching stale chip1 address */
	assert(pps_unlock_55w_set("0", NULL) == 0);
	assert(pps_ibat_target_ma_set("0", NULL) == 0);
	pps_ibat_restore();
	assert(g_forbidden_hits == 0);
	assert(chip2.ibat_over_third == 4400);
	st = read_stat();
	assert(st.restore_unconfirmed == 1);
	printf("PASS test_case3_address_drift_never_derefs_old_and_sets_unconfirmed\n");
}

static void test_case4_normal_restore_and_exiting_guard(void)
{
	struct fake_pps_chip chip;
	struct parsed_stat st;
	char buf[32];

	reset_hook_g(&chip, 4400, 6800);
	arm_hook_g_on_chip(&chip);

	assert(pps_unlock_55w_get(buf, NULL) > 0);
	assert(strcmp(buf, "1\n") == 0);
	assert(pps_ibat_target_ma_get(buf, NULL) > 0);
	assert(strcmp(buf, "6400\n") == 0);

	/* Normal disable restores 4400 cleanly */
	assert(pps_unlock_55w_set("0", NULL) == 0);
	assert(chip.ibat_over_third == 4400);
	st = read_stat();
	assert(st.active == 0 && st.canary == 0 && st.restore_unconfirmed == 0);

	/* Re-enable works when not poisoned, then cvchg_exiting blocks tail writes */
	assert(pps_unlock_55w_set("1", NULL) == 0);
	assert(chip.ibat_over_third == 6400);

	atomic_xchg(&cvchg_exiting, 1);
	pps_ibat_restore();
	assert(chip.ibat_over_third == 4400);

	assert(pps_unlock_55w_set("1", NULL) == -ENODEV);
	assert(pps_ibat_target_ma_set("6400", NULL) == -ENODEV);
	assert(chip.ibat_over_third == 4400);

	(void)pps_unlock_55w_ops;
	(void)pps_ibat_target_ma_ops;
	(void)pps_unlock_stat_ops;
	(void)pps_ibat_kp_ok;
	printf("PASS test_case4_normal_restore_and_exiting_guard\n");
}

int main(void)
{
	test_case1_oplus_neighbor_change_restores_immediately();
	test_case2_third_external_overwrite_sets_unconfirmed();
	test_case3_address_drift_never_derefs_old_and_sets_unconfirmed();
	test_case4_normal_restore_and_exiting_guard();
	printf("ALL 4 HOOK G C UNIT TESTS PASSED\n");
	return 0;
}
