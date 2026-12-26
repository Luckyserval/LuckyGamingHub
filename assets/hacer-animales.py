"""Dibuja los temas de fennecs y chitas. Dibujos propios, hechos con Edge y Pillow."""
import sys,subprocess,os,random,math
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0,'F:/Compilacion/py'); from PIL import Image
D='F:/Compilacion/LuckyGamingHub/arte/'; A=os.path.dirname(os.path.abspath(__file__)).replace('\\','/')+'/'; os.makedirs(D,exist_ok=True)
EDGE=r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
def g(x,y,s,c,giro=0): return f'<g transform="translate({x} {y}) rotate({giro}) scale({s})">{c}</g>'
def espejo(c): return c+f'<g transform="scale(-1 1)">{c}</g>'
# ---------- Trazo ----------
class Pelo:
    def __init__(yo,**k): yo.__dict__.update(k)
def curva(p,n=10):
    q=[]
    for k in range(len(p)-1):
        r=[p[max(k-1,0)],p[k],p[k+1],p[min(k+2,len(p)-1)]]
        for i in range(n+(k==len(p)-2)):
            u=i/n; q.append(tuple(.5*(2*r[1][j]+(r[2][j]-r[0][j])*u+(2*r[0][j]-5*r[1][j]+4*r[2][j]-r[3][j])*u*u+(3*r[1][j]-r[0][j]-3*r[2][j]+r[3][j])*u**3) for j in range(len(p[0]))))
    return q
def banda(p,n=10):
    """Contorno de una tira de grosor variable: puntos (x, y, radio)."""
    q=curva(p,n); a,b=[],[]
    for i,(x,y,r) in enumerate(q):
        u,v=q[max(i-1,0)],q[min(i+1,len(q)-1)]; dx,dy=v[0]-u[0],v[1]-u[1]; d=math.hypot(dx,dy) or 1
        a.append((x-dy/d*r,y+dx/d*r)); b.append((x+dy/d*r,y-dx/d*r))
    return 'M'+'L'.join(f'{x:.1f} {y:.1f}' for x,y in a+b[::-1])+'Z'
def pintas(l,c):
    # (x, y, largo, ancho, giro): manchas alargadas, un poco irregulares.
    return f'<g fill="{c}">'+''.join(f'<path transform="translate({x:.1f} {y:.1f}) rotate({r:.0f})" d="M{-a} 0C{-a} {-b*1.2:.2f} {a*.3:.2f} {-b*1.3:.2f} {a} {-b*.3:.2f}C{a*1.1:.2f} {b*.9:.2f} {-a*.5:.2f} {b*1.4:.2f} {-a} 0Z"/>' for x,y,a,b,r in l)+'</g>'
ID=[0]
def recorte(d,dentro):
    ID[0]+=1; return f'<clipPath id="k{ID[0]}"><path d="{d}"/></clipPath><g clip-path="url(#k{ID[0]})">{dentro}</g>'
def camino(l): return 'M'+'L'.join(f'{x:.1f} {y:.1f}' for x,y in l)
def cerrada(q,n=8): return camino(curva(q[-2:]+q+q[:3],n)[2*n:(2+len(q))*n])+'Z'
def cola(c,p,r=7.5,anillos=(.2,.34,.48,.61),punta=.82):
    n=len(p); q=[(x,y,r*(1-.22*i/(n-1))) for i,(x,y) in enumerate(p)]; t=curva(q,12); m=len(t)-1
    f=banda(q,12); x,y,z=t[-1]; tro=lambda a,b:banda([(u,v,w+1) for u,v,w in t[int(a*m):int(b*m)+1]],1)
    pin=f'<path fill="{c.s}" opacity=".5" transform="translate(0 {r*.9})" d="{f}"/>'+''.join(f'<path fill="{c.t}" d="{tro(a,a+.07)}"/>' for a in anillos)+(f'<path fill="{c.w}" d="{tro(.71,.86)}"/>' if c.banda else '')+f'<path fill="{c.punta}" d="{tro(punta,1)}"/>'
    return f'<path fill="{c.t2}" stroke="{c.t2}" stroke-width="2.600" stroke-linejoin="round" d="{f}"/><circle cx="{x:.1f}" cy="{y:.1f}" r="{z+1.3:.1f}" fill="{c.t2}"/><path fill="{c.p}" d="{f}"/>'+recorte(f,pin)+f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{z:.1f}" fill="{c.punta}"/>'
# ---------- Servales, chitas y fennecs ----------
COMUN=Pelo(clase='serval',banda=False,p='#e6a63f',luz='#f3c26a',s='#c9832c',l='#b5762c',t='#2c1a10',t2='#9c6124',w='#fdf0d6',w2='#e2cda8',nariz='#6b2d1f',ojo='#e0a04a',ojo2='#8a5a14',oreja='#f3dcc0',oreja2='#cfa684',punta='#2c1a10')
CHITA=Pelo(clase='chita',banda=False,p='#efb550',luz='#fbd483',s='#d18d33',l='#bd7f30',t='#2a1810',t2='#a4692a',w='#fff5e0',w2='#e8d2a6',nariz='#33201a',ojo='#e08a2c',ojo2='#8e4712',oreja='#f6dfba',oreja2='#c99b66',punta='#fff5e0')
FENEC=Pelo(clase='fennec',banda=False,p='#ecc48d',luz='#f8dcae',s='#d3a066',l='#c2905c',t='#3a2219',t2='#a87446',w='#fff7e8',w2='#ead3b0',nariz='#33201c',ojo='#a8602c',ojo2='#5a2f14',oreja='#f5c5ae',oreja2='#dc9d86',punta='#3f261c')
def dentro(q):
    b=curva(q[-2:]+q+q[:3],8)[16:16+8*len(q)]
    def f(x,y):
        d=False
        for (x1,y1),(x2,y2) in zip(b,b[1:]+b[:1]):
            if (y1>y)!=(y2>y) and x<(x2-x1)*(y-y1)/(y2-y1)+x1: d=not d
        return d
    return f
def pelaje(c,q,giro,sem,k=1,no=lambda x,y:False):
    """Manchas parejas y sin grilla dentro de un contorno: alargadas en el serval, redondas en la chita, ninguna en el fennec."""
    if c.clase=='fennec': return ''
    r=random.Random(sem); d=dentro(q); l=[]; xs=[x for x,_ in q]; ys=[y for _,y in q]; dx,dy=(8,6.4) if c.clase=='serval' else (6.6,6)
    for _ in range(5000):
        x,y=r.uniform(min(xs),max(xs)),r.uniform(min(ys),max(ys))
        if not d(x,y) or no(x,y) or any(((x-u)/dx)**2+((y-v)/dy)**2<1.7*k*k for u,v,*_ in l): continue
        l.append((x,y,*((r.uniform(3.4,4.8)*k,r.uniform(2,2.8)*k) if c.clase=='serval' else (r.uniform(2,3)*k,r.uniform(1.8,2.5)*k)),giro(x,y)+r.uniform(-14,14)))
    return pintas(l,c.t)
def mirada(c,k,x,y,a,mira,dormido,gira=0):
    """Ojo almendrado con delineado, párpado y brillo."""
    if dormido: return f'<path fill="none" stroke="{c.t}" stroke-width="2.600" stroke-linecap="round" d="M{x-a} {y+1}Q{x} {y+8} {x+a+2} {y-2}"/>'
    f=f'M{-a} 3.500C{-a*.7} -6 {a*.5} -10 {a+2} -5C{a} 5 {-a*.3} 9 {-a} 3.500Z'; h=f'M{-a+2.600} 2.600C{-a*.6} -4.500 {a*.4} -7.500 {a-.4} -3.800C{a*.7} 4 {-a*.2} 6.500 {-a+2.600} 2.600Z'
    return f'<g transform="translate({x} {y}) rotate({gira})"><path fill="{c.w}" d="M{-a-2} 5C{-a} -10 {a*.6} -14 {a+4} -8C{a+3} 8 {-a*.2} 13 {-a-2} 5Z"/><path fill="{c.t}" d="{f}"/>'+recorte(h,f'<rect x="-20" y="-20" width="40" height="40" fill="{c.ojo}"/><path fill="{c.ojo2}" d="M-20 -20H20V-3Q0 -7 -20 1Z"/><ellipse cx="{.5+k*mira/2}" cy="-.6" rx="{a*.36:.1f}" ry="{a*.42:.1f}" fill="{c.t}"/>')+f'<circle cx="{k*(2.600+k*mira/2):.1f}" cy="-3.200" r="1.900" fill="#fff"/><circle cx="{k*(-2.500+k*mira/2):.1f}" cy="2" r=".9" fill="#fff" opacity=".8"/></g>'
def bigotes(c,y,l): return espejo(f'<path fill="none" stroke="{c.w}" stroke-width="1.100" stroke-linecap="round" opacity=".9" d="M15 {y}Q{l*.6} {y-5} {l} {y-3}M15 {y+3}Q{l*.6} {y+2} {l-2} {y+7}M14 {y+6}Q{l*.5} {y+9} {l-10} {y+16}"/>')
def boca(c,y,n=7):
    return f'<path fill="{c.nariz}" d="M{-n} {y}Q{-n*.5} {y-2.500} 0 {y-1.500}Q{n*.5} {y-2.500} {n} {y}Q{n*.8} {y+5} 0 {y+8}Q{-n*.8} {y+5} {-n} {y}Z"/><path fill="#fff" opacity=".28" d="M{-n*.55} {y}Q0 {y-1.600} {n*.4} {y}Q0 {y+1.200} {-n*.55} {y}Z"/><path fill="none" stroke="{c.t}" stroke-width="1.700" stroke-linecap="round" d="M0 {y+7.500}V{y+11}Q-4 {y+15.500} -10 {y+13}M0 {y+11}Q4 {y+15.500} 10 {y+13}"/>'
def cabeza(c,dormido=False,mira=0): return globals()['cabeza_'+c.clase](c,dormido,mira)
def cara(c,q,den,giro=0):
    f=cerrada(q); return f'<path fill="{c.p}" stroke="{c.t2}" stroke-width="1.400" stroke-linejoin="round" d="{f}"/>'+recorte(f,den)
def par(l): return l+[(-x,y) for x,y in l[::-1] if x]
def cabeza_serval(c,dormido,mira):
    """Cara ancha, ojos redondos con delineado, orejas grandes y rosadas, pintitas en la frente y sonrisa."""
    o=cerrada([(4,-32),(10,-46),(21,-62),(31,-77),(38,-82),(44,-77),(46,-62),(44,-44),(41,-28),(33,-12),(20,-18)]); i=cerrada([(17,-28),(16,-42),(21,-56),(31,-71),(37,-76),(41.500,-71),(43,-58),(41,-43),(38,-28),(31,-13)])
    or_=f'<path fill="{c.p}" stroke="{c.t}" stroke-width="2.400" stroke-linejoin="round" d="{o}"/>'+recorte(o,f'<path fill="{c.t}" d="M14 -54L34 -90H52V-62Q42 -82 34 -74Q24 -64 16 -48Z"/>')+f'<path fill="{c.w}" stroke="{c.t}" stroke-width="1.200" d="{i}"/>'+recorte(i,f'<path fill="#e9a08a" d="M37 -71Q41 -68 40 -54Q39 -42 36 -34L34 -16L28 -20L30 -29L25 -28L30 -36L21 -37L30 -45L20 -46L31 -55L25 -58L33 -65L30 -67Z"/>')
    q=par([(0,-36),(12,-35),(24,-29),(33,-19),(37,-7),(35.500,-4),(38.500,2),(36,4),(38,10),(34,13),(30,20),(22,28),(11,33),(0,35)])[:-1]
    den=f'<path fill="{c.luz}" opacity=".6" d="M-7 -40H7Q4 -14 7 8H-7Q-4 -14 -7 -40Z"/>'+espejo(f'<path fill="{c.w}" d="M9 -18Q13 -20 14 -12Q23 -14 28 -6Q31 4 24 8Q14 10 9 3Q12 -8 9 -18Z"/><path fill="{c.w}" d="M0 13Q6 8 13 11L22 14L27 12L30 14L38 12V40H-1V13Z"/>')
    m=f'<path fill="{c.t}" d="M-1.500 -34Q1 -35 1.300 -28Q2.600 -21 .6 -18.500Q-1.400 -20 -.8 -26Z"/>'+espejo(pintas([(4.800,-31,3.2,1.5,62),(8,-25,2,1.500,50),(9.400,-18.500,3.2,1.8,62),(14.500,-15.800,2.9,1.6,82),(18.500,-23,1.9,1.6,30),(19.500,-15,1.7,1.1,20),(4.600,-16.500,2.3,.9,95),(31.500,5,1.9,1.200,-60),(26,11.500,1.5,1,20),(30.500,10.500,1.6,1.200,-40),(34,8,2.200,1.400,-60),(21.500,11.800,1.3,.9,20)],c.t)+f'<path fill="none" stroke="{c.t}" stroke-width="3" stroke-linecap="round" d="M30 -5Q34 -2 34.500 2"/>')
    def ojo(k):
        if dormido: return f'<path fill="none" stroke="{c.t}" stroke-width="2.600" stroke-linecap="round" d="M9.500 -1Q17 7 26 -4M24 0L27.500 1"/>'
        v=mira*k*.5; return f'<path fill="{c.t}" d="M9.500 6.500Q7.500 -4 13 -8Q20 -12 25 -6.500L30 -7.500Q27.500 -4.500 26.200 -2.500Q27 6 19.500 8Q14 9 11.500 5.500Z"/><circle cx="18" cy="-.6" r="6.700" fill="{c.ojo}"/><path fill="{c.ojo2}" opacity=".55" d="M11.300 -.6A6.700 6.700 0 0 1 24.700 -.6Q18 -5 11.300 -.6Z"/><ellipse cx="{18+v}" cy="-.8" rx="3.300" ry="4.700" fill="{c.t}"/><circle cx="{18+v-k*1.800}" cy="-3.400" r="1.500" fill="#fff"/><circle cx="{18+v+k*1.700}" cy="2" r=".8" fill="#fff" opacity=".8"/>'
    b=f'<path fill="{c.nariz}" d="M-7 10.500Q-6 8.500 0 8.800Q6 8.500 7 10.500Q7 14 0 18.500Q-7 14 -7 10.500Z"/><path fill="#fff" opacity=".22" d="M-4.500 10.300Q0 9.200 4 10.300Q0 11.600 -4.500 10.300Z"/><path fill="none" stroke="{c.t}" stroke-width="1.500" stroke-linecap="round" d="M0 18V20.500Q-3 25 -8.500 24.500Q-14 24 -15.500 18.500M0 20.500Q3 25 8.500 24.500Q14 24 15.500 18.500"/>'
    z=espejo(f'<path fill="none" stroke="{c.w}" stroke-width="1.100" stroke-linecap="round" opacity=".9" d="M17 17Q32 13 48 17M17 20Q32 18 46 24"/>')
    return espejo(or_)+cara(c,q,den)+m+''.join(f'<g transform="scale({k} 1)">{ojo(k)}</g>' for k in(1,-1))+b+z
def ojo_toon(c,k,mira,dormido):
    """Ojo grande de caricatura: blanco alto, iris enorme, brillo y ceja."""
    if dormido: return f'<path fill="none" stroke="{c.t}" stroke-width="3.400" stroke-linecap="round" d="M9 1Q20 12 32 -1M29 3L34 4"/>'
    v=k*mira*1.1; e='M8 2C7 -13 13 -21 21 -21C29 -21 33 -13 32 -1C31 10 26 14 20 14C13 14 9 10 8 2Z'
    return f'<path fill="#fffaf0" d="{e}"/>'+recorte(e,f'<ellipse cx="{19.500+v}" cy="-2" rx="9.500" ry="12.500" fill="{c.ojo}"/><path fill="{c.ojo2}" d="M{10+v} -2A9.500 12.500 0 0 1 {29+v} -2Q{19.500+v} -12 {10+v} -2Z" opacity=".7"/><ellipse cx="{19.500+v}" cy="-2" rx="6" ry="8.800" fill="{c.t}"/><circle cx="{19.500+v-k*3.400}" cy="-8" r="4" fill="#fff"/><circle cx="{19.500+v+k*3.600}" cy="5" r="2" fill="#fff"/>')+f'<path fill="none" stroke="{c.t}" stroke-width="2.200" d="{e}"/><path fill="none" stroke="{c.t}" stroke-width="4" stroke-linecap="round" d="M9 -8Q13 -21 22 -21Q30 -20 32 -9L37 -13"/><path fill="none" stroke="{c.t}" stroke-width="3" stroke-linecap="round" d="M15 -29Q22 -33 28 -29"/>'
def boca_toon(c,y,dormido):
    n=f'<path fill="{c.nariz}" d="M-7.500 {y}Q0 {y-4} 7.500 {y}Q6 {y+6} 0 {y+8}Q-6 {y+6} -7.500 {y}Z"/><path fill="#fff" opacity=".4" d="M-4 {y}Q0 {y-2} 3 {y}Q0 {y+1.500} -4 {y}Z"/>'
    if dormido: return n+f'<path fill="none" stroke="{c.t}" stroke-width="2.400" stroke-linecap="round" d="M0 {y+8}Q-3 {y+14} -10 {y+11}M0 {y+8}Q3 {y+14} 10 {y+11}"/>'
    b=f'M-9 {y+12}Q0 {y+15} 9 {y+12}Q8 {y+23} 0 {y+23}Q-8 {y+23} -9 {y+12}Z'
    return n+f'<path fill="#6b2430" d="{b}"/>'+recorte(b,f'<ellipse cy="{y+23}" rx="6" ry="5" fill="#f08a86"/><path fill="#fff" d="M-8 {y+12}L-5.500 {y+17}L-3.500 {y+12}ZM8 {y+12}L5.500 {y+17}L3.500 {y+12}Z"/>')+f'<path fill="none" stroke="{c.t}" stroke-width="2.400" stroke-linecap="round" stroke-linejoin="round" d="M0 {y+7}V{y+13}M-15 {y+8}Q-13 {y+13} -9 {y+12.500}Q0 {y+15} 9 {y+12.500}Q13 {y+13} 15 {y+8}M-9 {y+12.500}Q-8 {y+23} 0 {y+23}Q8 {y+23} 9 {y+12.500}"/>'
def cara_toon(c,q,den): f=cerrada(q); return f'<path fill="{c.p}" stroke="{c.t}" stroke-width="5" stroke-linejoin="round" d="{f}"/>'+recorte(f,den)
def cabeza_chita(c,dormido,mira):
    # Caricatura: copete, orejas cortas y las dos lágrimas hasta la boca.
    o=cerrada([(20,-30),(25,-48),(36,-57),(47,-54),(51,-41),(47,-26),(38,-16),(26,-20)]); i=cerrada([(29,-31),(33,-43),(40,-49),(46,-42),(43,-29),(36,-22)])
    or_=f'<path fill="{c.p}" stroke="{c.t}" stroke-width="5" stroke-linejoin="round" d="{o}"/>'+recorte(o,f'<path fill="{c.t}" d="M20 -62H56V-38Q46 -52 24 -40Z"/>')+f'<path fill="#f2b9a0" d="{i}"/>'
    q=par([(0,-41),(20,-39),(37,-27),(45,-8),(46,6),(54,15),(45,18),(47,27),(34,29),(18,39),(0,42)])[:-1]
    den=f'<path fill="{c.luz}" d="M-13 -46H13Q9 -20 9 10H-9Q-9 -20 -13 -46Z"/>'+espejo(f'<path fill="{c.w}" d="M0 12Q10 6 22 17Q38 20 60 8V50H0Z"/><path fill="{c.w}" d="M9 -22Q22 -34 33 -20L30 -8H10Z"/>')
    m=espejo(pintas([(7,-34,2.4,2.1,0),(17,-33,2.4,2,20),(27,-27.500,2.4,2,30),(37,-14,2.6,2.1,60),(39.500,-3,2.4,2,70),(38,8,2.4,1.900,40),(45,13,2,1.600,20)],c.t))
    lag=espejo(f'<path fill="{c.t}" d="M11 7C7 11 8 18 12 22C16 26 18 30 17 36C24 30 22 22 17 18C14 15 13 12 14 9Z"/>')
    cop=f'<path fill="{c.p}" stroke="{c.t}" stroke-width="4" stroke-linejoin="round" d="M-13 -36L-14 -47L-6 -43L-3 -54L4 -45L12 -50L13 -36Z"/>'
    return espejo(or_)+cop+cara_toon(c,q,den)+m+lag+''.join(f'<g transform="scale({k} 1)">{ojo_toon(c,k,mira*k,dormido)}</g>' for k in(1,-1))+boca_toon(c,14,dormido)+bigotes(c,24,62)
def cabeza_fennec(c,dormido,mira):
    # Caricatura: orejas gigantes, cachetes en punta y hocico chico.
    o=cerrada([(5,-24),(10,-52),(24,-82),(42,-104),(54,-109),(60,-98),(62,-72),(57,-44),(46,-16),(28,-8)]); i=cerrada([(15,-28),(20,-52),(32,-78),(46,-95),(52,-95),(54,-72),(49,-46),(39,-20)])
    or_=f'<path fill="{c.p}" stroke="{c.t}" stroke-width="5" stroke-linejoin="round" d="{o}"/><path fill="{c.oreja}" d="{i}"/>'+recorte(i,f'<path fill="{c.oreja2}" d="M42 -10L48 -50L52 -100L70 -60V-10Z"/><path fill="{c.w}" d="M8 -10L15 -46L24 -40L28 -62L35 -42L42 -58L40 -10Z"/>')
    q=par([(0,-34),(19,-33),(36,-22),(45,-4),(57,12),(46,16),(49,25),(33,28),(16,37),(0,41)])[:-1]
    den=f'<path fill="{c.luz}" d="M-12 -40H12Q8 -14 8 12H-8Q-8 -14 -12 -40Z"/>'+espejo(f'<path fill="{c.w}" d="M0 12Q8 6 18 15Q36 16 66 2V50H0Z"/><path fill="{c.w}" d="M10 -22Q22 -33 32 -20L30 -8H10Z"/><ellipse cx="35" cy="19" rx="6" ry="3.600" fill="#f2a58c" opacity=".6"/>')
    return espejo(or_)+cara_toon(c,q,den)+''.join(f'<g transform="scale({k} 1)">{ojo_toon(c,k,mira*k,dormido)}</g>' for k in(1,-1))+boca_toon(c,13,dormido)+bigotes(c,23,62)
def cola_toon(c,p,r):
    q=[(x,y,w) for (x,y),w in zip(p,r)]; t=curva(q,12); m=len(t); f=banda(q,12)
    an=''.join(f'<path fill="{c.t}" d="{banda([(x,y,w+2) for x,y,w in t[int(m*a):int(m*(a+.075))+1]],1)}"/>' for a in(.5,.66,.8)) if c.clase=='chita' else ''
    return f'<path fill="{c.p}" stroke="{c.t}" stroke-width="5" stroke-linejoin="round" d="{f}"/>'+recorte(f,f'<path fill="{c.punta}" d="{banda([(x,y,w+3) for x,y,w in t[int(m*(.87 if an else .72)):]],1)}"/>'+an)
def toon(c,k=1,extra='',**o):
    """Sentado de frente, en caricatura: cabeza grande, cuerpo chico, contorno grueso. Origen: el piso."""
    f=cerrada([(-17,-98),(-24,-74),(-33,-54),(-45,-36),(-49,-16),(-40,-2),(0,0),(40,-2),(49,-16),(45,-36),(33,-54),(24,-74),(17,-98)])
    man='M0 0' if c.clase=='fennec' else ''
    den=espejo(f'<path fill="{c.s}" opacity=".5" d="M52 4V-40L40 -34Q50 -12 26 -4L20 4Z"/>')+f'<path fill="{c.w}" d="M-18 -104L-19 -76L-13 -80L-12 -60L-5 -67L0 -48L5 -67L12 -60L13 -80L19 -76L18 -104Z"/><path fill="{c.w2}" d="M-26 -104H26L22 -84Q0 -72 -22 -84Z"/>'+('' if man else espejo(pintas([(25,-62,2.8,2.2,60),(33,-46,3,2.3,40),(24,-46,2.4,2,20),(41,-33,2.8,2.200,50),(31,-33,2.800,2.200,10),(43,-19,2.8,2.200,60),(34,-20,2.800,2.200,0),(25,-32,2,1.700,0)],c.t)))
    pat=espejo(f'<path fill="none" stroke="{c.t}" stroke-width="3" stroke-linecap="round" d="M23 -30Q34 -36 42 -24"/><path fill="{c.w}" stroke="{c.t}" stroke-width="3" d="M20 0Q18 -12 32 -12Q48 -12 47 0Z"/><path stroke="{c.t}" stroke-width="2" stroke-linecap="round" d="M29 -5V-1M37 -5V-1"/>')
    pie='M2 -46L3 -10Q2 0 6 0H20Q25 -1 23 -9L19 -48'
    bra=espejo(f'<path fill="{c.p}" stroke="{c.t}" stroke-width="3" stroke-linejoin="round" d="{pie}"/><path fill="{c.w}" stroke="{c.t}" stroke-width="3" d="M2.500 -9Q12 -16 23 -9Q25 0 20 0H6Q2 0 2.500 -9Z"/><path stroke="{c.t}" stroke-width="2" stroke-linecap="round" d="M10 -5V-1M16 -5V-1"/>')+('' if man else espejo(pintas([(8,-34,2,1.600,0),(15,-26,2,1.600,0),(9,-19,1.8,1.500,0)],c.t)))
    col=cola_toon(c,[(-30,-12),(-52,-8),(-70,-18),(-78,-40),(-72,-62),(-60,-76)],[7,11,16,18,14,3]) if man else cola_toon(c,[(-30,-10),(-54,-8),(-72,-20),(-74,-44),(-63,-62),(-66,-78),(-70,-88)],[7,7,7,7,7.5,7,1.5])
    return f'<g transform="scale({k} 1)">{col}<path fill="{c.p}" stroke="{c.t}" stroke-width="5" stroke-linejoin="round" d="{f}"/>'+recorte(f,den)+pat+bra+'</g>'+g(0,-122,1.12,cabeza(c,**o)+extra)
def toon_echado(c):
    f=cerrada([(-60,-40),(-30,-56),(10,-60),(50,-60),(82,-46),(96,-22),(88,-3),(40,0),(-50,0),(-70,-14)]); fen=c.clase=='fennec'
    den=f'<path fill="{c.luz}" d="M-80 -70H100V-50Q40 -56 -30 -46Z"/><path fill="{c.s}" opacity=".5" d="M-70 -10Q20 -4 100 -20V6H-70Z"/>'+('' if fen else pintas([(x,y,3.2,2.500,x*3%50) for x,y in((-6,-44),(12,-50),(30,-47),(46,-52),(4,-31),(22,-34),(40,-37),(62,-46),(-2,-18),(16,-20),(34,-22),(74,-36))],c.t))
    col=cola_toon(c,[(99,-20),(88,-11),(68,-8),(46,-8),(26,-9),(8,-13)],[4,9,12,13,11,1.5]) if fen else cola_toon(c,[(98,-22),(90,-9),(70,-5),(46,-5),(24,-7),(8,-14),(2,-18)],[5,6.500,6.500,6.500,6.500,6,1.5])
    man=lambda x:f'<path fill="{c.w}" stroke="{c.t}" stroke-width="3" d="M{x} 0Q{x-4} -13 {x+14} -13Q{x+32} -13 {x+30} 0Z"/><path stroke="{c.t}" stroke-width="2" stroke-linecap="round" d="M{x+10} -5V-1M{x+18} -5V-1"/>'
    return f'<path fill="{c.p}" stroke="{c.t}" stroke-width="5" stroke-linejoin="round" d="{f}"/>'+recorte(f,den)+f'<path fill="none" stroke="{c.t}" stroke-width="3" stroke-linecap="round" d="M50 -4Q40 -30 60 -40Q76 -44 86 -30"/>'+col+g(-62,-44,.95,cabeza(c,True))+man(-106)+man(-48)
def rabo(c,p,escala=1):
    if c.clase=='serval': return cola(c,p,7.5*escala,(.34,.48,.62),.8)
    if c.clase=='chita': return cola(c,p,6.8*escala,(.46,.58,.7,.81),.91)
    # Fennec: cola tupida que se afina, con la punta oscura.
    n=len(p); r=[5,10,14,15,12,4]; q=[(x,y,r[min(5,round(i*5/(n-1)))]*escala) for i,(x,y) in enumerate(p)]; t=curva(q,12); m=len(t); f=banda(q,12)
    return f'<path fill="{c.p}" stroke="{c.t2}" stroke-width="1.400" stroke-linejoin="round" d="{f}"/>'+recorte(f,f'<path fill="{c.s}" opacity=".5" transform="translate(4 {8*escala:.0f})" d="{f}"/><path fill="{c.punta}" d="{banda([(x,y,w+3) for x,y,w in t[int(m*.74):]],1)}"/>')
def fx(q,ax,ay): return [(x*ax,y*ay) for x,y in q]
def sentado(c,k=1,**o):
    """Sentado de tres cuartos: pecho alto, codo marcado, manos juntas y anca apoyada. Origen: el piso."""
    ax,ay,ky,es=dict(serval=(1,1,-164,.92),chita=(.98,1.1,-177,.9),fennec=(.86,.76,-126,.9))[c.clase]; F=lambda q:fx(q,ax,ay); X=lambda x:x*ax; Y=lambda y:y*ay
    q=F([(-10,-150),(-17,-128),(-30,-106),(-43,-80),(-52,-52),(-55,-24),(-48,-5),(-30,0),(4,0),(14,-12),(17,-34),(24,-22),(34,-30),(38,-56),(39,-82),(35,-106),(28,-128),(24,-150)]); f=cerrada(q)
    mano=lambda dx,col,som,cl:(lambda e,p:f'<path fill="{col}" d="{e}"/>'+recorte(e,f'<path fill="{som}" opacity=".7" d="M{X(dx-14)} {Y(-90)}L{X(dx-3)} {Y(-90)}Q{X(dx-4)} {Y(-40)} {X(dx-2)} 0H{X(dx-14)}Z"/>'+(pintas([(X(dx+x),Y(y),a*1.1,b,g_) for x,y,a,b,g_ in((-1,-58,4.4,1.700,8),(3,-49,3.6,1.500,-8),(-3,-41,3.6,1.500,10),(3,-33,2.4,1.300,0),(-2,-25,2.2,1.200,0),(2,-18,1.8,1,0))],c.t) if c.clase!='fennec' else ''))+f'<path fill="{cl}" stroke="{c.t2}" stroke-width=".9" d="{p}"/><path fill="none" stroke="{som}" stroke-width="1.300" stroke-linecap="round" d="M{X(dx)+4} -5.500V-1.500M{X(dx)+9} -5.500V-1.500"/>')(cerrada(F([(dx-8,-84),(dx-9,-60),(dx-6,-34),(dx-5,-12),(dx-5,-2),(dx+6,-2),(dx+6,-14),(dx+7,-36),(dx+10,-62),(dx+9,-84)])),f'M{X(dx)-6} -4C{X(dx)-6} -11 {X(dx)+3} -11.500 {X(dx)+8} -10C{X(dx)+16} -8 {X(dx)+16} 0 {X(dx)+10} 0H{X(dx)-3}Q{X(dx)-6} 0 {X(dx)-6} -4Z')
    anca=F([(-50,-34),(-42,-54),(-26,-62),(-9,-54),(0,-36),(-1,-18),(-10,-6),(-28,-1),(-46,-6),(-52,-18)]); fa=cerrada(anca)
    pecho=cerrada(F([(6,-150),(4,-128),(9,-108),(16,-90),(22,-70),(30,-66),(37,-84),(38,-108),(31,-130),(26,-150)]))
    giro=lambda x,y:math.degrees(math.atan2(-Y(100),X(42))) if y<Y(-60) else -50
    no=lambda x,y:x>X(7) and y<Y(-64) or x>X(12) or y<Y(-138)
    franjas='' if c.clase!='serval' else f'<path fill="{c.w2}" d="M-6 -152H36L34 -128Q24 -116 17 -121Q8 -122 0 -132Z"/><path fill="{c.t}" d="M7 -121Q17 -112 32 -119Q18 -106 6 -115ZM13 -103Q22 -96 35 -102Q23 -90 12 -98Z"/>'
    mechones=f'<path fill="{c.w}" d="M{X(3)} {Y(-140)}L{X(6)} {Y(-112)}L{X(11)} {Y(-116)}L{X(14)} {Y(-94)}L{X(20)} {Y(-100)}L{X(25)} {Y(-78)}L{X(30)} {Y(-98)}L{X(36)} {Y(-90)}L{X(38)} {Y(-120)}L{X(30)} {Y(-145)}Z"/>' if c.clase=='fennec' else ''
    den=f'<path fill="{c.luz}" d="{camino([(X(-22),Y(-150)),(X(-2),Y(-146)),(X(-12),Y(-122)),(X(-26),Y(-98)),(X(-38),Y(-72)),(X(-46),Y(-44)),(X(-70),Y(-44))])}Z"/><path fill="{c.s}" opacity=".6" d="M{X(-60)} 0V{Y(-10)}Q{X(-10)} {Y(-20)} {X(4)} {Y(-70)}Q{X(14)} {Y(-60)} {X(20)} {Y(-30)}V0Z"/><path fill="{c.w}" d="{pecho}"/>'+mechones+franjas+pelaje(c,q,giro,7,1.16 if c.clase=='serval' else 1.08,no)
    pie=f'<path fill="{c.p}" stroke="{c.t2}" stroke-width="1.200" d="{fa}"/>'+recorte(fa,f'<path fill="{c.luz}" opacity=".8" d="{cerrada(fx([(-44,-40),(-34,-56),(-20,-58),(-10,-48),(-24,-46),(-36,-34)],ax,ay))}"/><path fill="{c.s}" opacity=".5" d="M{X(-60)} {Y(-14)}Q{X(-20)} {Y(-6)} {X(4)} {Y(-34)}V4H{X(-60)}Z"/>'+pelaje(c,anca,lambda x,y:-10+x*.9,3,1.14))
    # Pie de atrás, largo y plano como el de los felinos.
    pie+=f'<path fill="{c.w}" stroke="{c.t2}" stroke-width=".9" d="M{X(-26)} -7C{X(-14)} -11 {X(0)} -11 {X(8)} -9C{X(15)} -7 {X(15)} 0 {X(9)} 0H{X(-24)}C{X(-32)} 0 {X(-32)} -5 {X(-26)} -7Z"/><path fill="none" stroke="{c.s}" stroke-width="1.300" stroke-linecap="round" d="M{X(3)} -6V-1.500M{X(8)} -6V-1.500"/>'
    col=dict(serval=[(-40,-10),(-62,-7),(-78,-18),(-80,-38),(-70,-54)],chita=[(-40,-10),(-66,-6),(-86,-16),(-92,-42),(-84,-68),(-90,-88)],fennec=[(-34,-8),(-52,-8),(-68,-18),(-74,-38),(-66,-58),(-54,-70)])[c.clase]
    return f'<g transform="scale({k} 1)">'+rabo(c,col)+mano(35,c.l,c.t2,c.w2)+f'<path fill="{c.p}" stroke="{c.t2}" stroke-width="1.200" d="{f}"/>'+recorte(f,den)+mano(23,c.p,c.s,c.w)+pie+'</g>'+g(8*k,ky,es,cabeza(c,**o))
def echado(c,k=1,dormido=True,**o):
    """Echado de costado, con la cabeza sobre las manos."""
    ay=dict(serval=1,chita=1.02,fennec=.9)[c.clase]
    q=fx([(-66,-34),(-52,-52),(-32,-58),(-8,-52),(18,-50),(44,-56),(66,-58),(84,-46),(92,-26),(90,-6),(74,0),(20,0),(-40,0),(-66,-6)],1,ay); f=cerrada(q); anca=fx([(40,-32),(54,-48),(74,-48),(88,-32),(90,-14),(78,-2),(54,-2),(40,-14)],1,ay); fa=cerrada(anca)
    den=f'<path fill="{c.luz}" d="M-70 -70H100V-44Q70 -54 44 -47Q10 -40 -30 -48L-70 -30Z"/><path fill="{c.w}" d="M-70 4V-8Q-20 -4 40 -10V4Z"/><path fill="{c.s}" opacity=".55" d="M-50 -16Q0 -8 44 -18V-8Q0 0 -50 -6Z"/>'+pelaje(c,q,lambda x,y:-6,9,1.05,lambda x,y:y>-14 or x<-52)
    col=dict(serval=[(86,-12),(104,-8),(112,-3),(98,1),(76,1)],chita=[(86,-12),(108,-10),(116,-2),(96,2),(66,2),(40,1)],fennec=[(70,-10),(90,-12),(108,-15),(124,-14),(138,-10),(148,-6)])[c.clase]
    man=lambda x,y,col,cl:f'<path fill="{col}" stroke="{c.t2}" stroke-width="1" d="M{x+46} {y-13}Q{x+20} {y-15} {x+8} {y-10}V{y}H{x+48}Z"/><path fill="{cl}" stroke="{c.t2}" stroke-width=".9" d="M{x+12} {y-11}C{x-2} {y-12} {x-6} {y-6} {x-5} {y-3}Q{x-4} {y} {x+2} {y}H{x+12}Z"/>'
    pie=f'<path fill="{c.p}" stroke="{c.t2}" stroke-width="1.200" d="{fa}"/>'+recorte(fa,f'<path fill="{c.s}" opacity=".5" d="M38 -8Q70 -6 92 -26V0H38Z"/>'+pelaje(c,anca,lambda x,y:-20,4,1.05))+f'<path fill="{c.w}" stroke="{c.t2}" stroke-width=".9" d="M62 -9C44 -10 30 -10 26 -7C20 -3 24 0 30 0H62Z"/>'
    return f'<g transform="scale({k} 1)">'+man(-106,-2,c.l,c.w2)+(rabo(c,col,.9) if c.clase=='fennec' else '')+f'<path fill="{c.p}" stroke="{c.t2}" stroke-width="1.200" d="{f}"/>'+recorte(f,den)+pie+(rabo(c,col,.9) if c.clase!='fennec' else '')+man(-96,1,c.p,c.w)+'</g>'+g(-68*k,-36,.86,cabeza(c,dormido,**o))
def trebol(x,y,s,c='#7cbf3a',giro=0,hojas=4,tallo=True,luz='#a6dd62',osc='#4f8f27'):
    """Trébol de hojas en corazón, con su marca clara."""
    h=f'<path fill="{c}" d="M0 0C-4 -7 -14 -9 -13.500 -17.500C-13 -25 -4 -26 0 -19.500C4 -26 13 -25 13.500 -17.500C14 -9 4 -7 0 0Z"/><path fill="none" stroke="{luz}" stroke-width="2.200" stroke-linecap="round" stroke-linejoin="round" d="M-8.500 -13Q0 -19 8.500 -13"/><path fill="none" stroke="{osc}" stroke-width="1" stroke-linecap="round" d="M0 -2V-15"/>'
    return g(x,y,s,(f'<path fill="none" stroke="{osc}" stroke-width="3" stroke-linecap="round" d="M0 2Q9 18 5 38"/>' if tallo else '')+''.join(f'<g transform="rotate({360/hojas*i+(45 if hojas==4 else 0)}) scale({.8 if hojas==4 else .98} 1.12)">{h}</g>' for i in range(hojas)),giro)
def treboles(l,**k): return ''.join(trebol(x,y,s,giro=r,hojas=n,**k) for x,y,s,r,n in l)
# ---------- Escenas ----------
def audifonos(y,color,alto=84,ancho=58):
    a=ancho; return g(0,y,1,f'<path fill="none" stroke="#efe6da" stroke-width="9" stroke-linecap="round" d="M-{a} 2C-{a+8} -{alto} {a+8} -{alto} {a} 2"/><rect x="-{a+14}" y="-14" width="24" height="42" rx="11" fill="{color}" stroke="#efe6da" stroke-width="3"/><rect x="{a-10}" y="-14" width="24" height="42" rx="11" fill="{color}" stroke="#efe6da" stroke-width="3"/><path fill="none" stroke="#efe6da" stroke-width="4" stroke-linecap="round" d="M-{a+2} 28q4 26 34 20"/>')
def huella(x,y,s,a,c): return g(x,y,s,f'<g fill="{c}"><ellipse cy="8" rx="13" ry="11"/><circle cx="-16" cy="-7" r="5.500"/><circle cx="-6" cy="-15" r="6"/><circle cx="6" cy="-15" r="6"/><circle cx="16" cy="-7" r="5.500"/></g>',a)
def estrellas(n,w,h,sem):
    r=random.Random(sem); return ''.join(f'<circle cx="{r.uniform(8,w-8):.0f}" cy="{r.uniform(8,h):.0f}" r="{r.choice([1.2,1.7,2.4])}" fill="#fff3dd" opacity="{r.uniform(.35,.9):.2f}"/>' for _ in range(n))
def acacia(x,y,s,c): return g(x,y,s,f'<path fill="{c}" d="M-6 0C-2 -40 -4 -60 -26 -92L-20 -96Q-4 -76 2 -62Q10 -84 34 -98L39 -93C14 -72 10 -40 10 0Z"/><path fill="{c}" d="M-92 -92C-84 -112 -52 -112 -40 -120C-14 -134 24 -132 40 -120C60 -116 92 -110 96 -92C60 -86 -60 -86 -92 -92Z"/>')
def pasto(y,c,al,sem,x0=-6,x1=1290,paso=9):
    q=random.Random(sem); return f'<g fill="{c}">'+''.join(f'<path d="M{x} {y+22}Q{x+2} {y-al*.5:.0f} {x+q.uniform(-16,22):.0f} {y-q.uniform(al*.5,al):.0f}Q{x+8} {y-al*.4:.0f} {x+9} {y+22}Z"/>' for x in range(x0,x1,paso))+'</g>'
def zzz(x,y,c): return f'<g fill="{c}" font-family="Segoe UI" font-weight="700"><text x="{x}" y="{y}" font-size="30">z</text><text x="{x+27}" y="{y-32}" font-size="42">z</text></g>'
PERFIL='perfil'
def render(tema,n,w,h,svg,e=2):
    b=f'{D}{tema}-{n}'
    open(b+'.html','w',encoding='utf-8').write(f'<style>*{{margin:0}}body{{background:transparent}}svg{{display:block}}</style><svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{svg}</svg>')
    subprocess.run([EDGE,'--headless=new','--disable-gpu','--hide-scrollbars','--default-background-color=00000000',f'--force-device-scale-factor={e}',f'--window-size={max(w,520)},{max(h,300)+100}',f'--user-data-dir={D}{PERFIL}-{tema}',f'--screenshot={b}.png','file:///'+b+'.html'],check=True,capture_output=True,timeout=50)
    i=Image.open(b+".png").convert("RGBA").crop((0,0,int(w*e),int(h*e))); i.save(f'{A}{tema}/{n}.png',optimize=True); return i
def nombre():
    """El nombre, igual en todos los temas: el dado con Lucky adentro, las letras y tréboles."""
    import base64; w='data:image/png;base64,'+base64.b64encode(open(A+'lucky/dado.png','rb').read()).decode()
    render('lucky','titulo',172,112,treboles([(10,12,.36,-14,4),(84,12,.26,16,4),(162,98,.36,12,4)],tallo=False)+'<g font-family="Segoe UI Black,Segoe UI" font-weight="900" paint-order="stroke" stroke="#17301a" stroke-width="3" stroke-linejoin="round"><text x="3" y="57" font-size="40" textLength="98" lengthAdjust="spacingAndGlyphs" fill="#9be03a">Lucky</text><text x="3" y="95" font-size="30" textLength="150" lengthAdjust="spacingAndGlyphs" fill="#fdb67c">GamingHub</text></g>'+f'<image href="{w}" x="101" y="0" width="70" height="73"/>',3)
def gato():
    # Los gatos salen de su propio archivo; acá se les arma la ciudad.
    e={}; t=open(A+'gatos/hacer.py',encoding='utf-8').read(); exec(t[:t.index("render('menu'")],e); O=['#f6c945','#ffdf8a','#e8a94a']
    render('gatos','noche',1280,720,degradado([(0,'#141221'),(1,'#4a3c6e')])+estrellas(110,1280,330,9)+e['luna'](700,240,150)+ciudad(4,600,'#2c2644',O,alto=(120,290),prob=.25)+ciudad(9,604,'#1b1829',O,alto=(50,190),ancho=(80,150),prob=.38)+'<path fill="#110f1a" d="M0 598H1280V720H0Z"/><path d="M0 598H1280" stroke="#5a5280" stroke-width="5"/>'+e['dormido'](330,596,1.25)+e['sentado'](700,596,1.5,cola=1,mira=-2)+e['sentado'](960,596,1.05,cola=1,collar='#e58fa0',mira=-4)+zzz(196,440,'#e6dfff'),1.5)
def dunas(l): return ''.join(f'<path fill="{c}" d="{d}"/>' for c,d in l)
def dunas_arena(l):
    """Dunas de cresta viva: la cara de la luna clara, la otra en sombra y ondas de viento."""
    r=''
    for x,y,w,h,a,b in l:
        r+=f'<path fill="{a}" d="M{x-w} {y+h}C{x-w*.55} {y+h*.75} {x-w*.3} {y+h*.15} {x} {y}C{x+w*.2} {y+h*.3} {x+w*.55} {y+h*.8} {x+w} {y+h}V760H{x-w}Z"/><path fill="{b}" d="M{x} {y}C{x+w*.2} {y+h*.3} {x+w*.55} {y+h*.8} {x+w} {y+h}V760H{x-w*.1}C{x+w*.14} {y+h*1.1} {x-w*.16} {y+h*.6} {x} {y}Z"/>'
        r+=f'<g fill="none" stroke="{b}" stroke-width="2.500" opacity=".5" stroke-linecap="round">'+''.join(f'<path d="M{x-w*(.24+.13*k):.0f} {y+h*(.62+.13*k):.0f}q{w*.07:.0f} -8 {w*.14:.0f} 0t{w*.12:.0f} 2"/>' for k in range(3))+'</g>'
    return r
def ciudad(sem,y,c,luz,w=1280,alto=(120,300),ancho=(60,130),prob=.42):
    """Edificios con azoteas distintas y ventanas prendidas al azar."""
    r=random.Random(sem); x=-20; o=''
    while x<w:
        a=r.randint(*ancho); h=r.randint(*alto); t=y-h; o+=f'<path fill="{c}" d="M{x} {y+4}V{t}H{x+a}V{y+4}Z"/>'; k=r.randrange(5)
        if k==0: o+=f'<path fill="{c}" d="M{x+a*.2:.0f} {t}V{t-24}H{x+a*.8:.0f}V{t}Z"/><path stroke="{c}" stroke-width="4" d="M{x+a*.5:.0f} {t-20}V{t-64}"/><circle cx="{x+a*.5:.0f}" cy="{t-66}" r="3.500" fill="#ff7a7a"/>'
        elif k==1: o+=f'<path fill="{c}" d="M{x+a*.3:.0f} {t-14}V{t-46}L{x+a*.5:.0f} {t-60}L{x+a*.7:.0f} {t-46}V{t-14}Z"/><path stroke="{c}" stroke-width="4" d="M{x+a*.35:.0f} {t}V{t-16}M{x+a*.65:.0f} {t}V{t-16}"/>'
        elif k==2: o+=f'<path fill="{c}" d="M{x} {t+1}L{x+a} {t-34}V{t+1}Z"/>'
        elif k==3: o+=f'<path fill="{c}" d="M{x+a*.6:.0f} {t}V{t-18}H{x+a*.85:.0f}V{t}Z"/>'
        for v in range(int(t+16),int(y-18),24):
            for u in range(int(x+10),int(x+a-14),20):
                if r.random()<prob: o+=f'<rect x="{u}" y="{v}" width="9" height="13" rx="1.500" fill="{r.choice(luz)}" opacity="{r.uniform(.55,1):.2f}"/>'
        x+=a+r.choice([0,0,6,14])
    return o
def degradado(l): return '<defs><linearGradient id="g" x2="0" y2="1">'+''.join(f'<stop offset="{o}" stop-color="{c}"/>' for o,c in l)+'</linearGradient></defs><rect width="1280" height="720" fill="url(#g)"/>'
def sol(x,y,r,c): return ''.join(f'<circle cx="{x}" cy="{y}" r="{r*k:.0f}" fill="{c}" opacity="{o}"/>' for k,o in((1.7,.12),(1.32,.2),(1,1)))
def aves(l,c): return ''.join(f'<path fill="none" stroke="{c}" stroke-width="3" stroke-linecap="round" d="M{x} {y}q8 -9 14 0q6 -9 14 0"/>' for x,y in l)
def servales():
    t='serval'
    render(t,'menu',172,190,'<circle cx="86" cy="104" r="78" fill="#c98a34"/><circle cx="86" cy="104" r="62" fill="#e9b24a"/>'+recorte('M0 90H172V190H0Z',acacia(146,172,.5,'#5b4a22'))+pasto(172,'#6f6a2c',20,6,-4,172,8)+g(84,184,.7,sentado(COMUN,mira=1))+pasto(184,'#8c8034',13,3,-4,172,7)+treboles([(22,166,.5,-12,4),(41,176,.36,14,3),(140,170,.44,10,4),(158,178,.34,-8,3)]),3)
    render(t,'pareja',500,246,'<circle cx="250" cy="124" r="112" fill="#c98a34"/><circle cx="250" cy="124" r="88" fill="#e9b24a"/>'+acacia(84,236,.8,'#3d4a34')+acacia(424,236,.72,'#3d4a34')+pasto(224,'#6f6a2c',26,7,16,484,8)+g(196,238,.86,sentado(COMUN,1,mira=2)+g(8,-162,.92,audifonos(0,'#3f8f86',52,40)))+g(318,238,.74,sentado(COMUN,-1,mira=-2))+pasto(236,'#8c8034',16,4,16,484,7)+treboles([(48,214,.6,-10,4),(80,226,.42,12,3),(258,224,.46,6,4),(404,226,.44,-12,3),(440,212,.62,12,4)])+'<path d="M20 243H480" stroke="#8c8034" stroke-width="5" stroke-linecap="round"/>')
    v=random.Random(12); campo=[(x+v.uniform(-14,14),v.uniform(596,650),v.uniform(.5,.95),v.uniform(-20,20),v.choice([3,4,4])) for x in(50,120,420,500,585,860,900,1120,1190,1240)]
    render(t,'noche',1280,720,degradado([(0,'#2d5560'),(.4,'#b9955c'),(.72,'#f2c169')])+sol(690,330,118,'#ffe9b0')+dunas([('#a9793c','M0 470Q200 410 430 462T900 440T1280 462V720H0Z')])+aves([(300,150),(346,130),(390,166),(930,120),(972,140)],'#4a3a2a')+acacia(170,500,1.7,'#5a4524')+acacia(1140,490,1.35,'#6b5029')+acacia(520,470,.6,'#8a6532')+dunas([('#b98a3e','M0 500Q320 470 640 502T1280 494V720H0Z')])+pasto(560,'#a87a30',70,1)+g(320,604,1.45,echado(COMUN))+g(690,606,1.62,sentado(COMUN,1,mira=1))+g(985,606,1.2,sentado(COMUN,-1,mira=-2))+pasto(628,'#8a6f2a',46,2)+treboles(campo)+pasto(672,'#5e5020',50,5)+dunas([('#5e5020','M0 684H1280V720H0Z')])+zzz(150,430,'#fff3d0'),1.5)
def fennecs():
    t='fennecs'
    render(t,'menu',172,190,'<circle cx="86" cy="106" r="76" fill="#a85a45"/><circle cx="86" cy="106" r="60" fill="#d98a5c"/>'+g(90,184,.74,toon(FENEC,mira=1))+dunas([('#8a5040','M0 184Q60 174 110 183T172 180V190H0Z')]),3)
    render(t,'pareja',500,246,'<circle cx="250" cy="124" r="112" fill="#a85a45"/><circle cx="250" cy="124" r="88" fill="#d98a5c"/>'+estrellas(14,500,180,4)+recorte('M20 0H480V243H20Z',dunas_arena([(96,186,110,60,'#8f5442','#6e3f38'),(410,178,130,68,'#8f5442','#6e3f38')]))+g(186,240,.94,toon(FENEC,1,audifonos(0,'#3fb3a8',62,48),mira=2))+g(318,240,.78,toon(FENEC,-1,mira=-2))+dunas([('#8a5a37','M20 243Q250 232 480 243Z')]))
    render(t,'noche',1280,720,degradado([(0,'#2a1d33'),(.5,'#7d4149'),(.85,'#e0935c')])+estrellas(90,1280,330,9)+sol(700,320,125,'#f8d696')+dunas_arena([(300,430,420,130,'#c07a55','#8f5148'),(1010,400,460,160,'#c07a55','#8f5148'),(640,500,520,110,'#a9654a','#7c463f')])+dunas([('#7f4a3d','M0 596Q300 562 620 594T1280 582V720H0Z')])+g(300,614,1.6,toon_echado(FENEC))+g(690,612,1.95,toon(FENEC,1,mira=1))+g(980,612,1.45,toon(FENEC,-1,mira=-2))+dunas([('#4f2e2c','M0 616Q640 600 1280 616V720H0Z')])+''.join(f'<ellipse cx="{x}" cy="{y}" rx="{r}" ry="{r*.4}" fill="#7a4a40"/>' for x,y,r in((210,640,16),(560,650,22),(860,636,13),(1100,652,20)))+zzz(300,400,'#fbe6c8'),1.5)
def chitas():
    t='chitas'
    render(t,'menu',172,190,'<circle cx="86" cy="104" r="78" fill="#b9522e"/><circle cx="86" cy="104" r="62" fill="#e8743c"/>'+pasto(174,'#6a4a22',16,6,-4,172,8)+g(92,184,.92,toon(CHITA,mira=1))+pasto(186,'#8a642c',12,3,-4,172,7),3)
    render(t,'pareja',500,246,'<circle cx="250" cy="124" r="112" fill="#b9522e"/><circle cx="250" cy="124" r="88" fill="#e8743c"/>'+acacia(80,236,.8,'#4a3222')+acacia(428,236,.7,'#4a3222')+pasto(226,'#6a4a22',22,7,16,484,8)+g(184,240,1.12,toon(CHITA,1,audifonos(0,'#d9583b',62,48),mira=2))+g(324,240,.94,toon(CHITA,-1,mira=-2))+pasto(238,'#8a642c',14,4,16,484,7)+'<path d="M20 243H480" stroke="#8a642c" stroke-width="5" stroke-linecap="round"/>')
    render(t,'noche',1280,720,degradado([(0,'#3b2230'),(.45,'#b04a35'),(.85,'#f6b554')])+estrellas(40,1280,200,9)+sol(690,330,130,'#ffd982')+dunas([('#a0552c','M0 500Q260 440 560 492T1280 478V720H0Z')])+aves([(330,170),(372,150),(960,140)],'#3a2018')+acacia(170,540,1.7,'#3a2318')+acacia(1140,520,1.25,'#4a2c1b')+dunas([('#7a4a22','M0 560Q420 526 780 556T1280 548V720H0Z')])+pasto(580,'#8f5f2a',46,1)+g(300,608,1.55,toon_echado(CHITA))+g(690,608,2.05,toon(CHITA,1,mira=1))+g(990,608,1.5,toon(CHITA,-1,mira=-2))+pasto(630,'#6b4520',38,2)+pasto(674,'#3a2511',44,5)+dunas([('#3a2511','M0 686H1280V720H0Z')])+zzz(270,440,'#fff0cf'),1.5)
if __name__=='__main__':
    with ThreadPoolExecutor(3) as x: [f.result() for f in [x.submit(f) for f in(nombre,gato,servales,fennecs,chitas) if not sys.argv[1:] or f.__name__ in sys.argv]]
