"""Tema del serval, logo de la app y cuadros de la carrera del inicio. Dibujos propios."""
import sys,math,random,os
from concurrent.futures import ThreadPoolExecutor
import importlib.util as H
e=H.spec_from_file_location('animales',os.path.join(os.path.dirname(os.path.abspath(__file__)),'hacer-animales.py')); a=H.module_from_spec(e); e.loader.exec_module(a)
g,render,A,D,Image=a.g,a.render,a.A,a.D,a.Image
Pelo,COMUN,cola,curva,banda,pintas,recorte,camino,cerrada=a.Pelo,a.COMUN,a.cola,a.curva,a.banda,a.pintas,a.recorte,a.camino,a.cerrada
# El de la entrada y el logo lleva verde en las orejas, los ojos y la punta de la cola. Los del tema son servales comunes.
LUCKY=Pelo(banda=True,p='#fdb67c',luz='#ffcf9f',s='#e98f58',l='#cf7a48',l2='#b9663a',t='#3b1c11',t2='#c56a3c',w='#fbf5ea',w2='#dccdbd',nariz='#6e3a22',ojo='#8fdc34',ojo2='#3f8f24',oreja='#fbf5ea',oreja2='#d8cec2',pelo='#9be03a',pelo2='#5fae2c',punta='#9be03a')
# ---------- De perfil, corriendo ----------
def rot(p,o,a): c,s=math.cos(a),math.sin(a); return o[0]+(p[0]-o[0])*c-(p[1]-o[1])*s,o[1]+(p[0]-o[0])*s+(p[1]-o[1])*c
rumbo=lambda a,b:math.atan2(b[1]-a[1],b[0]-a[0])
def medida(j,atras):
    """Eje y grosor de una pata: muslo lleno, corvejón marcado y caña fina; adelante, brazo que se afina parejo."""
    (x,y),(kx,ky),(ax,ay),(tx,ty)=j; an=math.degrees(rumbo(j[2],j[3])); alto=min(1,max(0,-ty-1.5)/9)
    giro=(an-30)*alto; r=math.radians(giro); px,py=tx-8*math.cos(r)+4*math.sin(r),ty-8*math.sin(r)-4*math.cos(r); m=lambda a,b,q:a+(b-a)*q
    e=[(x-1,y-10,7),(x-1,y+4,18),(m(x,kx,.55),m(y,ky,.55)+3,16),(m(x,kx,.95)-2.500,ky+2,12),(m(kx,ax,.35)-1,m(ky,ay,.35),8.3),(m(kx,ax,.7),m(ky,ay,.7),5.6),(ax,ay,5),(m(ax,px,.5),m(ay,py,.5),4.4),(px,py,4.6)] if atras else [(x-5,y-18,3),(x-5,y-9,9.5),(x-3,y+2,11.5),(kx,ky,8.8),(m(kx,ax,.4),m(ky,ay,.4),6.8),(m(kx,ax,.8),m(ky,ay,.8),5.3),(ax,ay,5.2),(m(ax,px,.5),m(ay,py,.5),4.6),(px,py,4.8)]
    return e,(px,py,giro)
def motas(j):
    # Franjas cruzadas arriba, manchas abajo, siempre pegadas al hueso.
    k,d=j[1],j[2]; g1,g2=math.degrees(rumbo(j[0],k)),math.degrees(rumbo(k,d)); m=[]
    en=lambda q,w:(k[0]+(d[0]-k[0])*q-math.sin(math.radians(g2))*w,k[1]+(d[1]-k[1])*q+math.cos(math.radians(g2))*w)
    for q,w,l,a,r in((.1,-4,5,2,62),(.16,5,3.6,1.8,70),(.36,2.500,4,1.8,68),(.4,-4,2.4,1.5,40),(.58,-.8,2.8,1.6,30),(.74,1.7,1.9,1.2,0),(.86,-1.200,1.8,1.1,0)): m.append((*en(q,w),l,a,g2+r))
    return m
def lomo(e):
    """Sombra del lado de atrás de la pata: nace en punta bajo la cadera y sigue la curva del hueso."""
    r=[]
    for i,(x,y,w) in enumerate(e):
        a=rumbo(e[max(0,i-1)][:2],e[min(len(e)-1,i+1)][:2]); q=max(0,min(1,(i-1.6)/2.6)); r.append((x-math.sin(a)*w*(1.75-.7*q),y+math.cos(a)*w*(1.75-.7*q),w*.8*(.04+.96*q)))
    return r
def pata(c,j,cerca,atras):
    e,(px,py,giro)=medida(j,atras); e=e if cerca else e[1:]; f=banda(e,8); col,b,som=(c.p,c.w,c.s) if cerca else (c.l,c.w2,c.l2)
    lugar=f'transform="translate({px:.1f} {py:.1f}) rotate({giro:.0f})"'; zapato='M-4.800 -4Q0 -6 5 -4.400Q10.500 -2.400 11 1.600Q11 4 8 4H-3Q-6 3.200 -4.800 -4Z'
    m=motas(j)
    sombra=f'<path fill="{som}" d="{banda(lomo(e),8)}"/>'
    return f'<path fill="{col}" d="{f}"/>'+recorte(f,sombra+pintas(m,c.t)+f'<circle cx="{px:.1f}" cy="{py:.1f}" r="7.500" fill="{b}"/>')+f'<path fill="{b}" {lugar} d="{zapato}"/><path fill="none" stroke="{som}" stroke-width="1" stroke-linecap="round" {lugar} d="M4.800 -.2Q6.500 1.600 5.900 3.700M8 -.4Q9.500 1.200 9 3.300"/>'
# Caminata de un felino, medida sobre un estudio de 12 dibujos con las articulaciones marcadas.
# Cada pata repite el mismo recorrido desde que apoya; unidades del dibujo, piso en 275.
TRAS=[((184,78),(205,136),(194,229),(240,273)),((184,81),(199,138),(173,229),(215,272)),((180,79),(189,140),(149,226),(190,272)),((171,70),(170,132),(131,219),(163,272)),((162,69),(160,130),(112,215),(133,272)),((160,72),(148,131),(94,212),(104,271)),((157,81),(139,140),(75,208),(78,270)),((158,92),(133,149),(61,203),(50,264)),((163,87),(149,145),(66,178),(30,243)),((171,71),(171,132),(91,173),(75,240)),((175,69),(186,130),(118,183),(138,255)),((183,72),(198,132),(150,205),(202,256))]
DEL=[((395,137),(402,171),(444,229),(478,270)),((385,137),(387,174),(420,237),(450,272)),((375,136),(373,171),(400,237),(424,272)),((370,132),(363,166),(377,234),(398,272)),((360,127),(350,160),(352,228),(371,272)),((350,125),(333,157),(329,227),(343,272)),((340,128),(321,157),(306,227),(314,272)),((328,134),(304,161),(281,228),(286,271)),((328,143),(307,169),(269,229),(260,270)),((340,147),(313,164),(296,234),(254,253)),((362,146),(327,166),(362,227),(346,268)),((380,142),(375,178),(434,219),(456,262))]
PELVIS=[(160,101),(160,95),(160,91),(165,98),(167,104),(165,108)]*2
PECHO=[(340,108),(341,112),(341,118),(340,118),(338,116),(337,111)]*2
CRANEO=[(454,96),(452,98),(452,105),(452,109),(446,106),(443,102)]*2
def en(l,f,dx=0):
    # Entre dibujos, curva suave y cíclica.
    k=math.floor(f); u=f-k; a=[l[(k+i)%12] for i in(-1,0,1,2)]
    h=lambda p:.5*(2*p[1]+(p[2]-p[0])*u+(2*p[0]-5*p[1]+4*p[2]-p[3])*u*u+(3*p[1]-p[0]-3*p[2]+p[3])*u**3)
    mio=lambda q:((h([w[0] for w in q])-250)*.5+dx,min(0,(h([w[1] for w in q])-273)*.5))
    return mio(a) if not isinstance(a[0][0],tuple) else [mio([w[i] for w in a]) for i in range(4)]
# El cuerpo de un serval es casi tan largo como alto: las patas van más juntas que en el estudio.
def paso(f):
    q=en(CRANEO,f); return dict(pelvis=en(PELVIS,f,7),pecho=en(PECHO,f,-7),cabeza=(q[0]-101,q[1]+86),td=en(TRAS,f-10,7),tl=en(TRAS,f-4,7),dd=en(DEL,f-1,-7),dl=en(DEL,f-7,-7),cola=f/12*2*math.pi)
REPOSO=dict(pelvis=(-38,-88),pecho=(38,-81),cabeza=(0,0),td=[(-35,-98),(-30,-68),(-55,-32),(-38,0)],tl=[(-29,-98),(-20,-68),(-38,-32),(-20,0)],dd=[(48,-68),(41,-54),(40,-22),(51,0)],dl=[(42,-68),(34,-54),(30,-22),(41,0)],cola=1)
def tronco(o):
    (hx,hy),(sx,sy)=o['pelvis'],o['pecho']; mx,my=(hx+sx)/2,(hy+sy)/2; qx,qy=sx+30+o['cabeza'][0]*.6,sy-49+o['cabeza'][1]*.6
    cruz=-1.6*max(0,1-abs(o['dd'][3][0]-sx)/40)
    arriba=[(hx-19,hy+1),(hx-19.500,hy-8),(hx-13,hy-18),(hx+1,hy-22.500),(hx+18,hy-21.500),(mx+4,my-20.500),(sx-15,sy-23),(sx-3,sy-28+cruz),(sx+4,sy-35),(qx-19,qy+2)]
    frente=[(qx-6,qy-6),(qx+9,qy+8),(qx+4,qy+18),(sx+29.500,sy-15),(sx+29,sy),(sx+24,sy+13),(sx+12,sy+24),(sx-6,sy+27.500)]
    return arriba,frente,arriba+frente+[(mx+6,my+27),(mx-10,my+23.500),(hx+20,hy+19),(hx+6,hy+19),(hx-6,hy+14),(hx-14,hy+8)],(qx,qy)
def manchado():
    """Manchas parejas sobre el tronco en reposo, sin grillas: cada una guarda su lugar para moverse con la piel."""
    r=random.Random(11); a,fr,q,_=tronco(REPOSO); bor=curva(q[-2:]+q+q[:3],8)[16:16+8*len(q)]; l=[]
    def dentro(x,y):
        d=False
        for (x1,y1),(x2,y2) in zip(bor,bor[1:]+bor[:1]):
            if (y1>y)!=(y2>y) and x<(x2-x1)*(y-y1)/(y2-y1)+x1: d=not d
        return d or ((x+38)/22)**2+((y+72)/20)**2<1 or ((x-42)/14)**2+((y+68)/16)**2<1
    for _ in range(9000):
        x,y=r.uniform(-62,70),r.uniform(-128,-50)
        if not dentro(x,y) or x>52 and y<-104 or x<-16 and y>-71 or x>26 and y>-62: continue
        # Más chicas y juntas en el hombro y el cuello, como en las referencias.
        chico=x>30; dx,dy=(5.9,5.3) if chico else (7.6,6)
        if all(((x-u)/dx)**2+((y-v)/dy)**2>1.55 for u,v,*_ in l):
            l.append((x,y,(2.5 if chico else 3.7)+r.uniform(-.5,.8),(1.7 if chico else 2.35)+r.uniform(-.3,.4),(-58 if x>40 and y<-84 else -12 if y<-80 else -40 if x<-18 else -8)+r.uniform(-14,14)))
    return l
PIEL=manchado()
def piel(o):
    sua=lambda t:max(0,min(1,t))**2*(3-2*max(0,min(1,t))); R=REPOSO; r=[]
    dv=rumbo(o['pelvis'],o['pecho'])-rumbo(R['pelvis'],R['pecho'])
    for x,y,a,b,g_ in PIEL:
        t=sua((x+30)/60); base=[]
        for n,w in(('pelvis',1-t),('pecho',t)): u=rot((x,y),R[n],dv); base.append((u[0]+o[n][0]-R[n][0],u[1]+o[n][1]-R[n][1],w))
        X,Y=sum(u*w for u,_,w in base),sum(v*w for _,v,w in base); G=g_+math.degrees(dv)
        # El muslo y el brazo arrastran la piel de a poco hacia abajo.
        for n,cx,an,y0 in(('td',-36,26,-96),('dd',42,17,-88)):
            w=sua(1-abs(x-cx)/an)*sua((y-y0)/26); da=rumbo(o[n][0],o[n][1])-rumbo(R[n][0],R[n][1]); u=rot((x,y),R[n][0],da)
            X+=(u[0]+o[n][0][0]-R[n][0][0]-X)*w; Y+=(u[1]+o[n][0][1]-R[n][0][1]-Y)*w; G+=math.degrees(da)*w
        r.append((X,Y,a,b,G))
    return r
def caminante(o,c=None):
    c=c or LUCKY; (hx,hy),(sx,sy)=o['pelvis'],o['pecho']; mx,my=(hx+sx)/2,(hy+sy)/2; arriba,frente,q,(qx,qy)=tronco(o); f=cerrada(q)
    k=math.sin(o['cola']); w=math.sin(o['cola']-1.1)
    rabo=cola(c,[(hx-12,hy-10),(hx-24,hy-4),(hx-33-1.500*k,hy+14),(hx-40-3*k,hy+31),(hx-53-4*w,hy+37-2*w),(hx-63-4*w,hy+30-4*w)],6)
    clara=camino(curva([(qx+12,qy+8),(sx+20,sy-22),(sx+15,sy-4),(sx+14,sy+8),(sx+4,sy+17),(mx+8,my+19.500),(mx-6,my+17),(hx+16,hy+16)],8))+f'L{hx+10:.1f} {sy+50:.1f}H{sx+60:.1f}V{qy:.1f}Z'
    oscuro=camino(curva([(hx+12,hy+13),(hx+22,hy+13),(mx-6,my+11),(sx-14,sy+12),(sx+8,sy+12),(sx+18,sy+2)],8))+f'V{sy+50:.1f}H{hx+12:.1f}Z'
    den=f'<path fill="{c.luz}" d="{camino(curva([(hx-26,hy-6),(hx-8,hy-14),(hx+16,hy-16),(mx+4,my-15),(sx-12,sy-17),(sx,sy-24),(qx-14,qy+4)],8))}V{qy-40:.1f}H{hx-40:.1f}Z"/><path fill="{c.s}" d="{oscuro}"/><path fill="{c.w}" d="{clara}"/>'
    # Las patas de este lado comparten la piel con el tronco: el borde de arriba no se nota.
    et,_=medida(o['td'],True); ed,_=medida(o['dd'],False); (ux,uy),(vx,vy)=o['td'][0],o['dd'][0]
    gm=rumbo(*o['td'][:2])-rumbo(*REPOSO['td'][:2])
    union=cerrada([rot((ux+x,uy+y),(ux,uy),gm*.8) for x,y in((-16,6),(-13,-7),(2,-11),(17,-3),(20,12),(13,24),(-3,27),(-14,20))])
    hombro=cerrada([(vx-20,vy-6),(vx-15,vy-24),(vx-4,vy-33),(vx+5,vy-22),(vx+9,vy-6),(vx+6,vy+8),(vx-6,vy+11),(vx-17,vy+5)])
    manto=pintas([m for m in piel(o) if not(m[0]>sx+19 and m[1]>sy-26 or m[1]>my+15 and hx+22<m[0]<sx+3)],c.t)
    pliegue=f'<path fill="{c.s}" d="{camino(curva([(ux+14,uy-9),(ux+23,uy+6),(ux+17,uy+24)],8))}L{ux+4:.1f} {uy+22:.1f}Z"/><path fill="{c.s}" d="{camino(curva([(vx-13,vy-25),(vx-22,vy-8),(vx-17,vy+4)],8))}L{vx-4:.1f} {vy-4:.1f}Z"/>'
    pecho=''.join(f'<path fill="{c.t}" d="M{sx+a:.1f} {sy+b:.1f}q5 {k1} 11 {k1-3}q-5 {k1+2.600} -12 {k1-.4}Z"/>' for a,b,k1 in((21,-19,2),(18,-6,3)))
    return pata(c,o['dl'],False,False)+pata(c,o['tl'],False,True)+rabo+f'<path fill="{c.p}" d="{f}"/>'+recorte(f,den+pliegue+pecho)+pata(c,o['td'],True,True)+pata(c,o['dd'],True,False)+f'<path fill="{c.p}" d="{union}"/>'+recorte(f,f'<path fill="{c.p}" d="{hombro}"/>')+''.join(recorte(z,manto) for z in(f,banda(et[:6],8),banda(ed[:5],8)))+g(qx,qy,1,perfil(c),1.5*math.sin(2*o['cola']))
def despeja():
    """Saca las manchas que en algún paso chocarían con otra o con las de la pata: así ninguna se amontona ni parpadea."""
    global PIEL
    fuera=set(); r=lambda m:(m[2]+m[3])/2
    for k in range(48):
        o=paso(k/4); l=piel(o); q=motas(o['td'])+motas(o['dd'])
        for i,m in enumerate(l):
            if i in fuera: continue
            if any(math.dist(m[:2],n[:2])<(r(m)+r(n))*1.12 for n in q) or any(h not in fuera and math.dist(m[:2],l[h][:2])<(r(m)+r(l[h]))*1.02 for h in range(i)): fuera.add(i)
    PIEL=[m for i,m in enumerate(PIEL) if i not in fuera]
    # Rellena los huecos del muslo y del hombro con manchas que quedan libres en los 48 pasos.
    az=random.Random(5); nuevas=[(az.uniform(-58,-14),az.uniform(-104,-64),3.3,2.1,-38+az.uniform(-14,14)) for _ in range(260)]+[(az.uniform(28,54),az.uniform(-98,-58),2.6,1.7,-20+az.uniform(-25,25)) for _ in range(200)]
    viejas=PIEL; pasos=[paso(k/4) for k in range(48)]; fijas=[piel(o)+motas(o['td'])+motas(o['dd']) for o in pasos]; PIEL=nuevas; mov=[piel(o) for o in pasos]; ok=[]
    for i in range(len(nuevas)):
        if all(math.dist(mov[k][i][:2],n[:2])>(r(mov[k][i])+r(n))*1.12 for k in range(48) for n in fijas[k]+[mov[k][h] for h in ok]): ok.append(i)
    PIEL=viejas+[nuevas[i] for i in ok]
def perfil(c):
    # Origen: centro del cráneo. Frente alta, hocico corto y mejilla llena; la nuca queda abierta para unirse al cuello.
    f=cerrada([(-17,5),(-17,-7),(-11,-15),(0,-18.500),(10,-16.500),(16.500,-10),(20.500,-4.500),(25,-1),(26.200,2.500),(24.500,6),(24.800,9),(21,12.500),(14,13.500),(8,16.500),(-2,19),(-12,16)])
    tinta=c.t if c is LUCKY else c.p; punta='' if c is LUCKY else f'<path fill="{c.t}" d="M-40 -60H30V-42Q0 -36 -40 -40Z"/>'
    lejos=cerrada([(4,-12),(3,-24),(8,-36),(16,-44),(20,-45),(21.500,-40),(20.500,-28),(15,-14),(9,-9)]); cerca=cerrada([(-16,-6),(-21,-18),(-22.500,-32),(-19,-44),(-14.500,-47.500),(-10,-45),(-2,-35),(3,-23),(3.500,-13),(-5,-8)])
    d1=cerrada([(7,-13),(7,-25),(11,-35),(17.500,-41),(18.500,-30),(14,-15)]); d2=cerrada([(-12.500,-9),(-17.500,-20),(-18.500,-32),(-15.500,-42),(-9,-37),(-2.500,-27),(-.5,-14)])
    o1=f'<path fill="{tinta}" d="{lejos}"/>'+recorte(lejos,punta)+f'<path fill="{c.oreja2}" d="{d1}"/>'+recorte(d1,f'<path fill="{c.pelo2}" d="M4 -8L8 -25L11 -19L14 -28L15 -8Z"/>')
    o2=f'<path fill="{tinta}" d="{cerca}"/>'+recorte(cerca,punta)+f'<path fill="{c.oreja}" d="{d2}"/>'+recorte(d2,f'<path fill="{c.oreja2}" d="M-22 -8L-20 -44L-13 -44C-15 -32 -12 -20 -6 -8Z"/><path fill="{c.pelo}" d="M-16 -4L-16 -23L-12.500 -18L-11 -31L-7.500 -20L-4 -26L-2 -4Z"/>')
    den=f'<path fill="{c.luz}" d="M-20 -30H12L22 -6L10 -9L-4 -11L-20 -6Z"/><path fill="{c.s}" d="M-20 9Q-6 15 4 10Q10 6 12 8L10 24H-20Z"/><path fill="{c.w}" d="M18.500 -2.500C23 -4.500 30 -3 30 3V18H2C8 16 11 12 13.500 8C15.500 5 16 1 18.500 -2.500Z"/><path fill="{c.w}" d="M3 -10.500Q10 -15.500 15.500 -8.500L12 -5L5 -6Z"/><path fill="{c.w}" d="M2 -.5Q8 4.500 14 .5L13 5Q6 7 0 3Z"/><g fill="none" stroke="{c.t}" stroke-linecap="round"><path stroke-width="1.900" d="M15.800 -2.500Q14.800 2.500 17.600 6.800"/><path stroke-width="1.800" d="M3 -3.500Q-4 -2.500 -10 2.500M3.500 6Q-2 7 -7 11"/><path stroke-width="1.600" d="M-1 -18Q-1 -14 -4 -11M5 -17.500Q6 -14 4 -11.500M10.500 -15Q11 -13 9.500 -11"/></g>'+pintas([(9,9.500,1.6,1,-25),(4,11.500,1.6,1,-25),(-3,14.500,1.8,1.1,-25)],c.t)
    ojo=f'<path fill="{c.t}" d="M3 -4C5 -10.500 12 -12 16.300 -5C13 .8 6.500 1 3 -4Z"/><path fill="{c.ojo}" d="M5.500 -4.300C7.300 -8.800 11.800 -9.300 14.400 -5C11.800 -1.300 8 -1 5.500 -4.300Z"/><path fill="{c.ojo2}" d="M5.500 -4.300C7.300 -8.800 11.800 -9.300 14.400 -5Q10 -7 5.500 -4.300Z"/><ellipse cx="10.700" cy="-4.900" rx="1.900" ry="2.900" fill="{c.t}"/><circle cx="11.800" cy="-6.300" r="1" fill="#fff"/>'
    nariz=f'<path fill="{c.nariz}" d="M21.800 -3.200Q26 -3.400 26.800 -.4Q26 2 24.300 2.200Q22.300 .2 21.800 -3.200Z"/><path fill="none" stroke="{c.t}" stroke-width="1.100" stroke-linecap="round" d="M25 2.200L24.600 4.600Q21.500 8 16.800 7"/>'+pintas([(20.500,3.500,.6,.5,0),(18.700,5,.6,.5,0),(18.500,2.500,.6,.5,0)],c.t)+f'<path fill="none" stroke="#fffaf0" stroke-width=".7" stroke-linecap="round" d="M20 4.500Q29 7 37 13M20.500 5.500Q27 10 32 18M20 3.500Q30 3 39 6"/>'
    return o1+f'<path fill="{c.p}" d="{f}"/>'+recorte(f,den)+ojo+nariz+o2
N=48
def cuadros():
    # La caminata en 48 pasos, repartida en dos hojas.
    w,h=300,220
    for n,l in(('camina',[paso(12*i/N) for i in range(N//2)]),('camina2',[paso(12*i/N) for i in range(N//2,N)])):
        f=(len(l)+3)//4; render('serval',n,w*4,h*f,''.join(g(w*(i%4)+w/2-8,h*(i//4)+h-8,1,caminante(o)) for i,o in enumerate(l)),2)
        # Las placas de video aceptan texturas de hasta 2048.
        Image.open(f'{A}serval/{n}.png').resize((1860,341*f),Image.LANCZOS).save(f'{A}serval/{n}.png',optimize=True)
def letras():
    """El nombre en un renglón, con las letras separadas, y dónde empieza y termina cada una (en milésimas del ancho)."""
    from PIL import ImageFont
    f=ImageFont.truetype('C:/Windows/Fonts/seguibl.ttf',92); x,t=8,''
    for i,k in enumerate('LuckyGamingHub'):
        t+=f'<text x="{x:.1f}" y="92" fill="{"#a8e84a" if i<5 else LUCKY.p}">{k}</text>'; x+=f.getlength(k)+5+(8 if i==4 else 0)
    w=math.ceil(x+3); im=render('serval','letras',w,124,f'<g font-family="Segoe UI Black" font-weight="900" font-size="92">{t}</g>',2)
    a=im.getchannel('A').point(lambda v:255 if v>8 else 0); lleno=[a.crop((q,0,q+1,a.height)).getbbox() is not None for q in range(a.width)]
    c=[q for q in range(1,a.width) if lleno[q]!=lleno[q-1]]; assert len(c)==28,len(c)
    open(A+'serval/letras.txt','w',newline='\n').write('\n'.join(f'{(c[k]-2)*1000/a.width:.2f} {(c[k+1]+2)*1000/a.width:.2f}' for k in range(0,28,2))+'\n')
despeja()
if __name__=='__main__':
    letras(); cuadros()
