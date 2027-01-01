package com.adzim.wizlab;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;

/** Lets another app read one file that the person chose to open or paste there. Nothing else can be reached. */
public class Files extends ContentProvider {
    static Uri uri(File f) {
        return new Uri.Builder().scheme("content").authority("com.adzim.wizlab.files").path(f.getPath()).build();
    }

    static String kind(String name) {
        String ext = name.substring(name.lastIndexOf('.') + 1).toLowerCase();
        String k = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
        return k == null ? "application/octet-stream" : k;
    }

    /** Only what WizLab saved, and what it put out to be shared. */
    private File file(Uri u) throws FileNotFoundException {
        try {
            File f = new File(u.getPath()).getCanonicalFile();
            for (File d : new File[] {Main.out(), Main.share(getContext())}) {
                if (f.getPath().startsWith(d.getCanonicalPath() + "/") && f.isFile()) return f;
            }
        } catch (IOException e) {
            // the same as not there
        }
        throw new FileNotFoundException();
    }

    @Override public boolean onCreate() { return true; }
    @Override public String getType(Uri u) { return kind(u.getPath()); }

    @Override public ParcelFileDescriptor openFile(Uri u, String mode) throws FileNotFoundException {
        if (!"r".equals(mode)) throw new FileNotFoundException("only for reading");
        return ParcelFileDescriptor.open(file(u), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override public Cursor query(Uri u, String[] want, String a, String[] b, String c) {
        try {
            File f = file(u);
            String[] cols = want == null ? new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE} : want;
            Object[] row = new Object[cols.length];
            for (int i = 0; i < cols.length; i++) {
                if (OpenableColumns.DISPLAY_NAME.equals(cols[i])) row[i] = f.getName();
                if (OpenableColumns.SIZE.equals(cols[i])) row[i] = f.length();
            }
            MatrixCursor m = new MatrixCursor(cols, 1);
            m.addRow(row);
            return m;
        } catch (FileNotFoundException e) {
            return null;
        }
    }

    @Override public Uri insert(Uri u, ContentValues v) { return null; }
    @Override public int delete(Uri u, String a, String[] b) { return 0; }
    @Override public int update(Uri u, ContentValues v, String a, String[] b) { return 0; }
}
