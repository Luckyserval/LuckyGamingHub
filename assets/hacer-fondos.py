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
def luz(c):
    f=lambda v:((v/255+.055)/1.055)**2.4 if v/255>.04045 else v/255/12.92
    return .2126*f(c[0])+.7152*f(c[1])+.0722*f(c[2])
def fondo(t,svg):
    i=a.render(t,'fondo',W,B,svg,1.25).convert('RGB')
    m=re.search(r'clave: "'+t+r'".*?fondo: c\(0x(\w+)\).*?suave: c\(0x(\w+)\)',''.join(open(r,encoding='utf-8').read() for r in(A+'../src/tema.rs',A+'quiver/tema.rs') if os.path.exists(r)),re.S); hx=lambda h:tuple(int(h[k:k+2],16) for k in(0,2,4)); base,suave=hx(m[1]),hx(m[2])
    # Los colores se conservan y solo se frena el brillo: el texto suave queda siempre con más de 4,6 de contraste.
    tope=(luz(suave)+.05)/4.9-.05; q=[(c,[base[n]*.25+c[n]*.75 for n in range(3)]) for _,c in i.getcolors(2000000)]; mayor=max(luz(b) for _,b in q); ya={}
    for c,b in q:
        l=luz(b); k=(tope*(l/mayor)**.62/l)**(1/2.25) if l>0 else 1; ya[c]=tuple(min(255,int(v*min(k,1))) for v in b)
    i.putdata([ya[c] for c in i.get_flattened_data()]); i.save(f'{A}{t}/fondo.png',optimize=True); print(t,i.size,round((luz(suave)+.05)/(max(map(luz,ya.values()))+.05),2))
if __name__=='__main__':
    privado=A+'quiver/pradera.py'
    if os.path.exists(privado): exec(open(privado,encoding='utf-8').read()); fondo('quiver',pradera())
    with ThreadPoolExecutor(3) as x: [f.result() for f in [x.submit(fondo,t,v) for t,v in(('serval',savana(True)),('gatos',urbe()),('fennecs',desierto()),('chitas',savana(False)))]]
