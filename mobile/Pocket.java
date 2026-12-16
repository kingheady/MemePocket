package app.memepocket.mobile;
import java.io.*;
import java.util.*;
import java.net.*;
import java.security.*;
import javax.crypto.*;
import javax.crypto.spec.*;
import org.json.*;
import android.content.Context;
import android.net.Uri;
import android.graphics.BitmapFactory;
import static java.nio.charset.StandardCharsets.UTF_8;
class Pocket {
 static final int MAX=8*1024*1024;
 static File root(Context c){File d=new File(c.getFilesDir(),"library");d.mkdirs();return d;}
 static List<File> list(Context c){ArrayList<File> out=new ArrayList<>();scan(root(c),out);return out;}
 static void scan(File d,List<File> out){
  File[] children=d.listFiles();if(children==null)return;
  Arrays.sort(children,(a,b)->Long.compare(b.lastModified(),a.lastModified()));
  for(File f:children)if(!f.isHidden()){if(f.isDirectory())scan(f,out);else if(f.isFile())out.add(f);}
 }
 static byte[] read(InputStream input,int limit)throws Exception {
  try(InputStream in=input;ByteArrayOutputStream b=new ByteArrayOutputStream()){
   byte[] buf=new byte[32768];int n;while((n=in.read(buf))!=-1){if(b.size()+n>limit)throw new IOException("图片或数据过大");b.write(buf,0,n);}return b.toByteArray();
  }
 }
 static byte[] digest(byte[] b)throws Exception{return MessageDigest.getInstance("SHA-256").digest(b);}
 static String hash(byte[] b)throws Exception{return String.format(Locale.ROOT,"%064X",new java.math.BigInteger(1,digest(b)));}
 static String format(byte[] b)throws Exception{
  BitmapFactory.Options o=new BitmapFactory.Options();o.inJustDecodeBounds=true;BitmapFactory.decodeByteArray(b,0,b.length,o);
  if(o.outWidth<1||o.outHeight<1||(long)o.outWidth*o.outHeight>32000000L||o.outMimeType==null||!o.outMimeType.matches("image/(jpeg|png|gif|webp)"))throw new IOException("图片格式或尺寸不支持");
  return o.outMimeType.substring(6).replace("jpeg","jpg");
 }
 static void save(Context c,String path,byte[] b,String h)throws Exception{
  String ext=format(b);
  if(path.length()>512||path.split("/").length>24)throw new IOException("目录过长");
  for(String part:path.split("/",-1))if(part.isEmpty()||part.startsWith(".")||part.contains("\\")||part.contains(":"))throw new IOException("无效路径");
  if(!path.toLowerCase(Locale.ROOT).replaceAll("\\.jpeg$",".jpg").endsWith("."+ext))path=path+"."+ext;
  File f=new File(root(c),path);File dir=f.getParentFile();
  if(!f.getCanonicalPath().startsWith(root(c).getCanonicalPath()+File.separator))throw new IOException("无效路径");
  dir.mkdirs();
  if(f.exists()){
   if(f.isFile()&&hash(read(new FileInputStream(f),MAX)).equals(h))return;
   f=new File(dir,h+"."+ext);
   if(f.exists())throw new IOException("同名文件冲突");
  }
  File tmp=File.createTempFile(".incoming","",dir);
  try{try(FileOutputStream stream=new FileOutputStream(tmp)){stream.write(b);}
   if(!tmp.renameTo(f))throw new IOException("写入失败");
  }finally{tmp.delete();}
 }
 static synchronized void add(Context c,Uri u)throws Exception{
  byte[] b=read(c.getContentResolver().openInputStream(u),MAX);
  String h=hash(b);String name=h.substring(0,12)+"."+format(b);
  try(android.database.Cursor rows=c.getContentResolver().query(u,new String[]{"_display_name"},null,null,null)){
   if(rows!=null&&rows.moveToFirst()&&rows.getString(0)!=null){
    String n=rows.getString(0).replaceAll("[\\\\/:*?\"<>|\\p{Cntrl}]","_");
    if(n.length()>0&&n.length()<100&&!n.startsWith("."))name=n;
   }
  }
  save(c,"手机导入/"+name,b,h);
 }
 final URL url;final SecretKeySpec key;
 Pocket(String address,String code)throws Exception{
  address=address.trim();code=code.replace(" ","").trim().toUpperCase(Locale.ROOT);
  if(!address.matches("(10\\.|192\\.168\\.|172\\.(1[6-9]|2[0-9]|3[01])\\.)[0-9.]+:[0-9]{1,5}")||!address.split(":")[0].matches("(\\d{1,3}\\.){3}\\d{1,3}")||!code.matches("[A-Z0-9]{16}"))throw new IOException("请检查局域网地址、端口和 16 位配对码");
  url=new URL("http://"+address+"/v1");
  if(!InetAddress.getByName(url.getHost()).isSiteLocalAddress()||url.getPort()>65535)throw new IOException("地址无效");
  key=new SecretKeySpec(digest(code.getBytes(UTF_8)),"AES");
 }
 JSONObject call(JSONObject obj)throws Exception{
  String nonce=UUID.randomUUID().toString().replace("-","");
  obj.put("nonce",nonce);
  Cipher cipher=Cipher.getInstance("AES/GCM/NoPadding");
  cipher.init(Cipher.ENCRYPT_MODE,key);
  byte[] data=cipher.doFinal(obj.toString().getBytes(UTF_8));
  HttpURLConnection con=(HttpURLConnection)url.openConnection(Proxy.NO_PROXY);
  con.setInstanceFollowRedirects(false);con.setConnectTimeout(6000);con.setReadTimeout(90000);con.setDoOutput(true);con.setRequestMethod("POST");
  con.setRequestProperty("Content-Type","application/octet-stream");con.setFixedLengthStreamingMode(data.length+12);
  try{
   try(OutputStream out=con.getOutputStream()){out.write(cipher.getIV());out.write(data);}
   if(con.getResponseCode()!=200)throw new IOException("配对失败，请检查配对码、文件格式或重新连接");
   byte[] b=read(con.getInputStream(),13*1024*1024);
   cipher.init(Cipher.DECRYPT_MODE,key,new GCMParameterSpec(128,b,0,12));
   JSONObject response=new JSONObject(new String(cipher.doFinal(b,12,b.length-12),UTF_8));
   if(!nonce.equals(response.optString("nonce"))||response.has("error"))throw new IOException("同步响应无效");
   return response;
  }finally{con.disconnect();}
 }
 static synchronized String sync(Context c,String address,String code)throws Exception{
  Pocket peer=new Pocket(address,code);
  JSONArray files=peer.call(new JSONObject().put("op","list")).getJSONArray("files");
  Map<String,File> local=new LinkedHashMap<>();
  for(File f:list(c))local.put(hash(read(new FileInputStream(f),MAX)),f);
  int down=0,up=0,skip=0;
  Set<String> known=new HashSet<>(local.keySet());
  for(int i=0;i<files.length();i++){
   JSONObject item=files.getJSONObject(i);String h=item.getString("hash");local.remove(h);
   if(known.contains(h))continue;
   byte[] b=Base64.getDecoder().decode(peer.call(new JSONObject().put("op","get").put("hash",h)).getString("data"));
   if(!hash(b).equals(h))throw new IOException("图片校验失败");
   try{save(c,item.getString("path"),b,h);known.add(h);down++;}catch(IOException e){skip++;}
  }
  for(Map.Entry<String,File> entry:local.entrySet()){
   File f=entry.getValue();String path=f.getAbsolutePath().substring(root(c).getAbsolutePath().length()+1);
   JSONObject req=new JSONObject().put("op","put").put("hash",entry.getKey()).put("path",path).put("data",Base64.getEncoder().encodeToString(read(new FileInputStream(f),MAX)));
   if(!peer.call(req).getBoolean("ok"))throw new IOException("上传失败");up++;
  }
  return "收到 "+down+" 张，发送 "+up+" 张"+(skip==0?"":"，跳过 "+skip+" 张");
 }
}
