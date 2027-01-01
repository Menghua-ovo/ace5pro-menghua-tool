package com.menghua.tempo;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;

import java.io.File;
import java.io.FileNotFoundException;
import java.util.Locale;

/**
 * 纯原生只读文件分享 ContentProvider（无需引入 AndroidX 依赖，保持 APK < 500 KB）。
 *
 * 安全红线：
 *   - exported="false" + grantUriPermissions="true"；
 *   - 严格通过 getCanonicalPath() 校验白名单目录与文件名前缀，杜绝 ".." 目录穿越：
 *     仅放行 /sdcard/Download/menghua-tempo-*、/storage/emulated/0/Download/menghua-tempo-*
 *     以及本应用私有缓存 getCacheDir()/share/* 下的导出诊断包/图片文件。
 */
public final class TempoShareProvider extends ContentProvider {

    public static final String AUTHORITY = "com.menghua.tempo.fileprovider";

    @Override
    public boolean onCreate() {
        return true;
    }

    public static Uri buildUriForFile(android.content.Context ctx, File file) {
        if (ctx == null || file == null) {
            return null;
        }
        try {
            String canon = file.getCanonicalPath();
            if (!isAllowedCanonicalPath(ctx, canon)) {
                return null;
            }
            return new Uri.Builder()
                    .scheme("content")
                    .authority(AUTHORITY)
                    .appendPath("share")
                    .appendQueryParameter("p", canon)
                    .build();
        } catch (Throwable t) {
            return null;
        }
    }

    static boolean isAllowedCanonicalPath(android.content.Context ctx, String canon) {
        if (canon == null || canon.length() == 0) {
            return false;
        }
        try {
            File f = new File(canon);
            String name = f.getName();
            if (ctx != null) {
                File privShare = new File(ctx.getCacheDir(), "share");
                String privPrefix = privShare.getCanonicalPath() + File.separator;
                if (canon.startsWith(privPrefix)) {
                    return true;
                }
            }
            boolean isTempoExport = name.startsWith("menghua-tempo-")
                    || name.startsWith("menghua_tempo-")
                    || name.startsWith("menghua-ace5pro-");
            if (!isTempoExport) {
                return false;
            }
            String[] roots = {
                    "/storage/emulated/0/Download",
                    "/sdcard/Download",
                    "/data/media/0/Download"
            };
            for (int i = 0; i < roots.length; i++) {
                try {
                    String rp = new File(roots[i]).getCanonicalPath() + File.separator;
                    if (canon.startsWith(rp)) {
                        return true;
                    }
                } catch (Throwable ignored) {
                }
                if (canon.startsWith(roots[i] + "/")) {
                    return true;
                }
            }
        } catch (Throwable ignored) {
        }
        return false;
    }

    private File resolveSafeFile(Uri uri) throws FileNotFoundException {
        if (uri == null) {
            throw new FileNotFoundException("null uri");
        }
        String raw = uri.getQueryParameter("p");
        if (raw == null || raw.length() == 0) {
            throw new FileNotFoundException("missing path");
        }
        try {
            File f = new File(raw);
            String canon = f.getCanonicalPath();
            if (!isAllowedCanonicalPath(getContext(), canon)) {
                throw new SecurityException("path not in share allowlist");
            }
            File cf = new File(canon);
            if (!cf.isFile()) {
                throw new FileNotFoundException("not a regular file");
            }
            return cf;
        } catch (FileNotFoundException e) {
            throw e;
        } catch (Throwable t) {
            throw new FileNotFoundException("invalid path");
        }
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection,
                        String[] selectionArgs, String sortOrder) {
        try {
            File f = resolveSafeFile(uri);
            String[] cols = projection != null ? projection
                    : new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
            String[] outCols = new String[cols.length];
            Object[] row = new Object[cols.length];
            int n = 0;
            for (int i = 0; i < cols.length; i++) {
                String c = cols[i];
                if (OpenableColumns.DISPLAY_NAME.equals(c)) {
                    outCols[n] = OpenableColumns.DISPLAY_NAME;
                    row[n] = f.getName();
                    n++;
                } else if (OpenableColumns.SIZE.equals(c)) {
                    outCols[n] = OpenableColumns.SIZE;
                    row[n] = Long.valueOf(f.length());
                    n++;
                }
            }
            String[] finalCols = new String[n];
            Object[] finalRow = new Object[n];
            System.arraycopy(outCols, 0, finalCols, 0, n);
            System.arraycopy(row, 0, finalRow, 0, n);
            MatrixCursor mc = new MatrixCursor(finalCols, 1);
            mc.addRow(finalRow);
            return mc;
        } catch (Throwable t) {
            return null;
        }
    }

    @Override
    public String getType(Uri uri) {
        try {
            File f = resolveSafeFile(uri);
            String name = f.getName().toLowerCase(Locale.US);
            if (name.endsWith(".tar.gz") || name.endsWith(".tgz")) {
                return "application/gzip";
            }
            // 显式声明 PNG，避免部分精简 ROM 缺失 MimeTypeMap 扩展名映射导致分享面板不识别图片
            if (name.endsWith(".png")) {
                return "image/png";
            }
            int dot = name.lastIndexOf('.');
            if (dot >= 0) {
                String ext = name.substring(dot + 1);
                String mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
                if (mime != null) {
                    return mime;
                }
            }
        } catch (Throwable ignored) {
        }
        return "application/octet-stream";
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!"r".equals(mode)) {
            throw new SecurityException("read-only provider");
        }
        File f = resolveSafeFile(uri);
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        throw new UnsupportedOperationException("read-only");
    }

    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        throw new UnsupportedOperationException("read-only");
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        throw new UnsupportedOperationException("read-only");
    }
}
