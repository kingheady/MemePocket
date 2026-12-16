package app.memepocket.mobile;
import java.io.*;
import android.content.*;
import android.database.*;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
public class Share extends ContentProvider {
 public boolean onCreate(){return true;}
 static Uri uri(File f){return new Uri.Builder().scheme("content").authority("app.memepocket.mobile.share").appendPath(f.getAbsolutePath()).build();}
 private File file(Uri u){
  try{
   File f=new File(u.getLastPathSegment()).getCanonicalFile();
   if(f.isFile()&&f.getPath().startsWith(Pocket.root(getContext()).getCanonicalPath()+"/"))return f;
  }catch(Exception ignored){}
  throw new SecurityException();
 }
 public String getType(Uri u){String n=file(u).getName().toLowerCase(java.util.Locale.ROOT);return "image/"+(n.endsWith(".jpg")?"jpeg":n.substring(n.lastIndexOf('.')+1));}
 public ParcelFileDescriptor openFile(Uri u,String mode)throws FileNotFoundException{
  if(!"r".equals(mode))throw new SecurityException();
  return ParcelFileDescriptor.open(file(u),ParcelFileDescriptor.MODE_READ_ONLY);
 }
 public Cursor query(Uri u,String[] projection,String s,String[] args,String order){
  File f=file(u);
  MatrixCursor c=new MatrixCursor(projection==null?new String[]{OpenableColumns.DISPLAY_NAME,OpenableColumns.SIZE}:projection);
  MatrixCursor.RowBuilder row=c.newRow();
  for(String n:c.getColumnNames()){if(n.equals(OpenableColumns.SIZE))row.add(f.length());else row.add(n.equals(OpenableColumns.DISPLAY_NAME)?f.getName():null);}
  return c;
 }
 public Uri insert(Uri u,ContentValues v){throw new UnsupportedOperationException();}
 public int delete(Uri u,String s,String[] a){throw new UnsupportedOperationException();}
 public int update(Uri u,ContentValues v,String s,String[] a){throw new UnsupportedOperationException();}
}
