using System;
using System.IO;
using System.Linq;
using System.Drawing;
using System.Windows.Forms;
using System.Collections.Generic;
using System.Security.Cryptography;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Diagnostics;

class Pocket : Form {
    [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h,int id,uint mod,uint key);
    [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr h,int id);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h,int m,IntPtr w,string s);
    static readonly string config=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"MemePocket","library.txt");
    static readonly string[][] groups=@"开心 快乐 高兴 乐呵 狂喜 哈哈 笑死 大笑 爆笑 乐了
难过 伤心 想哭 破防 泪目 哭哭 流泪
无语 无奈 麻了 服了 栓q 不想说话 翻白眼
震惊 惊讶 卧槽 离谱 傻眼
生气 愤怒 恼火 炸毛 血压飙升 气死 怒了
疑惑 问号 懵圈 迷惑 什么鬼 企鹅问号 不理解
尴尬 社死 难绷 脚趾扣地 冷场
感谢 谢谢 感恩 比心 爱你
打招呼 你好 哈喽 在吗 冒泡
告别 再见 拜拜 告辞 溜了
道歉 对不起 抱歉 认错 求原谅
鼓励 加油 冲鸭 奥利给 你可以
撒娇 卖萌 贴贴 求抱抱 委屈巴巴 可爱
摸鱼 划水 摆烂 躺平 咸鱼 不想上班
吃瓜 围观 看戏 前排 蹲后续
干饭 吃饭 开饭 好饿 馋了
睡觉 困了 晚安 熬夜 打哈欠
点赞 厉害 666 绝了 给力 牛啊
拒绝 达咩 不行 婉拒 下次一定
崩溃 疯了 裂开 抓狂 心态崩了
收到 好的 明白 没问题 ok
狗狗 狗子 柴犬 修勾 小狗
猫猫 猫咪 喵星人 小猫".Split('\n').Select(x=>x.Trim().Split(' ')).ToArray();
    public static int Score(string q,string data){
        data=data.ToLowerInvariant(); q=q.Trim().ToLowerInvariant();
        if(q=="")return 1;
        if(data.Contains(q))return 1000;
        int n=0;
        foreach(var term in q.Split(new[]{' ','，',','},StringSplitOptions.RemoveEmptyEntries)){
            if(data.Contains(term)){n+=100;continue;}
            foreach(var g in groups)
                if(g.Any(term.Contains)&&g.Any(data.Contains))n+=45;
            for(int i=0;i<term.Length-1;i++)if(data.Contains(term.Substring(i,2)))n+=5;
        }
        return n;
    }
    class Item {public string file,dir,id,tags;}
    static string Hash(string path){
        using(var sha=SHA256.Create())using(var stream=File.OpenRead(path))
            return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","");
    }
    static bool Supported(string p){return new[]{".png",".gif",".jpg",".jpeg",".bmp"}.Contains(Path.GetExtension(p).ToLowerInvariant());}
    static string Meta(string root,string hash){return Path.Combine(root,".memepocket",hash+".txt");}
    static string Tags(string root,string hash){
        var p=Meta(root,hash);return File.Exists(p)?File.ReadAllText(p):"";
    }
    static void Save(string path,string value){
        Directory.CreateDirectory(Path.GetDirectoryName(path));
        var tmp=path+"."+Guid.NewGuid()+".tmp";
        File.WriteAllText(tmp,value);
        if(File.Exists(path))File.Replace(tmp,path,null);else File.Move(tmp,path);
    }
    static bool Import(string src,string dest){
        if(!Directory.Exists(dest))throw new DirectoryNotFoundException("图库不可用，请切换图库。");
        if(!Supported(src))return false;
        string p=Path.Combine(dest,Path.GetFileName(src));
        for(int i=2;File.Exists(p);i++){
            if(Hash(p)==Hash(src))return false;
            p=Path.Combine(dest,Path.GetFileNameWithoutExtension(src)+" ("+i+")"+Path.GetExtension(src));
        }
        var tmp=p+"."+Guid.NewGuid()+".tmp";
        File.Copy(src,tmp);File.Move(tmp,p);return true;
    }
    string root,folder;
    List<Item> items=new List<Item>();
    List<string> dirs=new List<string>();
    TextBox query=new TextBox();
    ListBox sidebar=new ListBox();
    FlowLayoutPanel grid=new FlowLayoutPanel();
    Label status=new Label(),total=new Label();
    Button prev,next;
    NotifyIcon tray=new NotifyIcon();
    bool quit,busy,hot;
    int page,errors;
    const int size=15;
    Color ink=Color.FromArgb(38,40,43),accent=Color.FromArgb(47,53,56);
    Button Btn(string t,int x,int y,int width,Action act,bool primary=false){
        var b=new Button{Text=t,Left=x,Top=y,Width=width,Height=36,FlatStyle=FlatStyle.Flat,BackColor=primary?accent:Color.White,ForeColor=primary?Color.White:ink,Cursor=Cursors.Hand};
        b.FlatAppearance.BorderSize=0;b.Click+=(o,e)=>Safe(act);Controls.Add(b);return b;
    }
    void Safe(Action a){try{a();}catch(Exception ex){MessageBox.Show(this,ex.Message,"拾梗");}}
    public Pocket(bool testing=false){
        Text="拾梗"; Font=new Font("Microsoft YaHei UI",10);ForeColor=ink;
        BackColor=Color.FromArgb(247,247,247);ClientSize=new Size(956,650);
        FormBorderStyle=FormBorderStyle.FixedSingle;MaximizeBox=false;StartPosition=FormStartPosition.CenterScreen;
        Controls.Add(new Label{Text="文件夹",Left=20,Top=22,AutoSize=true,Font=new Font(Font.FontFamily,11,FontStyle.Bold),ForeColor=accent});
        query.SetBounds(205,21,614,32);query.Font=new Font(Font.FontFamily,12);Controls.Add(query);
        query.TextChanged+=(o,e)=>{page=0;Draw();};
        query.KeyDown+=(o,e)=>{if(e.KeyCode==Keys.Enter&&grid.Controls.Count>0){e.SuppressKeyPress=true;Safe(()=>Copy((Item)grid.Controls[0].Tag,false));}};
        Btn("导入图片",835,18,100,Pick,true);
        var options=new ContextMenuStrip();
        options.Items.Add("切换图库…",null,(o,e)=>Safe(Choose));
        options.Items.Add("打开文件夹",null,(o,e)=>Safe(()=>Process.Start("explorer.exe","\""+(folder??root)+"\"")));
        options.Items.Add("刷新    F5",null,(o,e)=>Scan());
        options.Items.Add("使用说明",null,(o,e)=>MessageBox.Show(this,"Ctrl + Alt + M   显示或隐藏\nEnter   复制首张结果\nEsc   隐藏窗口\n\n拖入图片即可导入，单击复制，右键编辑标签。\n在各台电脑上切换到同一云盘文件夹即可同步。\n\n当前图库   "+root,"拾梗"));
        options.Items.Add("退出拾梗",null,(o,e)=>Exit());
        Button more=null;
        more=Btn("···",144,17,42,()=>options.Show(more,0,more.Height));
        sidebar.SetBounds(20,84,166,467);sidebar.IntegralHeight=false;sidebar.BorderStyle=BorderStyle.None;sidebar.HorizontalScrollbar=true;
        sidebar.ItemHeight=34;sidebar.DrawMode=DrawMode.OwnerDrawFixed;
        sidebar.DrawItem+=(o,e)=>{if(e.Index<0)return;bool sel=(e.State&DrawItemState.Selected)!=0;
            e.Graphics.FillRectangle(sel?Brushes.Gainsboro:Brushes.White,e.Bounds);
            TextRenderer.DrawText(e.Graphics,sidebar.Items[e.Index].ToString(),Font,new Point(e.Bounds.X+9,e.Bounds.Y+7),sel?accent:ink);};
        sidebar.SelectedIndexChanged+=(o,e)=>{int i=sidebar.SelectedIndex;if(i<0)return;folder=i==0?null:dirs[i-1];page=0;Draw();};Controls.Add(sidebar);
        Btn("＋  新建文件夹",20,558,166,CreateFolder);
        grid.SetBounds(202,78,742,475);grid.AutoScroll=true;Controls.Add(grid);
        total.SetBounds(207,566,425,30);Controls.Add(total);
        prev=Btn("上一页",736,558,94,()=>{page--;Draw();});next=Btn("下一页",841,558,94,()=>{page++;Draw();});
        status.ForeColor=Color.DimGray;status.Font=new Font(Font.FontFamily,9);status.SetBounds(20,608,910,30);status.AutoEllipsis=true;Controls.Add(status);
        AllowDrop=true;DragEnter+=(o,e)=>{if(e.Data.GetDataPresent(DataFormats.FileDrop))e.Effect=DragDropEffects.Copy;};
        DragDrop+=(o,e)=>Safe(()=>AddFiles((string[])e.Data.GetData(DataFormats.FileDrop)));
        tray.Text="拾梗 · Ctrl + Alt + M";tray.Icon=SystemIcons.Application;tray.DoubleClick+=(o,e)=>Wake();
        tray.ContextMenu=new ContextMenu();tray.ContextMenu.MenuItems.Add("打开拾梗",(o,e)=>Wake());tray.ContextMenu.MenuItems.Add("退出",(o,e)=>Exit());
        Shown+=(o,e)=>Safe(()=>{
            SendMessage(query.Handle,0x1501,(IntPtr)1,"搜索文件名、标签或心情");
            if(testing)return;
            hot=RegisterHotKey(Handle,1,0x4003,77);tray.Visible=true;
            root=File.Exists(config)?File.ReadAllText(config):Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyPictures),"MemePocket");
            if(!File.Exists(config))Directory.CreateDirectory(root);
            Scan();query.Focus();
        });
        FormClosing+=(o,e)=>{if(!quit&&e.CloseReason==CloseReason.UserClosing){e.Cancel=true;Hide();}};
        FormClosed+=(o,e)=>{if(hot)UnregisterHotKey(Handle,1);tray.Dispose();};
    }
    void Exit(){quit=true;Close();}
    protected override void WndProc(ref Message m){
        if(m.Msg==0x312){if(Visible&&ContainsFocus)Hide();else Wake();}base.WndProc(ref m);
    }
    protected override bool ProcessCmdKey(ref Message m,Keys key){
        if(key==Keys.Escape){Hide();return true;}
        if(key==Keys.F5){Scan();return true;}
        return base.ProcessCmdKey(ref m,key);
    }
    void Wake(){Show();WindowState=FormWindowState.Normal;Activate();query.Focus();query.SelectAll();Scan();}
    void Choose(){
        if(busy)return;
        using(var f=new FolderBrowserDialog{Description="选择专用图库。多端同步请选择云盘内已下载到本机的文件夹。",SelectedPath=root}){
            if(f.ShowDialog(this)!=DialogResult.OK)return;
            Save(config,f.SelectedPath);root=f.SelectedPath;folder=null;query.Clear();items.Clear();Draw();Scan();
        }
    }
    void Pick(){
        using(var f=new OpenFileDialog{Multiselect=true,Filter="表情图片|*.jpg;*.jpeg;*.png;*.gif;*.bmp"})
            if(f.ShowDialog(this)==DialogResult.OK)AddFiles(f.FileNames);
    }
    void AddFiles(string[] files){
        if(busy){status.Text="正在扫描，请稍后再导入";return;}
        try{foreach(var p in files)if(File.Exists(p))Import(p,folder??root);}
        finally{query.Clear();Scan();}
    }
    string Ask(string title,string value){
        using(var f=new Form{Text=title,Font=Font,StartPosition=FormStartPosition.CenterParent,ClientSize=new Size(435,100),MaximizeBox=false,MinimizeBox=false}){
            var t=new TextBox{Text=value,Left=16,Top=15,Width=402};f.Controls.Add(t);
            var b=new Button{DialogResult=DialogResult.OK,Text="保存",Left=330,Top=53,Height=32,Width=88};f.Controls.Add(b);f.AcceptButton=b;
            return f.ShowDialog(this)==DialogResult.OK?t.Text.Trim():null;
        }
    }
    void CreateFolder(){
        if(busy)return;
        string name=Ask("在图库根目录新建分类","");
        if(String.IsNullOrEmpty(name))return;
        if(name.IndexOfAny(Path.GetInvalidFileNameChars())>=0||name.StartsWith(".")||name.EndsWith("."))throw new Exception("请输入有效的文件夹名");
        if(!Directory.Exists(root)|| (Directory.Exists(Path.Combine(root,name))&&IsLink(Path.Combine(root,name))))throw new IOException("目录不可用");
        folder=Directory.CreateDirectory(Path.Combine(root,name)).FullName;query.Clear();Scan();
    }
    // Cloud placeholders may be reparse points too. Skip only link-like entries.
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindFirstFile(string path,IntPtr data);
    [DllImport("kernel32.dll")] static extern bool FindClose(IntPtr handle);
    static bool IsLink(string path){
        if((File.GetAttributes(path)&FileAttributes.ReparsePoint)==0)return false;
        var buf=Marshal.AllocHGlobal(640);
        try{
            var h=FindFirstFile(path,buf);
            if(h==new IntPtr(-1))return true;
            FindClose(h);
            return (Marshal.ReadInt32(buf,36)&0x20000000)!=0;
        }finally{Marshal.FreeHGlobal(buf);}
    }
    void Walk(string dir,List<string> paths,List<Item> result){
        try{
            foreach(string d in Directory.GetDirectories(dir)){
                if(Path.GetFileName(d).StartsWith(".")||IsLink(d))continue;
                paths.Add(d);Walk(d,paths,result);
            }
            foreach(string p in Directory.GetFiles(dir).Where(Supported)){
                try{if(IsLink(p))continue;var hash=Hash(p);result.Add(new Item{file=p,dir=dir,id=hash,tags=Tags(root,hash)});}
                catch{errors++;}
            }
        }catch{errors++;}
    }
    async void Scan(){
        if(busy)return;
        busy=true;errors=0;status.Text="正在读取图库…";
        try{
            var paths=new List<string>{root};var result=new List<Item>();
            await Task.Run(()=>Walk(root,paths,result));
            if(IsDisposed)return;
            items=result;dirs=paths;sidebar.BeginUpdate();sidebar.Items.Clear();sidebar.Items.Add("全部表情");
            foreach(string d in paths)sidebar.Items.Add(d==root?"未分类":d.Substring(root.Length).TrimStart('\\'));
            sidebar.EndUpdate();sidebar.SelectedIndex=paths.IndexOf(folder)+1;
            status.Text=(hot?"Ctrl + Alt + M":"快捷键被占用，双击托盘唤起")+"     /     单击复制，右键编辑标签       "+(errors>0?"有 "+errors+" 处读取失败  ":"")+Path.GetFileName(root);
        }catch(Exception ex){status.Text=ex.Message;}finally{busy=false;}
    }
    void Draw(){
        if(prev==null)return;
        var hits=items.Where(i=>folder==null||i.dir==folder||(folder!=root&&i.dir.StartsWith(folder+"\\")))
            .Select(i=>new {item=i,score=Score(query.Text,i.file.Substring(root.Length)+" "+i.tags)})
            .Where(x=>x.score>0).OrderByDescending(x=>x.score).ToList();
        int pages=Math.Max(1,(hits.Count+size-1)/size);
        page=Math.Max(0,Math.Min(page,pages-1));prev.Enabled=page>0;next.Enabled=page+1<pages;
        prev.Visible=next.Visible=pages>1;
        total.Text=hits.Count+" 张表情"+(pages>1?"     /     第 "+(page+1)+" 页，共 "+pages+" 页":"");
        grid.SuspendLayout();
        try{
            while(grid.Controls.Count>0)grid.Controls[0].Dispose();
            if(hits.Count==0)grid.Controls.Add(new Label{Width=725,Height=438,BackColor=Color.White,TextAlign=ContentAlignment.MiddleCenter,Text=items.Count==0?
                "拖入图片，或点击右上角导入\n\n已有图库可在左上角 ··· 菜单中选择":"没有匹配的表情\n\n换个关键词，或选择「全部表情」"});
            foreach(var hit in hits.Skip(page*size).Take(size))Card(hit.item);
        }finally{grid.ResumeLayout();}
    }
    void Card(Item item){
        var box=new Panel{Width=140,Height=150,BackColor=Color.White,Tag=item,Cursor=Cursors.Hand};
        var pic=new PictureBox{Left=7,Top=7,Width=126,Height=110,SizeMode=PictureBoxSizeMode.Zoom};
        var label=new Label{Left=5,Top=120,Width=130,Height=24,TextAlign=ContentAlignment.MiddleCenter,AutoEllipsis=true,Text=Path.GetFileNameWithoutExtension(item.file),UseMnemonic=false};
        box.Controls.Add(pic);box.Controls.Add(label);
        try{
            using(var img=Image.FromFile(item.file)){
                double scale=Math.Min(252.0/img.Width,220.0/img.Height);
                pic.Image=new Bitmap(img,Math.Max(1,(int)(scale*img.Width)),Math.Max(1,(int)(scale*img.Height)));
            }
        }catch{label.Text="无法预览";}
        var menu=new ContextMenuStrip();
        menu.Items.Add("编辑搜索标签",null,(o,e)=>Safe(()=>{
            var t=Ask("搜索标签 · 用空格分隔",item.tags);
            if(t==null)return;
            if(Hash(item.file)!=item.id||Tags(root,item.id)!=item.tags)throw new Exception("图片或标签有变化，请刷新后再编辑。");
            Save(Meta(root,item.id),t);
            foreach(var i in items.Where(i=>i.id==item.id))i.tags=t;
            Draw();
        }));
        menu.Items.Add("复制原文件（保留 GIF）",null,(o,e)=>Safe(()=>Copy(item,true)));
        menu.Items.Add("在文件夹中显示",null,(o,e)=>Safe(()=>Process.Start("explorer.exe","/select,\""+item.file+"\"")));
        box.ContextMenuStrip=menu;
        foreach(Control c in new Control[]{box,pic,label})c.MouseClick+=(o,e)=>{if(e.Button==MouseButtons.Left)Safe(()=>Copy(item,false));};
        var thumb=pic.Image;
        box.Disposed+=(o,e)=>{if(thumb!=null)thumb.Dispose();menu.Dispose();};
        grid.Controls.Add(box);
    }
    void Copy(Item item,bool file){
        if(file||Path.GetExtension(item.file).ToLowerInvariant()==".gif"){
            var list=new System.Collections.Specialized.StringCollection();list.Add(item.file);Clipboard.SetFileDropList(list);
        }else using(var img=new Bitmap(item.file))Clipboard.SetImage(img);
        Hide();
    }
    static void Test(){
        var dir=Directory.CreateDirectory(Path.Combine(Environment.CurrentDirectory,"test-"+Guid.NewGuid())).FullName;
        var dest=Directory.CreateDirectory(Path.Combine(dir,"库")).FullName;
        string p=Path.Combine(dir,"摆烂.png");
        using(var b=new Bitmap(30,30)){
            b.Save(p,System.Drawing.Imaging.ImageFormat.Png);
            if(!Import(p,dest)||Import(p,dest))throw new Exception("duplicate");
            b.SetPixel(1,1,Color.Red);b.Save(p,System.Drawing.Imaging.ImageFormat.Png);
            if(!Import(p,dest)||Directory.GetFiles(dest).Length!=2)throw new Exception("collision");
        }
        var key=Hash(p);Save(Meta(dest,key),"无语");Save(Meta(dest,key),"麻了");
        File.Move(p,p+"2.png");
        if(Tags(dest,Hash(p+"2.png"))!="麻了"||Score("无语","麻了")==0||Score("不想上班","摆烂")==0||Score("猫猫","摸鱼")!=0)throw new Exception("search");
        using(var app=new Pocket(true)){
            app.StartPosition=FormStartPosition.Manual;app.Location=new Point(-5000,-5000);app.Show();Application.DoEvents();
            app.root=dest;app.Walk(dest,app.dirs,app.items);app.sidebar.Items.Add("全部表情");app.sidebar.SelectedIndex=0;app.Draw();
            if(app.grid.Controls.Count!=2)throw new Exception("grid");
            app.query.Text="无语";if(app.grid.Controls.Count!=1)throw new Exception("filter");
            Application.DoEvents();using(var preview=new Bitmap(app.Width,app.Height)){app.DrawToBitmap(preview,new Rectangle(Point.Empty,app.Size));preview.Save(Path.Combine(dir,"preview.png"),System.Drawing.Imaging.ImageFormat.Png);}
        }
        Console.WriteLine("PASS: duplicate collision tag-rename search scan grid filter");
    }
    [STAThread] static void Main(string[] args){
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        if(args.Contains("--test")){try{Test();}catch(Exception e){Console.WriteLine(e);Environment.ExitCode=1;}return;}
        using(var mutex=new System.Threading.Mutex(false,@"Local\MemePocket_Desktop")){
            if(!mutex.WaitOne(0)){MessageBox.Show("拾梗已在运行，按 Ctrl + Alt + M 或双击托盘图标。");return;}
            Application.Run(new Pocket());
        }
    }
}

