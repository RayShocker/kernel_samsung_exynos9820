// SPDX-License-Identifier: GPL-2.0
#include <linux/fs.h>
#include <linux/init.h>
#include <linux/proc_fs.h>
#include <linux/seq_file.h>
#include <asm/setup.h>
#ifdef CONFIG_PROC_SPOOF_CMDLINE
#include <linux/sched.h>
#include <linux/security.h>
#include <linux/string.h>
#endif

enum {
	FLAG_DELETE = 0,
	FLAG_REPLACE,
};

static char new_command_line[COMMAND_LINE_SIZE];

#ifdef CONFIG_KSU_SUSFS_SPOOF_CMDLINE_OR_BOOTCONFIG
extern int susfs_spoof_cmdline_or_bootconfig(struct seq_file *m);
#endif

#ifdef CONFIG_PROC_SPOOF_CMDLINE
/*
 * Android 10 first-stage init treats the device as unlocked only when
 * androidboot.verifiedbootstate=orange; with the spoofed value it rejects
 * the vbmeta and cannot mount /product (boot loop). Show pid 1 the real
 * command line while it still runs in the initial "kernel" SELinux context
 * (first stage, before the policy is loaded). Second-stage init and every
 * other process see the spoofed command line.
 */
static bool cmdline_show_real(void)
{
	u32 secid = 0, len = 0;
	char *ctx = NULL;
	bool real;

	if (!is_global_init(current))
		return false;
	security_task_getsecid(current, &secid);
	if (security_secid_to_secctx(secid, &ctx, &len) || !ctx)
		return true;
	real = !strcmp(ctx, "kernel");
	security_release_secctx(ctx, len);
	return real;
}
#endif

static int cmdline_proc_show(struct seq_file *m, void *v)
{
#ifdef CONFIG_KSU_SUSFS_SPOOF_CMDLINE_OR_BOOTCONFIG
	if (!susfs_spoof_cmdline_or_bootconfig(m)) {
		seq_putc(m, '\n');
		return 0;
	}
#endif
#ifdef CONFIG_PROC_SPOOF_CMDLINE
	if (cmdline_show_real()) {
		seq_puts(m, saved_command_line);
		seq_putc(m, '\n');
		return 0;
	}
#endif
	seq_puts(m, new_command_line);
	seq_putc(m, '\n');
	return 0;
}

static int cmdline_proc_open(struct inode *inode, struct file *file)
{
	return single_open(file, cmdline_proc_show, NULL);
}

static const struct file_operations cmdline_proc_fops = {
	.open		= cmdline_proc_open,
	.read		= seq_read,
	.llseek		= seq_lseek,
	.release	= single_release,
};

#ifdef CONFIG_PROC_SPOOF_CMDLINE
#ifdef CONFIG_PROC_SPOOF_CMDLINE_RUST
int rycmdline_replace_flag(char *buf, size_t size, const char *flag,
			   const char *val);

static int process_flag(int replace, const char *flag, const char *new_var)
{
	if (!replace || !new_var)
		return 0;
	return rycmdline_replace_flag(new_command_line, COMMAND_LINE_SIZE,
				      flag, new_var);
}
#else
static int process_flag(int replace, const char *flag, const char *new_var)
{
	char *start_flag, *end_flag, *next_flag;
	char *last_char = new_command_line + COMMAND_LINE_SIZE;
	size_t rest_len, flag_len, cmd_len, var_len, nvar_len;
	int ret = 0;

	/* Ensure all instances of a flag are removed */
	while ((start_flag = strnstr(new_command_line, flag, COMMAND_LINE_SIZE))) {
		end_flag = strnchr(start_flag, last_char - start_flag, ' ');

		/* this may happend when copied cmdline is filled up fully */
		if (end_flag > last_char)
			end_flag = last_char;

		cmd_len = strlen(new_command_line);
		if (unlikely(cmd_len > COMMAND_LINE_SIZE))
			break;

		next_flag = end_flag + 1;
		rest_len = (size_t)(last_char - end_flag);
		flag_len = (size_t)(end_flag - start_flag);

		if (replace) {
			if (!new_var)
				break;

			nvar_len = strlen(new_var);
			var_len = flag_len - strlen(flag);

			// sanity check
			if (nvar_len > var_len &&
			    (cmd_len + (nvar_len - var_len)) > COMMAND_LINE_SIZE)
				break;
		}

		if (rest_len)
			memmove(start_flag, next_flag, rest_len);

		memset(last_char - flag_len, '\0', flag_len);

		ret++;

		/* remove token first, insert at the last */
		if (replace) {
			cmd_len = strlen(new_command_line);
			if (unlikely(cmd_len > COMMAND_LINE_SIZE))
				break;

			sprintf(new_command_line + cmd_len, " %s%s", flag, new_var);

			// TODO: restrict rest space clean

			/* avoid dead loop */
			break;
		}
	}

	return ret;
}
#endif
#endif

static int __init proc_cmdline_init(void)
{
	memcpy(new_command_line, saved_command_line,
		min((size_t)COMMAND_LINE_SIZE, strlen(saved_command_line)));

#ifdef CONFIG_PROC_SPOOF_CMDLINE
	/*
	 * Remove various flags from command line seen by userspace in order to
	 * pass SafetyNet CTS check.
	 */
	process_flag(FLAG_REPLACE, "androidboot.verifiedbootstate=", "green"); // Play Integrity API / SafetyNet
	process_flag(FLAG_REPLACE, "androidboot.warranty_bit=", "0"); // Bootloader status and Knox
	process_flag(FLAG_REPLACE, "androidboot.fmp_config=", "1"); // Samsung Knox FMP / FIPS
	process_flag(FLAG_REPLACE, "androidboot.em.status=", "0x0"); // Samsung "Custom" status shown in Settings
#endif

	proc_create("cmdline", 0, NULL, &cmdline_proc_fops);
	return 0;
}
fs_initcall(proc_cmdline_init);
