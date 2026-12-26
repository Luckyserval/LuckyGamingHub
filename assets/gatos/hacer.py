import sys,subprocess,os,random
sys.path.insert(0,'F:/Compilacion/py'); from PIL import Image
D='F:/Compilacion/LuckyGamingHub/arte/'; A='F:/Programas propios/LuckyGamingHub/assets/gatos/'; os.makedirs(A,exist_ok=True); os.makedirs(D,exist_ok=True)
EDGE=r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
N='#0c0b11'; B='#4b4568'; O='#f6c945'; R='#e58fa0'
def ojos(x,y,s=1,dormido=False,mira=0):
    if dormido: return f'<g fill="none" stroke="{O}" stroke-width="{4*s}" stroke-linecap="round"><path d="M{x-34*s} {y}q{12*s} {11*s} {24*s} 0M{x+10*s} {y}q{12*s} {11*s} {24*s} 0"/></g>'
    r=''
    for k in(-1,1):
        cx=x+k*22*s
        r+=f'<ellipse cx="{cx}" cy="{y}" rx="{13*s}" ry="{14*s}" fill="{O}"/><ellipse cx="{cx+mira*s}" cy="{y}" rx="{4.5*s}" ry="{11*s}" fill="{N}"/><circle cx="{cx+4*s+mira*s}" cy="{y-5*s}" r="{3*s}" fill="#fff"/>'
    return r
def cabeza(x,y,s=1,**k):
    # orejas, cara, nariz y bigotes
    return f'''<g stroke="{B}" stroke-width="{3*s}" stroke-linejoin="round"><path fill="{N}" d="M{x-54*s} {y-8*s}L{x-52*s} {y-68*s}Q{x-49*s} {y-76*s} {x-42*s} {y-70*s}L{x-14*s} {y-44*s}Q{x} {y-47*s} {x+14*s} {y-44*s}L{x+42*s} {y-70*s}Q{x+49*s} {y-76*s} {x+52*s} {y-68*s}L{x+54*s} {y-8*s}Q{x+62*s} {y+14*s} {x+46*s} {y+32*s}Q{x+26*s} {y+48*s} {x} {y+48*s}Q{x-26*s} {y+48*s} {x-46*s} {y+32*s}Q{x-62*s} {y+14*s} {x-54*s} {y-8*s}Z"/></g>
<path fill="#5a3f58" d="M{x-45*s} {y-56*s}L{x-25*s} {y-38*s}L{x-43*s} {y-26*s}ZM{x+45*s} {y-56*s}L{x+25*s} {y-38*s}L{x+43*s} {y-26*s}Z"/>
{ojos(x,y,s,**k)}<path fill="{R}" d="M{x-6*s} {y+16*s}h{12*s}q{1*s} {3*s} {-6*s} {8*s}q{-7*s} {-5*s} {-6*s} {-8*s}Z"/>
<path fill="none" stroke="#a79fc4" stroke-width="{2*s}" stroke-linecap="round" d="M{x} {y+24*s}q{-3*s} {8*s} {-11*s} {6*s}M{x} {y+24*s}q{3*s} {8*s} {11*s} {6*s}M{x-34*s} {y+18*s}l{-34*s} {-5*s}M{x-34*s} {y+25*s}l{-33*s} {5*s}M{x+34*s} {y+18*s}l{34*s} {-5*s}M{x+34*s} {y+25*s}l{33*s} {5*s}"/>'''
def sentado(x,y,s=1,cola=1,collar='#8f6bd8',**k):
    # x, y: centro del piso
    c=cola
    return f'''<path fill="none" stroke="{B}" stroke-width="{29*s}" stroke-linecap="round" d="M{x+c*40*s} {y-18*s}q{c*62*s} {4*s} {c*58*s} {-48*s}q{-c*3*s} {-30*s} {c*16*s} {-36*s}"/><path fill="none" stroke="{N}" stroke-width="{23*s}" stroke-linecap="round" d="M{x+c*40*s} {y-18*s}q{c*62*s} {4*s} {c*58*s} {-48*s}q{-c*3*s} {-30*s} {c*16*s} {-36*s}"/>
<path fill="{N}" stroke="{B}" stroke-width="{3*s}" d="M{x-34*s} {y-140*s}Q{x-44*s} {y-90*s} {x-60*s} {y-50*s}Q{x-72*s} {y-4*s} {x-38*s} {y}H{x+38*s}Q{x+72*s} {y-4*s} {x+60*s} {y-50*s}Q{x+44*s} {y-90*s} {x+34*s} {y-140*s}Z"/>
<path fill="none" stroke="{B}" stroke-width="{3*s}" stroke-linecap="round" d="M{x-20*s} {y-2*s}q{-4*s} {-34*s} {2*s} {-52*s}M{x+20*s} {y-2*s}q{4*s} {-34*s} {-2*s} {-52*s}M{x} {y-3*s}v{-34*s}"/>
<path fill="none" stroke="{collar}" stroke-width="{10*s}" stroke-linecap="round" d="M{x-34*s} {y-124*s}Q{x} {y-104*s} {x+34*s} {y-124*s}"/><circle cx="{x}" cy="{y-107*s}" r="{8*s}" fill="{O}" stroke="#8a6a1c" stroke-width="{2*s}"/>
{cabeza(x,y-166*s,s,**k)}'''
def audifonos(x,y,s=1):
    return f'''<path fill="none" stroke="#d9d4ea" stroke-width="{9*s}" stroke-linecap="round" d="M{x-58*s} {y+2*s}C{x-66*s} {y-84*s} {x+66*s} {y-84*s} {x+58*s} {y+2*s}"/><rect x="{x-72*s}" y="{y-14*s}" width="{24*s}" height="{42*s}" rx="{11*s}" fill="#8f6bd8" stroke="#d9d4ea" stroke-width="{3*s}"/><rect x="{x+48*s}" y="{y-14*s}" width="{24*s}" height="{42*s}" rx="{11*s}" fill="#8f6bd8" stroke="#d9d4ea" stroke-width="{3*s}"/><path fill="none" stroke="#d9d4ea" stroke-width="{4*s}" stroke-linecap="round" d="M{x-60*s} {y+28*s}q{4*s} {26*s} {34*s} {20*s}"/>'''
def dormido(x,y,s=1):
    return f'''<path fill="{N}" stroke="{B}" stroke-width="{3*s}" d="M{x-105*s} {y}Q{x-128*s} {y-70*s} {x-30*s} {y-88*s}Q{x+92*s} {y-96*s} {x+112*s} {y-30*s}Q{x+116*s} {y} {x+84*s} {y}Z"/>{cabeza(x-66*s,y-44*s,.82*s,dormido=True)}<path fill="none" stroke="{B}" stroke-width="{27*s}" stroke-linecap="round" d="M{x+92*s} {y-14*s}q{-54*s} {6*s} {-116*s} {-1*s}"/><path fill="none" stroke="{N}" stroke-width="{21*s}" stroke-linecap="round" d="M{x+92*s} {y-14*s}q{-54*s} {6*s} {-116*s} {-1*s}"/>'''
def huella(x,y,s,a,c='#5f5784'):
    return f'<g transform="translate({x} {y}) rotate({a}) scale({s})" fill="{c}"><ellipse cy="8" rx="13" ry="11"/><circle cx="-16" cy="-7" r="5.5"/><circle cx="-6" cy="-15" r="6"/><circle cx="6" cy="-15" r="6"/><circle cx="16" cy="-7" r="5.5"/></g>'
def luna(x,y,r): return f'<circle cx="{x}" cy="{y}" r="{r}" fill="#f3e6b8"/><g fill="#e0cf97"><circle cx="{x-r*.4}" cy="{y-r*.3}" r="{r*.16}"/><circle cx="{x+r*.45}" cy="{y-r*.5}" r="{r*.1}"/><circle cx="{x+r*.5}" cy="{y+r*.2}" r="{r*.14}"/></g>'
def estrellas(n,w,h,sem):
    g=random.Random(sem); return ''.join(f'<circle cx="{g.uniform(8,w-8):.0f}" cy="{g.uniform(8,h):.0f}" r="{g.choice([1.2,1.7,2.4])}" fill="#e9e3ff" opacity="{g.uniform(.4,.95):.2f}"/>' for _ in range(n))
def render(n,w,h,svg,e=2):
    open(D+n+'.html','w',encoding='utf-8').write(f'<style>*{{margin:0}}body{{background:transparent}}svg{{display:block}}</style><svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{svg}</svg>')
    subprocess.run([EDGE,'--headless=new','--disable-gpu','--hide-scrollbars','--default-background-color=00000000',f'--force-device-scale-factor={e}',f'--window-size={max(w,520)},{max(h,300)+100}',f'--user-data-dir={D}perfil',f'--screenshot={D}{n}.png','file:///'+D+n+'.html'],check=True,capture_output=True,timeout=50)
    i=Image.open(D+n+'.png').convert('RGBA').crop((0,0,w*e,h*e)); i.save(A+n+'.png',optimize=True); return i
render('menu',172,190,luna(90,92,74)+sentado(74,186,.72,mira=2))
render('pareja',500,246,luna(250,120,112)+estrellas(16,500,190,4)+'<path d="M30 240H470" stroke="#4b4568" stroke-width="5" stroke-linecap="round"/>'+sentado(196,238,.92,cola=-1,mira=4)+audifonos(196,238-166*.92,.92)+sentado(322,238,.8,cola=1,collar='#e58fa0',mira=-4)+huella(60,215,.7,-20)+huella(440,212,.7,20))
casas=''.join(f'<path fill="#1d1a2b" d="M{x} 720V{y}l{w/2} -{t} {w/2} {t}V720Z"/>'+''.join(f'<rect x="{x+a}" y="{y+b}" width="26" height="34" rx="3" fill="{c}"/>' for a,b,c in v) for x,y,w,t,v in[(40,500,230,90,[(50,40,O),(140,40,'#2d2942')]),(330,560,200,70,[(50,35,'#2d2942'),(120,35,O)]),(960,520,260,100,[(60,40,O),(160,40,O)]),(720,570,190,70,[(80,35,'#2d2942')])])
render('noche',1280,720,'<defs><linearGradient id="g" x2="0" y2="1"><stop stop-color="#141221"/><stop offset="1" stop-color="#3a3158"/></linearGradient></defs><rect width="1280" height="720" fill="url(#g)"/>'+estrellas(110,1280,480,9)+luna(860,250,150)+casas+'<path fill="#110f1a" d="M0 598H1280V720H0Z"/><path d="M0 598H1280" stroke="#4b4568" stroke-width="5"/>'+dormido(400,596,1.25)+sentado(790,596,1.45,cola=1,mira=-4)+sentado(1010,596,1.0,cola=1,collar='#e58fa0',mira=-5)+'<g fill="#cfc6ee" font-family="Segoe UI" font-weight="700"><text x="285" y="440" font-size="30">z</text><text x="312" y="408" font-size="42">z</text></g>',1)
i=render('icono',256,256,'<rect x="6" y="6" width="244" height="244" rx="58" fill="#453a6b"/><circle cx="128" cy="134" r="98" fill="#f3e6b8"/>'+cabeza(128,146,1.42),1)
i.save(A+'icono.ico',sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(256,256)])
