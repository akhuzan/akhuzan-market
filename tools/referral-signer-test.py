# 用假的 galeed 与假的管理口，逐种情形跑真的 referral-signer
import json,os,subprocess,sys,tempfile,threading,http.server
W=tempfile.mkdtemp(); C='0x'+'a1'*20; D1,D2='0x'+'d1'*32,'0x'+'d2'*32; T1,T2='0x'+'11'*32,'0x'+'22'*32
stub=W+'/galeed'; open(stub,'w').write('''#!/usr/bin/env python3
import json,sys
W=%r; s=json.load(open(W+'/state')); a=sys.argv; d=a[a.index('--declaration')+1]
open(W+'/log','a').write(a[1]+' '+d+chr(10))
if a[1]=='referral-list':
    if s.get('unread'): print(json.dumps({'ok':True,'clients':[],'unreadOn':[{'chain':10,'why':'x'}]})); sys.exit()
    print(json.dumps({'ok':True,'declarations':[],'clients':s['clients'],'unreadOn':[]})); sys.exit()
r=s['add']; s['clients']=s.get('after',s['clients']); json.dump(s,open(W+'/state','w')); print(json.dumps(r)); sys.exit(0 if r['ok'] else 1)
'''%W); os.chmod(stub,0o755)
rows=[]
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self,*a): pass
    def out(self,v): b=json.dumps(v).encode(); self.send_response(200); self.send_header('Content-Length',str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self): self.out(rows)
    def do_POST(self):
        v=json.loads(self.rfile.read(int(self.headers['Content-Length']))); r=next(x for x in rows if x['id']==int(self.path.split('/')[-1])); r['got']=v; r['status']='failed' if 'error' in v else 'done'; self.out({})
srv=http.server.HTTPServer(('127.0.0.1',0),H); threading.Thread(target=srv.serve_forever,daemon=True).start()
open(W+'/tok','w').write('t'); n=[0]
def cell(ch,tx): return {'chain':ch,'id':tx and '0x'+'e0'*32,'tx':tx}
def client(*cells,status='live'): return {'client':C,'chain':cells[0]['chain'],'id':cells[0]['id'],'tx':cells[0]['tx'],'status':status,'chains':list(cells)}
def go(name,state,want,rc,chains=((1,D1),(10,D2)),sends=None):
    global rows; n[0]+=1; rows[:]=[{'id':i+1,'chain':c,'bps':100,'client':C,'declaration':d,'status':'queued'} for i,(c,d) in enumerate(chains)]
    json.dump(state,open(W+'/state','w')); open(W+'/log','w').close()
    p=subprocess.run([sys.executable,os.path.join(os.path.dirname(os.path.abspath(__file__)),'referral-signer'),'--server','http://127.0.0.1:%d'%srv.server_port,'--token-file',W+'/tok','--galeed',stub,'--data',W,'--journal',W+'/j%d'%n[0]],capture_output=True,text=True)
    got=[r.get('got') for r in rows]; s=open(W+'/log').read().count('referral-client-add')
    good=p.returncode==rc and all((w is None and g is None) or (w is not None and g is not None and all(k in g and (x is True or x in str(g[k])) for k,x in w.items())) for w,g in zip(want,got)) and (sends is None or s==sends)
    print('ok ' if good else 'BAD',name,'' if good else (p.returncode,got,s,p.stdout,p.stderr)); return good
A=[
go('两条链一次发到，各记各的交易',{'clients':[],'add':{'ok':True,'txHash':T1,'chains':[{'chain':1,'state':'landed'},{'chain':10,'state':'landed'}],'owedOn':[]},'after':[client(cell(1,T1),cell(10,T2))]},[{'tx':T1},{'tx':T2}],0,sends=1),
go('链上早已有，不再发',{'clients':[client(cell(1,T1),cell(10,T2))],'add':{'ok':False}},[{'tx':T1},{'tx':T2}],0,sends=0),
go('只有一条链：用答复里的交易',{'clients':[],'add':{'ok':True,'txHash':T1}},[{'tx':T1}],0,chains=((1,D1),),sends=1),
go('一条没发到：那条记失败',{'clients':[],'add':{'ok':True,'txHash':T1,'chains':[{'chain':1,'state':'landed'},{'chain':10,'state':'owed'}],'owedOn':[10]},'after':[client(cell(1,T1),cell(10,None))]},[{'tx':T1},{'error':'chain-align'}],1),
go('读不成：不发、留在队列',{'clients':[],'unread':True,'add':{'ok':True,'txHash':T1}},[None],1,chains=((10,D1),),sends=0),
go('Galeed 拒绝：记下原因',{'clients':[],'add':{'ok':False,'reason':'referral-expired'}},[{'error':'referral-expired'}],1,chains=((1,D1),)),
go('没站住的注记不算数',{'clients':[client(cell(1,T2),status='not-standing')],'add':{'ok':True,'txHash':T1}},[{'tx':T1}],0,chains=((1,D1),),sends=1),
go('链上有而没给交易',{'clients':[client({'chain':1,'id':'0x'+'e0'*32,'tx':None})],'add':{'ok':False}},[{'covered':True}],0,chains=((1,D1),),sends=0),
]
sys.exit(0 if all(A) else 1)
