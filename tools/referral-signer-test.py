# 用假的 galeed 与假的管理口，逐种情形跑真的 referral-signer
import atexit,json,os,shutil,subprocess,sys,tempfile,threading,http.server
W=tempfile.mkdtemp(); atexit.register(shutil.rmtree,W,ignore_errors=True); C='0x'+'a1'*20; D1,D2='0x'+'d1'*32,'0x'+'d2'*32; T1,T2='0x'+'11'*32,'0x'+'22'*32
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
# ---- 分成声明：只发本站活动那一种，链上有的不再发，断过的照原来的起止再发
G,P='0x'+'9e'*20,'0x'+'b7'*20; import time
stub2=W+'/galeed2'; open(stub2,'w').write('''#!/usr/bin/env python3
import json,sys
W=%r; s=json.load(open(W+'/state')); a=sys.argv; open(W+'/log','a').write(json.dumps(a[1:])+chr(10))
if a[1]=='referral-list': print(json.dumps({'ok':s.get('reads',True),'declarations':s['have'],'clients':[],'unreadOn':[{'chain':c,'why':'x'} for c in s.get('unread',[])]})); sys.exit(0 if s.get('reads',True) else 1)
r=s['publish']; print(json.dumps(r)); sys.exit(0 if r['ok'] else 1)
'''%W); os.chmod(stub2,0o755)
box={'due':None,'posted':[]}
class H2(H):
    def do_GET(self):
        if self.path=='/admin/shares': return self.out(box['due'])
        self.out([])
    def do_POST(self): box['posted'].append((self.path,json.loads(self.rfile.read(int(self.headers['Content-Length']))))); self.out({'ok':True})
srv2=http.server.HTTPServer(('127.0.0.1',0),H2); threading.Thread(target=srv2.serve_forever,daemon=True).start()
def due(*l,guild=G,bps=3000,days=180): return {'guild':guild,'terms':{'bps':bps,'days':days},'declare':[{'promoter':p,'chains':list(c)} for p,c in l]}
def decl(chain,status='live',bps=3000,days=180,broker=P,frm=5,until=9999999999,split=True): return {'chain':chain,'id':'0x'+'d1'*32,'status':status,'broker':broker,'schedule':[{'bps':bps,'days':days}],'from':frm,'until':until,**({'split':{'rest':'judge'}} if split else {'payout':'0x'+'55'*20})}
def share(name,d,state,sends,posted,rc,journal=(),extra=(),term=None):
    n[0]+=1; box.update(due=d,posted=[]); json.dump(state,open(W+'/state','w')); open(W+'/log','w').close(); j=W+'/s%d'%n[0]; open(j,'w').write(''.join(json.dumps(x)+chr(10) for x in journal))
    p=subprocess.run([sys.executable,os.path.join(os.path.dirname(os.path.abspath(__file__)),'referral-signer'),'--server','http://127.0.0.1:%d'%srv2.server_port,'--token-file',W+'/tok','--galeed',stub2,'--data',W,'--as',G,'--journal',j,'--wait','0',*extra],capture_output=True,text=True)
    ran=[json.loads(x) for x in open(W+'/log')]; pub=[x for x in ran if x[0]=='referral-publish']; opt=lambda x,k: x[x.index(k)+1]
    good=p.returncode==rc and len(pub)==sends and len(box['posted'])==len(posted) and all(q[1]['promoter']==P and (w is None and q[1]['error'] is None or w is not None and w in (q[1]['error'] or '')) for q,w in zip(box['posted'],posted))
    for x in pub: good=good and (opt(x,'--broker'),opt(x,'--segment'),opt(x,'--split'),opt(x,'--as'))==(P,'3000=180','on',G) and int(opt(x,'--until'))-int(opt(x,'--from'))==180*86400 if term is None else good and (int(opt(x,'--from')),int(opt(x,'--until')))==term
    print('ok ' if good else 'BAD',name,'' if good else (p.returncode,pub,box['posted'],p.stdout,p.stderr)); return good
YES={'ok':True,'chains':[{'chain':1,'state':'landed'}],'owedOn':[]}; now=int(time.time())
A+=[
share('没有声明：发一份，180 天的期',due((P,(1,10))),{'have':[],'publish':YES},1,[None],0),
share('链上已有同样的：不发',due((P,(1,))),{'have':[decl(1)],'publish':YES},0,[],0),
share('只差一条链：照那一份的起止再发',due((P,(1,10))),{'have':[decl(1,frm=7,until=9999999998)],'publish':YES},1,[None],0,term=(7,9999999998)),
share('比例、收款方式不同或已完的不算有',due((P,(1,))),{'have':[decl(1,bps=2000),decl(1,split=False),decl(1,status='ended'),decl(1,broker='0x'+'c3'*20)],'publish':YES},1,[None],0),
share('上回断在半路：同一份再发',due((P,(1,))),{'have':[],'publish':YES},1,[None],0,journal=[{'send':'share','promoter':P,'from':11,'until':22,'at':now-60}],term=(11,22)),
share('Galeed 拒绝：原因报回',due((P,(1,))),{'have':[],'publish':{'ok':False,'reason':'covenant-names-no-venue'}},1,['covenant-names-no-venue'],1),
share('有一条链没发到：报回',due((P,(1,10))),{'have':[],'publish':{'ok':True,'chains':[],'owedOn':[10]}},1,['not on chain 10'],1),
share('链没读成：不发',due((P,(1,))),{'have':[],'unread':[1],'publish':YES},0,[],1),
share('清单没读成：不发',due((P,(1,))),{'have':[],'reads':False,'publish':YES},0,[],1),
share('服务器要别的比例：一份不发',due((P,(1,)),bps=9000),{'have':[],'publish':YES},0,[],1),
share('不是这个行会：一份不发',due((P,(1,)),guild='0x'+'11'*20),{'have':[],'publish':YES},0,[],1),
share('不成形的地址：略过',due((P+'; rm -rf',(1,))),{'have':[],'publish':YES},0,[],0),
share('一天的数到顶：停下报回',due((P,(1,))),{'have':[],'publish':YES},0,['the most this program is allowed'],1,journal=[{'send':'note','id':i,'at':now-9} for i in range(3)],extra=('--most','3')),
share('先看：只印命令',due((P,(1,))),{'have':[],'publish':YES},0,[],0,extra=('--dry-run',)),
]
sys.exit(0 if all(A) else 1)
