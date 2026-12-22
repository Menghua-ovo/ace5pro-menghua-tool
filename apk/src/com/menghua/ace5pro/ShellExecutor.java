package com.menghua.ace5pro;

import android.util.Log;

import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * 持久的 root shell 执行器。
 *
 * 关键设计：
 * - 依次尝试多个 su 路径，避免依赖 PATH（应用进程的 PATH 不一定含 /system/bin）
 * - 记录每次启动失败的具体原因到 logcat，便于排查
 * - 只启动一个 su 进程，所有命令复用
 * - 哨兵字符串分隔输出与退出码，看门狗线程负责超时
 */
public final class ShellExecutor {

    private static final String TAG = "MenghuaShell";
    private static final String MARKER_PREFIX = "__MENGHUA_DONE_";
    private static final long DEFAULT_TIMEOUT_MS = 25000L;

    /** 按优先级依次尝试的 su 位置。 */
    private static final String[] SU_CANDIDATES = {
            "/system/bin/su",           // KernelSU / SukiSU 的兼容层
            "/debug_ramdisk/su",        // Magisk
            "/sbin/su",                 // 老版本 Magisk
            "/data/adb/ksu/bin/su",     // KernelSU 自带
            "/system/xbin/su",          // 传统位置
            "su",                       // 最后才依赖 PATH
    };

    /** 最近一次启动失败的详细信息，供 UI 展示。 */
    public static volatile String lastError = "";

    private Process process;
    private BufferedWriter stdin;
    private BufferedReader stdout;
    private String suPath;
    private volatile int shellGen = 0;
    private final Object lock = new Object();

    public Result exec(String command) {
        return exec(command, DEFAULT_TIMEOUT_MS);
    }

    public Result exec(String command, long timeoutMs) {
        synchronized (lock) {
            if (!ensureShell()) {
                return new Result(-1, "", "root_unavailable");
            }

            final Process p = process;
            final int gen = shellGen;
            final AtomicBoolean finished = new AtomicBoolean(false);
            final String marker = MARKER_PREFIX + UUID.randomUUID().toString().replace("-", "") + "__";

            Thread watchdog = new Thread(new Runnable() {
                @Override
                public void run() {
                    try {
                        Thread.sleep(timeoutMs);
                    } catch (InterruptedException e) {
                        return;
                    }
                    if (!finished.get()) {
                        Log.w(TAG, "命令超时，强杀 shell");
                        try {
                            // 仅当仍是同一个 shell 实例时才杀，避免旧超时线程误杀新 shell
                            if (shellGen == gen) {
                                p.destroyForcibly();
                            }
                        } catch (Exception ignored) {
                        }
                    }
                }
            });
            watchdog.setDaemon(true);
            watchdog.start();

            try {
                // 命令整体包在子 shell 中，哨兵另起一行输出（前置 \n），
                // 避免命令末尾无换行或带 # 注释时哨兵拼在行尾导致匹配失败/假死。
                stdin.write("(\n" + command + "\n)\n");
                stdin.write("__mh_rc=$?; printf '\\n%s%s\\n' '" + marker + "' \"$__mh_rc\"\n");
                stdin.flush();

                StringBuilder sb = new StringBuilder();
                String line;
                while ((line = stdout.readLine()) != null) {
                    if (line.startsWith(marker)) {
                        finished.set(true);
                        watchdog.interrupt();
                        int code = -1;
                        try {
                            code = Integer.parseInt(line.substring(marker.length()).trim());
                        } catch (NumberFormatException ignored) {
                        }
                        return new Result(code, sb.toString(), "");
                    }
                    sb.append(line).append('\n');
                }

                finished.set(true);
                watchdog.interrupt();
                Log.w(TAG, "shell 意外关闭，输出长度=" + sb.length());
                destroy();
                return new Result(-1, sb.toString(), "shell_closed");

            } catch (Exception e) {
                finished.set(true);
                watchdog.interrupt();
                Log.e(TAG, "读写 shell 失败: " + e, e);
                destroy();
                String msg = e.getMessage();
                return new Result(-1, "", msg == null ? e.getClass().getSimpleName() : msg);
            }
        }
    }

    /** 检查是否已取得 root。 */
    public boolean checkRoot() {
        Result r = exec("id -u", 15000L);
        Log.i(TAG, "checkRoot: code=" + r.code + " out=" + r.out.trim() + " err=" + r.err);
        return r.code == 0 && "0".equals(r.out.trim());
    }

    private boolean ensureShell() {
        if (process != null && process.isAlive()) {
            return true;
        }

        lastError = "";

        // 已确定过可用路径，优先重用
        if (suPath != null) {
            if (spawn(suPath)) {
                return true;
            }
            suPath = null;
        }

        for (String candidate : SU_CANDIDATES) {
            if (spawn(candidate)) {
                suPath = candidate;
                Log.i(TAG, "使用 su: " + candidate);
                return true;
            }
        }

        Log.e(TAG, "所有 su 路径均不可用");
        return false;
    }

    private boolean spawn(String path) {
        Process p = null;
        BufferedWriter w = null;
        BufferedReader r = null;
        try {
            p = new ProcessBuilder(path).redirectErrorStream(false).start();

            w = new BufferedWriter(new OutputStreamWriter(p.getOutputStream(), "UTF-8"));
            r = new BufferedReader(new InputStreamReader(p.getInputStream(), "UTF-8"));

            // stderr 后台消费，防止管道写满导致 su 阻塞
            final BufferedReader errStream =
                    new BufferedReader(new InputStreamReader(p.getErrorStream(), "UTF-8"));
            Thread errDrain = new Thread(new Runnable() {
                @Override
                public void run() {
                    try {
                        String l;
                        while ((l = errStream.readLine()) != null) {
                            Log.w(TAG, "su stderr: " + l);
                        }
                    } catch (IOException ignored) {
                    }
                }
            });
            errDrain.setDaemon(true);
            errDrain.start();

            // 轻量探针：确认 su 真能执行命令并返回输出，再锁定为可用路径
            if (!probeShell(r, w)) {
                String em = path + " -> probe_failed";
                lastError = lastError.isEmpty() ? em : (lastError + "\n" + em);
                Log.w(TAG, "su 探针失败: " + path);
                try { w.close(); } catch (Exception ignored) {
                }
                try { r.close(); } catch (Exception ignored) {
                }
                try { p.destroyForcibly(); } catch (Exception ignored) {
                }
                return false;
            }

            process = p;
            stdin = w;
            stdout = r;
            shellGen++;
            return true;

        } catch (Exception e) {
            String em = path + " -> " + e.getClass().getSimpleName() + ": " + e.getMessage();
            lastError = lastError.isEmpty() ? em : (lastError + "\n" + em);
            Log.w(TAG, "启动失败 " + em);
            if (w != null) {
                try { w.close(); } catch (Exception ignored) {
                }
            }
            if (r != null) {
                try { r.close(); } catch (Exception ignored) {
                }
            }
            if (p != null) {
                try {
                    p.destroy();
                } catch (Exception ignored) {
                }
            }
            return false;
        }
    }

    /** 向新启动的 shell 写入一个探针标记，限时等待回显，确认 su 可用。 */
    private boolean probeShell(final BufferedReader r, final BufferedWriter w) {
        final String marker = "__MH_PROBE_" + UUID.randomUUID().toString().replace("-", "") + "__";
        try {
            w.write("printf '\\n%s\\n' '" + marker + "'\n");
            w.flush();
        } catch (Exception e) {
            return false;
        }
        final AtomicBoolean ok = new AtomicBoolean(false);
        Thread reader = new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    String line;
                    while ((line = r.readLine()) != null) {
                        if (line.startsWith(marker)) {
                            ok.set(true);
                            return;
                        }
                    }
                } catch (IOException ignored) {
                }
            }
        });
        reader.setDaemon(true);
        reader.start();
        try {
            // 首次启动可能弹出 Magisk / Root 管理器授权窗口，留足 10 秒避免误判超时
            reader.join(10000L);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        return ok.get();
    }

    public void destroy() {
        BufferedWriter w = stdin;
        BufferedReader r = stdout;
        Process p = process;
        stdin = null;
        stdout = null;
        process = null;
        if (w != null) {
            try { w.close(); } catch (Exception ignored) {
            }
        }
        if (r != null) {
            try { r.close(); } catch (Exception ignored) {
            }
        }
        if (p != null) {
            try {
                p.destroyForcibly();
            } catch (Exception ignored) {
            }
            try { p.getOutputStream().close(); } catch (Exception ignored) {
            }
            try { p.getInputStream().close(); } catch (Exception ignored) {
            }
            try { p.getErrorStream().close(); } catch (Exception ignored) {
            }
        }
    }

    /** 命令执行结果。 */
    public static final class Result {
        public final int code;
        public final String out;
        public final String err;

        public Result(int code, String out, String err) {
            this.code = code;
            this.out = out == null ? "" : out;
            this.err = err == null ? "" : err;
        }
    }
}
