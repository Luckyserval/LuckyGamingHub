"""Paisajes de fondo de la ventana, uno por tema. Quedan oscurecidos hasta que el texto se lea en cualquier parte."""
import os,re,random,math
from concurrent.futures import ThreadPoolExecutor
import importlib.util as H
e=H.spec_from_file_location('animales',os.path.join(os.path.dirname(os.path.abspath(__file__)),'hacer-animales.py')); a=H.module_from_spec(e); e.loader.exec_module(a); a.PERFIL='perfil-fondo'
g,A,Image=a.g,a.A,a.Image
W,B=1280,800
def cielo(l): return a.degradado(l).replace('height="720"',f'height="{B}"')
def suelo(l): return a.dunas([(c,d.replace('V720',f'V{B}')) for c,d in l])
def nube(x,y,s,c,o=1): return g(x,y,s,f'<g fill="{c}" opacity="{o}"><path d="M-92 20C-120 20 -122 -14 -92 -16C-90 -46 -48 -54 -34 -32C-20 -66 40 -62 42 -26C66 -40 96 -22 84 -4C108 0 104 20 84 20Z"/></g><path fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" opacity="{o*.55}" d="M-70 6C-80 -10 -56 -22 -48 -8C-44 2 -56 6 -58 -1M4 -4C-8 -26 28 -40 34 -18C36 -4 18 0 16 -11"/>')
def destello(x,y,s,c): return g(x,y,s,f'<path fill="{c}" d="M0 -16Q2 -2 16 0Q2 2 0 16Q-2 2 -16 0Q-2 -2 0 -16Z"/>')
def savana(alba):
    k=dict(c=[(0,'#2d5560'),(.42,'#c79a5a'),(.7,'#f3c46c')],s='#ffe9b0',h=['#b08044','#9a6f38','#7f6a30','#5c5a28','#3f4a22'],a='#4d3f22') if alba else dict(c=[(0,'#43203a'),(.4,'#c04c34'),(.72,'#ffb74c')],s='#ffdc84',h=['#ad5a30','#8f4726','#6f3a1e','#4f2b18','#331c10'],a='#321b12')
    r=random.Random(3); tr=''.join(a.trebol(r.uniform(20,1260),r.uniform(700,785),r.uniform(.6,1.1),giro=r.uniform(-25,25),hojas=r.choice([3,4,4])) for _ in range(26)) if alba else ''
    roca='' if alba else ''.join(f'<path fill="{c}" d="{d}"/>' for c,d in((k['h'][2],'M850 600C860 540 900 520 930 530C950 480 1010 470 1040 510C1080 500 1110 540 1120 600Z'),(k['h'][3],'M930 530C960 545 970 575 965 600H1120C1110 540 1080 500 1040 510C1050 540 1040 560 1020 570C1000 545 960 530 930 530Z')))
    x=780 if alba else 420
    return cielo(k['c'])+a.sol(x,380,95,k['s'])+a.aves([(300,190),(346,170),(390,206),(980,150),(1022,172)],k['a'])+suelo([(k['h'][0],'M0 500Q200 430 430 490T900 465T1280 490V720H0Z')])+a.acacia(620,492,.5,k['h'][2])+a.acacia(1010 if alba else 230,486,.62,k['h'][2])+suelo([(k['h'][1],'M0 545Q320 505 640 540T1280 528V720H0Z')])+roca+a.acacia(190 if alba else 1180,590,1.75,k['a'])+a.acacia(1130 if alba else 690,580,1.2,k['a'])+a.pasto(600,k['h'][2],44,1)+suelo([(k['h'][2],'M0 610H1280V720H0Z')])+a.pasto(660,k['h'][3],50,2)+suelo([(k['h'][3],'M0 676H1280V720H0Z')])+tr+a.pasto(776,k['h'][4],52,5)
def desierto():
    return cielo([(0,'#231a38'),(.45,'#84445a'),(.8,'#f0a868')])+a.estrellas(120,1280,360,9)+a.sol(900,250,84,'#fbe2ac')+a.dunas_arena([(240,420,420,130,'#c98660','#94545a'),(760,440,380,110,'#c98660','#94545a'),(1180,400,360,150,'#c98660','#94545a')]).replace('V760',f'V{B}')+a.dunas_arena([(480,520,560,150,'#b06c4c','#7e464a'),(1080,540,480,140,'#b06c4c','#7e464a')]).replace('V760',f'V{B}')+a.dunas_arena([(120,620,620,150,'#8c5040','#5f353c'),(860,640,760,140,'#8c5040','#5f353c')]).replace('V760',f'V{B}')
def urbe():
    O=['#f6c945','#ffdf8a','#e8a94a','#a9c8ff']; x={}; t=open(A+'gatos/hacer.py',encoding='utf-8').read(); exec(t[:t.index("render('menu'")],x)
    return cielo([(0,'#12101f'),(.6,'#3a3060'),(1,'#7a5a8c')])+a.estrellas(150,1280,420,9)+x['luna'](930,210,92)+a.ciudad(2,B,'#473c6a',O,alto=(260,470),prob=.18)+a.ciudad(6,B,'#332b50',O,alto=(170,360),ancho=(70,140),prob=.3)+a.ciudad(12,B,'#1d192c',O,alto=(70,230),ancho=(90,170),prob=.42)
def pradera():
    # Pradera mágica: arcoíris, castillo en la montaña, casitas y manzanos.
    iris=''.join(f'<path fill="none" stroke="{c}" stroke-width="17" opacity=".85" d="M{120+17*i} 640A{470-17*i} {470-17*i} 0 0 1 {1060-17*i} 640"/>' for i,c in enumerate(('#f2707c','#f7a45c','#fbe27a','#8fd67a','#78bdf0','#b08ae0')))
    torre=lambda x,y,w,h,c:f'<path fill="#e9dcf5" d="M{x-w/2} {y}V{y-h}H{x+w/2}V{y}Z"/><path fill="#cbb6e4" d="M{x+w*.15} {y}V{y-h}H{x+w/2}V{y}Z"/><path fill="{c}" d="M{x-w*.72} {y-h}Q{x-w*.1} {y-h-w*.9} {x} {y-h-w*2.300}Q{x+w*.1} {y-h-w*.9} {x+w*.72} {y-h}Z"/><circle cx="{x}" cy="{y-h-w*2.300}" r="3.500" fill="#fbe27a"/><rect x="{x-w*.13}" y="{y-h*.75}" width="{w*.26}" height="{w*.5}" rx="{w*.13}" fill="#7a5fa8"/>'
    monte='<path fill="#a48cc8" d="M760 600L900 380L950 420L1050 230L1130 340L1180 300L1330 600Z"/><path fill="#8a72b4" d="M1050 230L1130 340L1180 300L1330 600H1080Q1120 440 1050 230Z"/><path fill="#fff" opacity=".8" d="M1050 230L1012 303L1036 292L1050 312L1070 290L1092 288Z"/>'
    casti=torre(900,440,26,70,'#b56fc4')+torre(990,440,26,84,'#b56fc4')+torre(945,440,38,110,'#8f5fc0')+torre(922,440,18,44,'#e58fc0')+torre(970,440,18,50,'#e58fc0')+'<path fill="#cbb6e4" d="M878 440H1012L996 462H892Z"/>'
    def manzano(x,y,s,sem):
        r=random.Random(sem); return g(x,y,s,'<path fill="#7a5038" d="M-11 0Q-6 -40 -12 -70H12Q6 -40 12 0Z"/><path fill="#5fae58" d="M0 -190C40 -200 72 -168 66 -136C92 -112 66 -66 32 -72C14 -56 -18 -56 -32 -72C-68 -66 -92 -112 -66 -136C-72 -170 -38 -200 0 -190Z"/><path fill="#83cc6c" d="M-52 -140C-54 -166 -28 -184 0 -176C-26 -170 -38 -156 -34 -140C-50 -128 -62 -112 -54 -98C-72 -110 -66 -132 -52 -140Z"/>'+''.join(f'<g transform="translate({r.uniform(-48,48):.0f} {-120+r.uniform(-44,34):.0f})"><circle r="8" fill="#ec5a5a"/><circle cx="-2.500" cy="-2.500" r="2.200" fill="#ffd0c8"/></g>' for _ in range(7)))
    casa=lambda x,y,s,c:g(x,y,s,f'<path fill="#f8ecd4" d="M-46 0V-50H46V0Z"/><path fill="{c}" d="M-64 -44Q-40 -56 -30 -92Q0 -108 30 -92Q40 -56 64 -44Q0 -56 -64 -44Z"/><path fill="#8f5f8c" d="M-12 0V-26Q0 -40 12 -26V0Z"/><circle cx="-28" cy="-24" r="8" fill="#fbe27a"/><circle cx="28" cy="-24" r="8" fill="#fbe27a"/><circle cy="-70" r="7" fill="#fff3c8"/>')
    r=random.Random(5); flores=''.join(g(round(r.uniform(10,1270)),round(r.uniform(690,790)),round(r.uniform(.5,1),2),''.join(f'<circle cx="{7*math.cos(k*1.257):.1f}" cy="{7*math.sin(k*1.257):.1f}" r="5" fill="{c}"/>' for k in range(5))+'<circle r="4" fill="#fbe27a"/>') for c in(r.choice(['#f7b0d0','#d8c0ff','#fff','#ffd48a']) for _ in range(46)))
    return cielo([(0,'#7fb4ec'),(.4,'#c7b8f0'),(.7,'#ffd3e0')])+iris+nube(250,190,1.3,'#fff',.9)+nube(640,110,.9,'#fff',.8)+nube(1130,150,1.1,'#fff',.85)+monte+casti+nube(800,470,.9,'#fff',.7)+nube(1190,480,1,'#fff',.7)+suelo([('#a8dca0','M0 560Q200 470 460 540T900 520T1280 550V720H0Z')])+casa(560,556,.7,'#c98ad0')+casa(700,548,.55,'#e8a07a')+suelo([('#86cc84','M0 600Q300 530 640 596T1280 570V720H0Z')])+manzano(150,640,1.1,1)+casa(420,628,1,'#7fa6e0')+manzano(1130,640,1.2,2)+manzano(960,622,.8,3)+suelo([('#64b26c','M0 660Q360 610 700 662T1280 640V720H0Z')])+flores+''.join(destello(x,y,s,'#fffbe0') for x,y,s in((420,250,1),(520,330,.6),(760,230,.8),(880,130,.7),(120,330,.7),(1240,300,.9),(330,90,.6)))
def luz(c):
    f=lambda v:((v/255+.055)/1.055)**2.4 if v/255>.04045 else v/255/12.92
    return .2126*f(c[0])+.7152*f(c[1])+.0722*f(c[2])
def fondo(t,svg):
    i=a.render(t,'fondo',W,B,svg,1.25).convert('RGB')
    m=re.search(r'clave: "'+t+r'".*?fondo: c\(0x(\w+)\).*?suave: c\(0x(\w+)\)',open(A+'../src/tema.rs',encoding='utf-8').read(),re.S); hx=lambda h:tuple(int(h[k:k+2],16) for k in(0,2,4)); base,suave=hx(m[1]),hx(m[2])
    # Los colores se conservan y solo se frena el brillo: el texto suave queda siempre con más de 4,6 de contraste.
    tope=(luz(suave)+.05)/4.9-.05; q=[(c,[base[n]*.25+c[n]*.75 for n in range(3)]) for _,c in i.getcolors(2000000)]; mayor=max(luz(b) for _,b in q); ya={}
    for c,b in q:
        l=luz(b); k=(tope*(l/mayor)**.62/l)**(1/2.25) if l>0 else 1; ya[c]=tuple(min(255,int(v*min(k,1))) for v in b)
    i.putdata([ya[c] for c in i.get_flattened_data()]); i.save(f'{A}{t}/fondo.png',optimize=True); print(t,i.size,round((luz(suave)+.05)/(max(map(luz,ya.values()))+.05),2))
if __name__=='__main__':
    with ThreadPoolExecutor(3) as x: [f.result() for f in [x.submit(fondo,t,v) for t,v in(('serval',savana(True)),('quiver',pradera()),('gatos',urbe()),('fennecs',desierto()),('chitas',savana(False)))]]
