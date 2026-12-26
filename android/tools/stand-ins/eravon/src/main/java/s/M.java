package s;
public class M extends android.app.Activity {
  void got(android.content.Intent i) { android.widget.TextView t = new android.widget.TextView(this); t.setTextSize(20); t.setPadding(60, 300, 60, 60); t.setText("eravon stub\n\n" + i.getDataString()); setContentView(t); android.util.Log.i("STUB", "LINK " + i.getDataString()); }
  public void onCreate(android.os.Bundle b) { super.onCreate(b); got(getIntent()); }
  public void onNewIntent(android.content.Intent i) { super.onNewIntent(i); got(i); }
}
