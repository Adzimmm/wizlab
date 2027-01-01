package com.adzim.wizlab;

import android.Manifest;
import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.database.Cursor;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.system.Os;
import android.text.InputType;
import android.util.Log;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.webkit.MimeTypeMap;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * What only Java can ask of Android: the keyboard, the file picker, the clipboard and other apps. Everything that is seen is
 * drawn and decided in Rust; the two talk with one call each way, a word and its text.
 */
public class Main extends NativeActivity {
    static { System.loadLibrary("wizlab"); }

    /** Between the parts of a text that holds more than one thing. */
    private static final String AND = "\u0001";
    private static Main now;
    private Keys keys;

    private static native void said(String what, String text);

    static File out() {
        return new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "WizLab");
    }
    static File share(Context c) {
        File f = new File(c.getCacheDir(), "share");
        f.mkdirs();
        return f;
    }

    @Override protected void onCreate(Bundle b) {
        now = this;
        // what was lent or not finished the last time
        for (String d : new String[] {"in", "tmp", "share"}) clear(new File(getCacheDir(), d));
        new File(getCacheDir(), "tmp").mkdirs();
        said("home", getFilesDir() + AND + getCacheDir() + AND + out());
        tellState(getResources().getConfiguration());
        super.onCreate(b); // the Rust side begins here

        keys = new Keys(this);
        addContentView(keys, new ViewGroup.LayoutParams(1, 1));
        getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        if (Build.VERSION.SDK_INT >= 29) getWindow().setNavigationBarContrastEnforced(false);
        getWindow().getDecorView().setOnApplyWindowInsetsListener((v, i) -> {
            int top, low, typing;
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets bars = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                top = bars.top;
                low = bars.bottom;
                typing = i.isVisible(WindowInsets.Type.ime()) ? i.getInsets(WindowInsets.Type.ime()).bottom : 0;
            } else {
                top = i.getSystemWindowInsetTop();
                low = i.getStableInsetBottom();
                typing = i.getSystemWindowInsetBottom() > low ? i.getSystemWindowInsetBottom() : 0;
            }
            said("edges", top + " " + low + " " + typing);
            return i;
        });
        if (Build.VERSION.SDK_INT < 30 && checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.WRITE_EXTERNAL_STORAGE}, 2);
        }
        new Thread(this::tools).start();
        if (b == null) given(getIntent());
    }
    @Override protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        given(i);
    }
    @Override public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        tellState(c);
    }
    private void tellState(Configuration c) {
        boolean dark = (c.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        boolean calm = Settings.Global.getFloat(getContentResolver(), Settings.Global.ANIMATOR_DURATION_SCALE, 1) == 0;
        said("state", (dark ? "1" : "0") + (calm ? "1" : "0"));
    }

    /* ───────── what Rust asks for ───────── */

    static String call(String what, String text) {
        Main m = now;
        if (m == null) return "";
        if (what.equals("paste")) return m.paste();
        m.runOnUiThread(() -> {
            try {
                m.go(what, text);
            } catch (Exception e) {
                Log.w("WizLab", what, e);
                said("sorry", what);
            }
        });
        return "";
    }
    private void go(String what, String text) throws IOException {
        switch (what) {
            case "typing": keys.show(text.equals("1")); break;
            case "awake":
                if (text.equals("1")) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                break;
            case "bars": {
                // dark signs on a light page, and the other way round
                View v = getWindow().getDecorView();
                int light = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                v.setSystemUiVisibility(text.equals("dark") ? v.getSystemUiVisibility() & ~light : v.getSystemUiVisibility() | light);
                break;
            }
            case "pick": pick(text); break;
            case "copy": clip().setPrimaryClip(ClipData.newPlainText("WizLab", text)); break;
            case "copy picture": clip().setPrimaryClip(ClipData.newUri(getContentResolver(), "WizLab", Files.uri(new File(text)))); break;
            case "open": open(new File(text)); break;
            case "saved": MediaScannerConnection.scanFile(this, text.split(AND), null, null); break;
            case "install":
                startActivity(new Intent(Intent.ACTION_VIEW).setDataAndType(Files.uri(new File(text)), "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
                break;
            case "home": moveTaskToBack(true); break;
            case "fail":
                new android.app.AlertDialog.Builder(this).setTitle("WizLab cannot start").setMessage(text).setCancelable(false).setPositiveButton("Close", (d, n) -> {
                    finishAndRemoveTask();
                    System.exit(0);
                }).show();
                break;
            default: Log.w("WizLab", "nobody knows " + what);
        }
    }
    private ClipboardManager clip() {
        return (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
    }
    private String paste() {
        try {
            ClipData c = clip().getPrimaryClip();
            if (c == null || c.getItemCount() == 0) return "";
            Uri u = c.getItemAt(0).getUri();
            if (u != null) {
                String kind = getContentResolver().getType(u);
                if (kind != null && (kind.startsWith("image/") || kind.startsWith("video/"))) return "f" + bring(u, "in");
            }
            CharSequence s = c.getItemAt(0).coerceToText(this);
            return s == null ? "" : "t" + s;
        } catch (Exception e) {
            return "";
        }
    }
    private void open(File f) {
        if (f.isDirectory()) {
            Uri d = Uri.parse("content://com.android.externalstorage.documents/document/primary%3ADownload%2FWizLab");
            try {
                startActivity(new Intent(Intent.ACTION_VIEW).setDataAndType(d, "vnd.android.document/directory"));
            } catch (RuntimeException e) {
                startActivity(new Intent(android.app.DownloadManager.ACTION_VIEW_DOWNLOADS));
            }
            return;
        }
        Intent i = new Intent(Intent.ACTION_VIEW).setDataAndType(Files.uri(f), Files.kind(f.getName())).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        startActivity(Intent.createChooser(i, f.getName()));
    }

    /* ───────── files of other apps ───────── */

    private boolean keep;

    /** `text` is "keep" or "", "many" or "one", and the kinds of file. */
    private void pick(String text) {
        String[] t = text.split(AND, -1);
        keep = t[0].equals("keep");
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
        i.putExtra(Intent.EXTRA_MIME_TYPES, t[2].split(" ")).putExtra(Intent.EXTRA_ALLOW_MULTIPLE, t[1].equals("many"));
        startActivityForResult(i, 1);
    }
    @Override protected void onActivityResult(int n, int ok, Intent i) {
        super.onActivityResult(n, ok, i);
        if (n != 1) return;
        List<Uri> all = new ArrayList<>();
        if (ok == RESULT_OK && i != null) {
            ClipData c = i.getClipData();
            if (c != null) for (int k = 0; k < c.getItemCount(); k++) all.add(c.getItemAt(k).getUri());
            else if (i.getData() != null) all.add(i.getData());
        }
        bring(all, "files", keep ? "logo" : "in");
    }
    /** Something was shared with WizLab. */
    private void given(Intent i) {
        if (i == null) return;
        List<Uri> all = new ArrayList<>();
        if (Intent.ACTION_SEND.equals(i.getAction())) {
            Uri u = i.getParcelableExtra(Intent.EXTRA_STREAM);
            String s = i.getStringExtra(Intent.EXTRA_TEXT);
            if (u != null) all.add(u);
            else if (s != null) said("link", s);
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(i.getAction())) {
            List<Uri> l = i.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            if (l != null) all.addAll(l);
        }
        if (!all.isEmpty()) bring(all, "given", "in");
    }
    private void bring(List<Uri> all, String word, String to) {
        new Thread(() -> {
            StringBuilder s = new StringBuilder();
            boolean bad = false;
            for (Uri u : all) {
                try {
                    String p = bring(u, to);
                    s.append(s.length() == 0 ? "" : AND).append(p);
                } catch (Exception e) {
                    Log.w("WizLab", "a file could not be read", e);
                    bad = true;
                }
            }
            said(word, s.toString());
            if (bad) said("sorry", "read");
        }).start();
    }
    /** Android lends a file only for a while and without a path, so WizLab works on a copy of its own. */
    private String bring(Uri u, String to) throws IOException {
        // another app could name one of WizLab's own files and have it handed back
        if (!"content".equals(u.getScheme()) || "com.adzim.wizlab.files".equals(u.getAuthority())) throw new IOException("not a shared file");
        String name = null, kind = getContentResolver().getType(u);
        try (Cursor c = getContentResolver().query(u, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) name = c.getString(0);
        }
        // a name from another app must not lead out of the folder
        name = name == null ? "" : new File(name.replace('\u0001', ' ')).getName();
        if (name.isEmpty() || name.equals(".") || name.equals("..")) name = "File";
        String ext = kind == null ? null : MimeTypeMap.getSingleton().getExtensionFromMimeType(kind);
        if (name.lastIndexOf('.') < 1 && ext != null) name += "." + ext;
        File dir = new File(to.equals("logo") ? getFilesDir() : getCacheDir(), to + "/" + System.nanoTime());
        if (!dir.mkdirs()) throw new IOException("no room");
        File f = new File(dir, name);
        try (InputStream in = getContentResolver().openInputStream(u); OutputStream o = new FileOutputStream(f)) {
            if (in == null) throw new IOException("empty");
            pour(in, o);
        }
        return f.getPath();
    }

    /* ───────── ffmpeg and yt-dlp ───────── */

    /** Unpacks the helpers once after every installation, and gives them the names that the rest of WizLab looks for. */
    private void tools() {
        try {
            File bin = new File(getFilesDir(), "bin"), all = new File(getFilesDir(), "tools"), mark = new File(all, "done");
            clear(bin);
            bin.mkdirs();
            String want = String.valueOf(getPackageManager().getPackageInfo(getPackageName(), 0).lastUpdateTime);
            if (!mark.exists() || !want.equals(line(mark))) {
                clear(all);
                all.mkdirs();
                unpack(all);
                try (OutputStream o = new FileOutputStream(mark)) {
                    o.write(want.getBytes("UTF-8"));
                }
            }
            // Android only runs programs that came inside the app
            for (String n : new String[] {"python", "ffmpeg", "ffprobe", "qjs"}) {
                Os.symlink(getApplicationInfo().nativeLibraryDir + "/lib" + n + ".so", new File(bin, n).getPath());
            }
            for (String n : new String[] {"yt-dlp", "gallery-dl"}) {
                Os.symlink(new File(all, n).getPath(), new File(bin, n).getPath());
            }
        } catch (Exception e) {
            Log.e("WizLab", "the helpers are not ready", e);
        }
        said("tools", "");
    }
    private static String line(File f) throws IOException {
        try (BufferedReader r = new BufferedReader(new InputStreamReader(new java.io.FileInputStream(f), "UTF-8"))) {
            return r.readLine();
        }
    }
    private void unpack(File to) throws Exception {
        try (ZipInputStream z = new ZipInputStream(getAssets().open("tools.zip"))) {
            byte[] b = new byte[1 << 16];
            for (ZipEntry e; (e = z.getNextEntry()) != null; ) {
                File f = new File(to, e.getName());
                f.getParentFile().mkdirs();
                try (OutputStream o = new FileOutputStream(f)) {
                    for (int n; (n = z.read(b)) > 0; ) o.write(b, 0, n);
                }
            }
        }
        // a zip has no links of its own that Java can read, so they are written down beside it
        try (BufferedReader r = new BufferedReader(new InputStreamReader(getAssets().open("links.txt"), "UTF-8"))) {
            for (String l; (l = r.readLine()) != null; ) {
                String[] p = l.split("\t");
                File f = new File(to, p[0]);
                f.getParentFile().mkdirs();
                Os.symlink(p[1], f.getPath());
            }
        }
    }
    private static void pour(InputStream in, OutputStream o) throws IOException {
        byte[] b = new byte[1 << 16];
        for (int n; (n = in.read(b)) > 0; ) o.write(b, 0, n);
    }
    private static void clear(File f) {
        // a link is removed, not what it leads to
        File[] in = java.nio.file.Files.isSymbolicLink(f.toPath()) ? null : f.listFiles();
        if (in != null) for (File k : in) clear(k);
        f.delete();
    }

    /* ───────── the keyboard ───────── */

    /** Nothing is seen of this; it is where the keyboard of the phone writes to. */
    private static class Keys extends View {
        private String half = "";
        private boolean on;

        Keys(Context c) {
            super(c);
        }
        void show(boolean on) {
            this.on = on;
            // or Android brings the keyboard back with the window, when nobody writes
            setFocusable(on);
            setFocusableInTouchMode(on);
            InputMethodManager m = (InputMethodManager) getContext().getSystemService(INPUT_METHOD_SERVICE);
            half = "";
            if (on) {
                requestFocus();
                m.restartInput(this);
                m.showSoftInput(this, 0);
            } else {
                m.hideSoftInputFromWindow(getWindowToken(), 0);
            }
        }
        @Override public boolean onCheckIsTextEditor() { return on; }

        @Override public InputConnection onCreateInputConnection(EditorInfo e) {
            if (!on) return null;
            e.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD;
            e.imeOptions = EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI;
            return new BaseInputConnection(this, false) {
                private void change(String s, String keep) {
                    if (!half.isEmpty()) said("erase", String.valueOf(half.codePointCount(0, half.length())));
                    if (!s.isEmpty()) said("type", s);
                    half = keep;
                }
                @Override public boolean commitText(CharSequence s, int at) {
                    String t = s.toString();
                    if (t.equals("\n")) said("enter", "");
                    else change(t, "");
                    return true;
                }
                @Override public boolean setComposingText(CharSequence s, int at) {
                    change(s.toString(), s.toString());
                    return true;
                }
                @Override public boolean finishComposingText() {
                    half = "";
                    return true;
                }
                @Override public boolean deleteSurroundingText(int before, int after) {
                    if (before > 0) said("erase", String.valueOf(before));
                    return true;
                }
                @Override public boolean deleteSurroundingTextInCodePoints(int before, int after) {
                    return deleteSurroundingText(before, after);
                }
                @Override public boolean performEditorAction(int a) {
                    said("enter", "");
                    return true;
                }
                @Override public boolean sendKeyEvent(KeyEvent e) {
                    if (e.getAction() != KeyEvent.ACTION_DOWN) return true;
                    if (e.getKeyCode() == KeyEvent.KEYCODE_DEL) said("erase", "1");
                    else if (e.getKeyCode() == KeyEvent.KEYCODE_ENTER) said("enter", "");
                    else if (e.getUnicodeChar() != 0) said("type", new String(Character.toChars(e.getUnicodeChar())));
                    return true;
                }
            };
        }
    }
}
