package app.memepocket.mobile;

import android.app.*; import android.content.*; import android.database.Cursor;
import android.graphics.*; import android.media.MediaScannerConnection;
import android.net.Uri; import android.os.*; import android.provider.*;
import android.text.*; import android.util.LruCache; import android.view.*;
import android.webkit.WebView; import android.widget.*;
import java.io.*; import java.net.*; import java.util.*;
import java.util.concurrent.*; import java.util.zip.*;

public class Main extends Activity {
    final List<File> all = new ArrayList<>(), shown = new ArrayList<>();
    final List<String> folders = new ArrayList<>();
    final ExecutorService pool = Executors.newFixedThreadPool(3);
    final Handler ui = new Handler(Looper.getMainLooper());
    final LruCache<String, Bitmap> cache = new LruCache<String, Bitmap>((int) (Runtime.getRuntime().maxMemory() / 8)) {
        @Override protected int sizeOf(String k, Bitmap b) { return b.getByteCount(); }
    };
    EditText search; Spinner spinner; GridView grid; TextView empty; GridAdapter adapter;
    int cell;
    Button imp,syn;
    void rounded(View v,int color,int radius){
        android.graphics.drawable.GradientDrawable bg=new android.graphics.drawable.GradientDrawable();
        bg.setColor(color);bg.setCornerRadius(dp(radius));v.setBackground(bg);
    }
    void working(boolean busy){
        imp.setEnabled(!busy);syn.setEnabled(!busy);
        syn.setText(busy?"处理中…":"互连电脑");
        if(busy)getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
    }

    @Override public void onCreate(Bundle b) {
        super.onCreate(b);
        cell = (getResources().getDisplayMetrics().widthPixels - dp(20) - dp(18)) / 4;
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL); root.setBackgroundColor(0xFFFAFAFA);
        LinearLayout top = new LinearLayout(this);
        top.setGravity(Gravity.CENTER_VERTICAL); top.setPadding(dp(12), dp(8), dp(12), dp(4));
        search = new EditText(this); search.setHint("搜索表情");
        rounded(search,0xFFEDEFEF,16); search.setPadding(dp(14),0,dp(10),0);search.setSingleLine(true); search.setTextSize(15);
        top.addView(search, new LinearLayout.LayoutParams(0, dp(44), 1));
        spinner = new Spinner(this);
        LinearLayout.LayoutParams sp = new LinearLayout.LayoutParams(dp(120), dp(44)); sp.leftMargin = dp(8);
        top.addView(spinner, sp); root.addView(top);
        FrameLayout mid = new FrameLayout(this);
        grid = new GridView(this); grid.setNumColumns(4);
        grid.setStretchMode(GridView.STRETCH_COLUMN_WIDTH);
        grid.setHorizontalSpacing(dp(6)); grid.setVerticalSpacing(dp(6));
        grid.setPadding(dp(10), dp(4), dp(10), dp(6)); grid.setClipToPadding(false);
        empty = new TextView(this); empty.setText("暂无表情，点击下方按钮导入");
        empty.setGravity(Gravity.CENTER); empty.setTextColor(0xFF888888); empty.setVisibility(View.GONE);
        mid.addView(grid, new FrameLayout.LayoutParams(-1, -1));
        mid.addView(empty, new FrameLayout.LayoutParams(-1, -1));
        root.addView(mid, new LinearLayout.LayoutParams(-1, 0, 1));
        LinearLayout bottom = new LinearLayout(this);
        bottom.setPadding(dp(12), dp(10), dp(12), dp(12));
        bottom.setBackgroundColor(Color.WHITE); bottom.setElevation(dp(4));
        imp = new Button(this); syn = new Button(this);rounded(imp,0xFFE8F0EC,15);imp.setTextColor(0xFF235C4B);rounded(syn,0xFF235C4B,15);syn.setTextColor(Color.WHITE);
        imp.setText("导入图片"); syn.setText("互连电脑");
        LinearLayout.LayoutParams bp = new LinearLayout.LayoutParams(0, dp(52), 1);
        bp.rightMargin = dp(6); bottom.addView(imp, bp);
        LinearLayout.LayoutParams bp2 = new LinearLayout.LayoutParams(0, dp(52), 1);
        bp2.leftMargin = dp(6); bottom.addView(syn, bp2); root.addView(bottom);
        setContentView(root); adapter = new GridAdapter(); grid.setAdapter(adapter);
        search.addTextChangedListener(new SimpleWatcher() {
            @Override public void onTextChanged(CharSequence s, int a, int b, int c) { filter(); }
        });
        spinner.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override public void onItemSelected(AdapterView<?> p, View v, int pos, long id) { filter(); }
            @Override public void onNothingSelected(AdapterView<?> p) {}
        });
        grid.setOnItemClickListener((p, v, pos, id) -> share(shown.get(pos)));
        grid.setOnItemLongClickListener((p, v, pos, id) -> { preview(shown.get(pos)); return true; });
        imp.setOnClickListener(v -> pick()); syn.setOnClickListener(v -> syncDialog()); reload();
    }

    @Override protected void onDestroy() { pool.shutdownNow(); super.onDestroy(); }
    int dp(int v) { return (int) (v * getResources().getDisplayMetrics().density + 0.5f); }
    void toast(String s) { Toast.makeText(this, s, Toast.LENGTH_SHORT).show(); }

    void reload() {
        all.clear(); all.addAll(Pocket.list(this));
        Set<String> set = new TreeSet<>(); collect(Pocket.root(this), "", set);
        folders.clear(); folders.add("全部"); folders.addAll(set);
        spinner.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, folders));
        filter();
    }
    static void collect(File dir, String rel, Set<String> out) {
        File[] fs = dir.listFiles(); if (fs == null) return;
        for (File f : fs) if (f.isDirectory()) {
            String r = rel.isEmpty() ? f.getName() : rel + "/" + f.getName();
            out.add(r); collect(f, r, out);
        }
    }
    void filter() {
        if (adapter == null) return;
        String q = search.getText().toString().trim().toLowerCase(Locale.ROOT);
        int pos = spinner.getSelectedItemPosition();
        String folder = pos >= 0 && pos < folders.size() ? folders.get(pos) : "全部";
        String base = Pocket.root(this).getAbsolutePath() + "/";
        String prefix = folder.equals("全部") ? "" : folder + "/"; shown.clear();
        for (File f : all) {
            String rel = f.getAbsolutePath().substring(base.length()).replace(File.separatorChar, '/');
            if ((prefix.isEmpty() || rel.startsWith(prefix)) && f.getName().toLowerCase(Locale.ROOT).contains(q)) shown.add(f);
        }
        empty.setText(all.isEmpty()?"从相册导入，或连接电脑同步表情":"没有找到表情");adapter.notifyDataSetChanged(); empty.setVisibility(shown.isEmpty() ? View.VISIBLE : View.GONE);
    }

    class GridAdapter extends BaseAdapter {
        @Override public int getCount() { return shown.size(); }
        @Override public Object getItem(int i) { return shown.get(i); }
        @Override public long getItemId(int i) { return i; }
        @Override public View getView(int i, View v, ViewGroup p) {
            ImageView iv = v instanceof ImageView ? (ImageView) v : new ImageView(Main.this);
            iv.setLayoutParams(new AbsListView.LayoutParams(cell, cell));
            iv.setScaleType(ImageView.ScaleType.FIT_CENTER); rounded(iv,Color.WHITE,12);iv.setClipToOutline(true);
            load(iv, shown.get(i)); return iv;
        }
    }
    void load(ImageView iv, File f) {
        String path = f.getAbsolutePath(); iv.setTag(path); iv.setImageDrawable(null);
        Bitmap hit = cache.get(path); if (hit != null) { iv.setImageBitmap(hit); return; }
        pool.execute(() -> {
            Bitmap bmp = decode(path, cell); if (bmp == null) return;
            cache.put(path, bmp);
            ui.post(() -> { if (path.equals(iv.getTag())) iv.setImageBitmap(bmp); });
        });
    }
    static Bitmap decode(String path, int target) {
        BitmapFactory.Options o = new BitmapFactory.Options(); o.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(path, o); int s = 1;
        while (Math.max(o.outWidth, o.outHeight) / (s * 2) >= target) s *= 2;
        o.inJustDecodeBounds = false; o.inSampleSize = s; o.inPreferredConfig = Bitmap.Config.RGB_565;
        return BitmapFactory.decodeFile(path, o);
    }

    void preview(File f) {
        Dialog d = new Dialog(this, android.R.style.Theme_Material_NoActionBar_Fullscreen);
        WebView w = new WebView(this); w.setBackgroundColor(Color.BLACK);
        w.getSettings().setBuiltInZoomControls(true); w.getSettings().setDisplayZoomControls(false);
        w.getSettings().setAllowFileAccess(false);w.getSettings().setAllowContentAccess(true);
        w.getSettings().setUseWideViewPort(true);w.getSettings().setLoadWithOverviewMode(true);
        w.loadUrl(Share.uri(f).toString());
        FrameLayout frame=new FrameLayout(this);frame.addView(w,new FrameLayout.LayoutParams(-1,-1));
        Button close=new Button(this);close.setText("关闭");close.setOnClickListener(v->d.dismiss());
        frame.addView(close,new FrameLayout.LayoutParams(dp(80),dp(52),Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL));
        d.setContentView(frame);
        d.setOnDismissListener(x -> w.destroy()); d.show();
    }
    void share(File f) {
        Uri u = Share.uri(f);
        Intent it = new Intent(Intent.ACTION_SEND).setType(getContentResolver().getType(u))
            .putExtra(Intent.EXTRA_STREAM, u);it.setClipData(ClipData.newRawUri(f.getName(), u));it
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        startActivity(Intent.createChooser(it, "分享到"));
    }
    void pick() {
        startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE).setType("image/*")
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true), 1);
    }
    @Override protected void onActivityResult(int req, int res, Intent data) {
        super.onActivityResult(req, res, data);
        if (req != 1 || res != RESULT_OK || data == null) return;
        List<Uri> uris = new ArrayList<>();
        if (data.getClipData() != null) {
            for (int i = 0; i < data.getClipData().getItemCount(); i++) uris.add(data.getClipData().getItemAt(i).getUri());
        } else if (data.getData() != null) uris.add(data.getData());
        working(true);toast("正在导入 " + uris.size() + " 张…");
        pool.execute(() -> {
            int ok = 0; for (Uri u : uris) try { Pocket.add(this, u); ok++; } catch (Exception ignored) {}
            final int n = ok; ui.post(() -> { if(isDestroyed())return;working(false);toast("已导入 " + n + " 张"+(n<uris.size()?"，部分图片格式或大小不支持":"")); reload(); });
        });
    }

    void syncDialog() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL); box.setPadding(dp(20), dp(4), dp(20), 0);
        EditText addr = new EditText(this), code = new EditText(this);
        addr.setHint("Windows 地址（IPv4:端口）"); code.setHint("16 位配对码");
        TextView hint=new TextView(this);hint.setText("连接同一 Wi-Fi，在电脑端点「手机互连」。同步会向两端添加缺少的图片，不会删除文件。");box.addView(hint);
        addr.setSingleLine(true);addr.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_URI);
        code.setSingleLine(true);code.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS|InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        box.addView(addr); box.addView(code);
        new AlertDialog.Builder(this).setTitle("互连电脑").setView(box).setNegativeButton("取消", null)
            .setPositiveButton("同步", (d, w) -> {
                String a = addr.getText().toString().trim(), c = code.getText().toString().replace(" ","").trim();
                if (!validAddr(a) || !c.matches("[A-Za-z0-9]{16}")) { toast("请输入有效的 IPv4:端口 和 16 位配对码"); return; }
                working(true);toast("正在同步…");
                pool.execute(() -> {
                    String msg; try { msg = Pocket.sync(this, a, c); } catch (Exception e) { msg = "同步失败：" + e.getMessage(); }
                    final String result=msg;
                    ui.post(() -> {if(isDestroyed())return;working(false);
                        new AlertDialog.Builder(this).setTitle("互连结果").setMessage(result).setPositiveButton("好", null).show();
                        reload();
                    });
                });
            }).show();
    }
    static boolean validAddr(String s) {
        String[] p = s.split(":");
        if (p.length != 2 || !p[0].matches("\\d{1,3}(\\.\\d{1,3}){3}")) return false;
        for (String seg : p[0].split("\\.")) if (Integer.parseInt(seg) > 255) return false;
        try { int port = Integer.parseInt(p[1]); return port > 0 && port <= 65535; } catch (Exception e) { return false; }
    }
    abstract static class SimpleWatcher implements TextWatcher {
        @Override public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
        @Override public void afterTextChanged(Editable e) {}
    }
}
