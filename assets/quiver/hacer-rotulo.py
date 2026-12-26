"""Rótulo de LuckyGamingHub con la letra del logo de Quiver: letras propias, trazo por trazo."""
import sys; sys.path.insert(0,'F:/Compilacion/py')
import math
from PIL import Image,ImageDraw,ImageChops,ImageFilter
Z=4
class C:
    def __init__(s,w,h): s.i=Image.new('RGBA',(w*Z,h*Z)); s.w,s.h=w,h
    def poly(s,p,c): ImageDraw.Draw(s.i).polygon([(x*Z,y*Z) for x,y in p],fill=c)
def curva(p,n=14):
    q=[p[0]]+list(p)+[p[-1]]; r=[]
    for a,b,c,d in zip(q,q[1:],q[2:],q[3:]):
        for k in range(n):
            t=k/n; r.append(tuple(.5*(2*b[j]+(c[j]-a[j])*t+(2*a[j]-5*b[j]+4*c[j]-d[j])*t*t+(3*b[j]-a[j]-3*c[j]+d[j])*t**3) for j in range(len(b))))
    return r+[tuple(p[-1])]
def trazo(p,suave=True,e0=.25,e1=-.25,dx=0,dy=0,esc=1.0):
    q=curva(p) if suave else p; I=[];D=[]
    for i,(x,y,w) in enumerate(q):
        a=q[max(i-1,0)];b=q[min(i+1,len(q)-1)]; l=math.hypot(b[0]-a[0],b[1]-a[1]) or 1
        tx,ty=(b[0]-a[0])/l,(b[1]-a[1])/l; w=w*esc/2
        c=e0 if i==0 else e1 if i==len(q)-1 else 0   # punta cortada en diagonal
        I.append((x-ty*w+tx*w*c*2+dx,y+tx*w+ty*w*c*2+dy)); D.append((x+ty*w-tx*w*c*2+dx,y-tx*w-ty*w*c*2+dy))
    return I+D[::-1]
def letra(c,p,borde,base,luz=None,tramo=(.1,.6),**k):
    q=curva(p) if k.pop('suave',True) else p
    c.poly(trazo(q,False,**k),borde); c.poly(trazo(q,False,dx=2.5,dy=1,esc=.78,**k),base)
    if luz and len(q)>4:
        a,b=[int(len(q)*t) for t in tramo]; c.poly(trazo(q[a:b],False,e0=.5,e1=.5,dx=3.5,dy=1,esc=.55),luz)
def liana(c,p,col,w=3): 
    q=curva([(x,y,w) for x,y in p]); c.poly(trazo(q,False,e0=0,e1=0),col)
def hoja(c,x,y,ang,l,col,nervio=None):
    f=lambda u,v:(x+u*math.cos(ang)-v*math.sin(ang),y+u*math.sin(ang)+v*math.cos(ang))
    P=[(0,0),(l*.25,-l*.24),(l*.55,-l*.27),(l,0),(l*.6,l*.22),(l*.25,l*.2)]
    c.poly([f(u,v) for u,v in P],col)
    if nervio:
        c.poly(trazo([(*f(l*.08,0),1.8),(*f(l*.85,0),1.2)],False,0,0),nervio)
        for t in(.3,.5): c.poly(trazo([(*f(l*t,0),1.4),(*f(l*(t+.17),-l*.15),1)],False,0,0),nervio); c.poly(trazo([(*f(l*t,0),1.4),(*f(l*(t+.17),l*.12),1)],False,0,0),nervio)
H=lambda s:tuple(int(s[i:i+2],16) for i in(0,2,4))+(255,)
V='7f9b72'
def A():
    c=C(175,250)
    letra(c,[(92,26,30),(62,110,25),(24,226,34)],H('7fa0a0'),H('31515a'),H('45707a'))
    letra(c,[(84,24,26),(118,112,27),(148,228,38)],H(V),H('31515a'),H('45707a'),(.35,.8))
    letra(c,[(46,158,22),(88,152,18),(126,162,22)],H(V),H('3b636a'))
    liana(c,[(46,96),(62,64),(96,74),(112,42),(94,20),(74,34),(84,60),(118,82),(134,66)],H('8fae7c'))
    hoja(c,134,67,-.7,26,H('a3b877'));hoja(c,48,92,2.5,27,H('a3b877'));hoja(c,80,34,-2.5,25,H('93ab68'))
    return c
def K():
    c=C(165,250)
    letra(c,[(44,24,30),(36,120,27),(44,226,33)],H('3a8e52'),H('5fba62'),H('a9e486'),(.5,.97))
    letra(c,[(140,34,36),(92,92,24),(52,130,20)],H('5fae5e'),H('97d17c'))
    letra(c,[(62,118,20),(98,164,28),(140,222,38)],H('3a8e52'),H('7cc76d'),H('a9e486'),(.4,.9))
    hoja(c,46,126,-.35,48,H('4fae5a'),H('1f5e38')); hoja(c,40,46,-2.5,32,H('6cc070')); hoja(c,36,196,2.9,30,H('b5ea92'))
    return c
def Y():
    c=C(140,200)
    letra(c,[(26,36,38),(52,82,26),(68,116,14)],H('cf9a58'),H('dcae6c'))
    letra(c,[(120,28,32),(88,98,28),(60,182,32)],H('d3cd86'),H('e3dc9c'))
    for y in(58,92,128): x=120-(y-28)*.39; liana(c,[(x-19,y+10),(x-6,y-9),(x+15,y-2),(x+15,y+12)],H('93b488'),2.8)
    hoja(c,104,120,.4,26,H('8fae7c')); hoja(c,68,166,.9,27,H('8fae7c'))
    return c

OSC=('7fa0a0','31515a','45707a'); VER=('5f8f58','87a663','9db873'); CLA=('6d9363','9cb888','b0c79a'); VIV=('3a8e52','5fba62','a9e486'); MUS=('4e7454','5f8463','7fa27c')
def L_():
    c=C(140,250)
    letra(c,[(46,24,32),(40,120,28),(38,214,32)],*map(H,OSC),(.3,.8)); letra(c,[(28,214,30),(78,212,26),(128,200,34)],H('7fa0a0'),H('3b636a'),H('4d7a82'))
    liana(c,[(26,70),(50,54),(66,74),(44,96),(24,112),(50,132),(66,118)],H('8fae7c')); hoja(c,66,74,-.5,28,H('a3b877')); hoja(c,26,70,2.6,26,H('93ab68')); hoja(c,66,118,.2,26,H('a3b877')); return c
def U_(col,h=1):
    c=C(150,200); letra(c,[(26,28,32),(32,96,27),(54,156,27),(84,160,26),(108,104,26),(120,24,32)],*map(H,col),(.08,.4))
    if h: hoja(c,34,70,-2.7,24,H('b7cc7e')); liana(c,[(104,60),(122,72),(108,92),(98,80),(120,58)],H('c0d99c'),2.6); hoja(c,122,56,-.6,24,H('b7cc7e'))
    return c
def C_():
    c=C(140,200); letra(c,[(122,52,34),(92,26,26),(52,40,26),(28,96,27),(46,150,28),(86,166,27),(124,140,34)],*map(H,CLA),(.2,.6)); liana(c,[(24,120),(46,106),(62,124),(44,142),(24,140)],H('cfe5bb'),2.6); hoja(c,62,124,.1,24,H('cfe5bb')); return c
def G_(col):
    c=C(155,200); letra(c,[(126,48,34),(94,24,26),(52,38,26),(28,96,27),(46,152,28),(88,168,27),(122,146,26),(126,104,26)],*map(H,col),(.2,.6)); letra(c,[(78,108,22),(104,104,22),(140,102,30)],H(col[0]),H(col[1]),H(col[2]))
    hoja(c,60,38,-2.4,26,H('a3b877')); hoja(c,122,140,.5,28,H('8fae7c')); return c
def M_():
    c=C(200,200); letra(c,[(40,28,30),(32,100,26),(22,172,32)],*map(H,VIV),(.4,.9)); letra(c,[(40,26,28),(74,82,24),(98,128,24)],H('5fae5e'),H('97d17c')); letra(c,[(160,26,28),(124,82,24),(98,128,24)],H('5fae5e'),H('7cc76d')); letra(c,[(160,28,30),(168,100,26),(178,172,32)],*map(H,VIV),(.4,.9))
    hoja(c,34,96,-.4,40,H('4fae5a'),H('1f5e38')); hoja(c,164,60,-.6,28,H('b5ea92')); return c
def I_():
    c=C(70,200); letra(c,[(38,30,34),(32,100,28),(36,172,34)],H('cf9a58'),H('dcae6c'),H('ecc88c'),(.3,.8)); liana(c,[(18,84),(48,72),(50,94),(20,108),(48,120)],H('93b488'),2.8); hoja(c,48,120,.5,24,H('8fae7c')); return c
def N_():
    c=C(165,200); letra(c,[(34,174,32),(32,100,26),(38,28,30)],H('d3cd86'),H('e3dc9c')); letra(c,[(38,28,28),(82,100,26),(130,172,30)],H('cf9a58'),H('dcae6c')); letra(c,[(128,174,30),(130,100,26),(138,26,34)],H('d3cd86'),H('e3dc9c'))
    hoja(c,132,86,.2,27,H('8fae7c')); hoja(c,34,120,2.7,24,H('8fae7c')); return c
def H_():
    c=C(165,250); letra(c,[(38,26,34),(34,120,28),(30,222,34)],*map(H,OSC),(.3,.8)); letra(c,[(132,26,34),(130,120,28),(136,222,34)],*map(H,OSC),(.3,.8)); letra(c,[(40,126,24),(84,118,20),(128,124,24)],H(V),H('3b636a'))
    liana(c,[(20,60),(44,44),(58,64),(36,84),(22,76)],H('8fae7c')); hoja(c,58,64,-.3,26,H('a3b877')); hoja(c,126,80,-.7,28,H('a3b877')); return c
def B_():
    c=C(140,200); letra(c,[(36,28,32),(32,100,27),(34,170,32)],*map(H,MUS),(.3,.8)); letra(c,[(36,32,24),(92,30,26),(104,64,25),(56,92,22)],H('4e7454'),H('6f9870')); letra(c,[(52,92,22),(112,104,27),(112,152,27),(38,168,24)],H('4e7454'),H('7fa67c'))
    hoja(c,104,58,-.5,24,H('a9d18b')); hoja(c,36,60,2.8,22,H('a9d18b')); return c
def lista(c,g=0):
    i=c.i.resize((c.w,c.h),Image.LANCZOS).rotate(g,Image.BICUBIC,expand=True); return i.crop(i.getchannel('A').getbbox())
def linea(L,g,ancho,n,sep=6):
    W=sum(i.width for i,_ in L)+sep*len(L)+30; s=Image.new('RGBA',(W,280)); x=10
    for i,dy in L: s.alpha_composite(i,(x,255-i.height+dy)); x+=i.width+sep
    s=s.crop(s.getchannel('A').getbbox()); s.thumbnail((ancho,700),Image.LANCZOS); s.save(g+n,optimize=True); return s
if __name__=='__main__':
    import os; D=os.path.dirname(os.path.abspath(__file__))+'/'
    a=linea([(lista(L_()),0),(lista(U_(VER),3),0),(lista(C_(),-3),2),(lista(K()),6),(lista(Y(),-2),4)],D,520,'rotulo.png')
    b=linea([(lista(G_(OSC),-2),0),(lista(A().i and A()).resize((130,190)),0),(lista(M_()),2),(lista(I_()),0),(lista(N_(),2),0),(lista(G_(VER),3),0),(lista(H_()),4),(lista(U_(CLA),-3),0),(lista(B_()),0)],D,700,'titulo.png')
    h=Image.new('RGBA',(740,460),(31,44,36,255)); h.alpha_composite(a,(100,10)); h.alpha_composite(b,(20,280)); h.save('F:/Compilacion/LuckyGamingHub/arte/hoja2.png'); print(a.size,b.size)
