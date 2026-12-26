"""Recorta las dos ilustraciones de Lucky (de YUYUNIIIX): la cara, para el ícono de la app, y el dado, para el nombre."""
import os,base64,io
import importlib.util as H
e=H.spec_from_file_location('animales',os.path.join(os.path.dirname(os.path.abspath(__file__)),'hacer-animales.py')); a=H.module_from_spec(e); e.loader.exec_module(a)
Image,A=a.Image,a.A
from PIL import ImageDraw,ImageChops,ImageFilter
def suelto(i,m): i=i.convert('RGBA'); i.putalpha(m); return i.crop(i.getchannel('A').point(lambda v:255 if v>8 else 0).getbbox())
def dado():
    # Todo lo que queda por fuera del borde del dado se va.
    i=Image.open(A+'lucky/dado.webp').convert('RGB'); v=[(737,322),(1362,447),(1528,1280),(970,1738),(268,1482),(175,680)]
    m=Image.new('L',(i.width*2,i.height*2)); d=ImageDraw.Draw(m); v=[(x*2,y*2) for x,y in v]; d.polygon(v,fill=255); d.line(v+v[:2],fill=255,width=42,joint='curve')
    for x,y in v: d.ellipse((x-21,y-21,x+21,y+21),fill=255)
    i=suelto(i,m.resize(i.size,Image.LANCZOS)); i.thumbnail((620,620),Image.LANCZOS); i.save(A+'lucky/dado.png',optimize=True)
def cara():
    i=Image.open(A+'lucky/cara.webp').convert('RGB').resize((1000,1000),Image.LANCZOS); b=io.BytesIO(); i.save(b,'PNG')
    pelo,linea,piel,borde,crema,mancha='#8f5034','#663225','#fab983','#c87c5a','#fef3e0','#521f0f'
    L=lambda c,w,d:f'<path fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round" d="{d}"/>'
    P=lambda c,d:f'<path fill="{c}" d="{d}"/>'
    # Lo que tapaban los textos, siguiendo las líneas que se ven alrededor.
    arreglo=(P(pelo,'M302 474L262 480L236 492L222 512L197 544L215 538L240 534L250 546L217 570L186 584L200 600L226 612L300 640Z')
      +L('#0a0403',8,'M232 481L246 478')+L(linea,7,'M248 477L272 470')+L(linea,7,'M240 492L222 512')+L('#000',7,'M221 513L196 545L214 538')+L(linea,7,'M216 538L252 531')+L(linea,7,'M250 549L222 567')+L('#000',7,'M218 570L186 584Q200 601 226 611')
      +P(piel,'M312 474L266 484Q272 506 286 517L249 530L284 574L230 620L300 645L330 600L320 540Z')+L(borde,7,'M298 480L266 483Q271 506 285 517L249 530L283 573L229 619')
      +P(pelo,'M322 470L304 500L287 541L320 532Z')+L(linea,8,'M318 462L302 503L286 542L312 536')
      +f'<ellipse cx="279.500" cy="625" rx="17.500" ry="14.300" fill="{mancha}" transform="rotate(16 279.500 625)"/><ellipse cx="312" cy="591.500" rx="10" ry="8.500" fill="{mancha}"/>'
      +P(crema,'M716 262L806 246L806 290L798 338L786 362L752 368L752 358L726 356L698 330L707 306L703 288Z')+L('#689f5e',7,'M722 257L706 275L696 290')+L('#000',10,'M809 244Q810 290 798 336L789 361')+P('#8f5034','M742 362L748 361L746 372Z')+L(linea,7,'M728 359Q742 357 749 356Q748 368 744 380')
      +P(piel,'M640 700L690 690L712 706L716 740L704 772L676 796L640 803L606 796L600 740Z')+L(borde,8.5,'M700 686Q719 706 719 734Q716 764 696 782Q668 808 624 804Q608 800 597 794')
      +P(piel,'M330 780L395 780L392 812L366 814L346 806L333 796Z')+L(borde,8,'M322 789L333 801')+L('#000',8,'M334 802Q356 817 392 815'))
    i=a.render('lucky','cara',1000,1000,f'<image href="data:image/png;base64,{base64.b64encode(b.getvalue()).decode()}" width="1000" height="1000"/>'+arreglo,1).convert('RGB')
    # El fondo es blanco o verde y llega desde el borde; el contorno del personaje lo frena.
    r,v,z=i.split(); verde=ImageChops.subtract(v,r).point(lambda q:255 if q>7 else 0); claro=ImageChops.darker(ImageChops.darker(r,v),z).point(lambda q:255 if q>232 else 0)
    f=ImageChops.lighter(verde,claro); ImageDraw.Draw(f).rectangle((0,0,999,999),outline=255); ImageDraw.floodfill(f,(0,0),128)
    m=f.point(lambda q:0 if q==128 else 255)
    # Solo queda la pieza grande: fuera restos sueltos.
    ImageDraw.floodfill(m,(500,450),200); m=m.point(lambda q:255 if q==200 else 0).filter(ImageFilter.MaxFilter(3)).filter(ImageFilter.MinFilter(5)).filter(ImageFilter.GaussianBlur(.8))
    c=suelto(i,m); l=max(c.size); q=Image.new('RGBA',(l,l)); q.alpha_composite(c,((l-c.width)//2,(l-c.height)//2)); q.save(A+'lucky/cara.png',optimize=True)
    i=q.resize((256,256),Image.LANCZOS); i.save(A+'lucky/icono.png',optimize=True); i.save(A+'icono.ico',sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
if __name__=='__main__': dado(); cara()
