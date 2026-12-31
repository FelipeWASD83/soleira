# Pages with a known answer for the eye that looks under a dock (peek.rs). `python tools/under-pages.py shots` takes their pictures,
# into build/under, with Edge and no window. Then: UNDER=<that folder> cargo test -p soleira-glass pages -- --ignored --nocapture
import subprocess, os
here=os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),'build','under')
os.makedirs(here,exist_ok=True)
D='background:#1f1e1d;color:#e8e6e0;'; L='background:#fff;color:#222;'
box='position:absolute;left:1220px;width:1000px;'
P={ # name: (busy, body style, html)
 'chat-dark':(1,D,f'<div style="{box}bottom:50px;height:110px;border:1px solid #3a3937;border-radius:24px;background:#2b2a28"><p style="margin:18px 22px;color:#8b8983">Escreva uma mensagem</p></div>'),
 'box-empty':(1,D,f'<div style="{box}bottom:50px;height:110px;border-radius:24px;background:#2b2a28"></div>'),
 'box-line':(1,D,f'<div style="{box}bottom:50px;height:110px;border-radius:24px;border:1px solid #35342f"></div>'),
 'box-light':(1,L,f'<div style="{box}bottom:50px;height:110px;border-radius:24px;border:1px solid #ddd"></div>'),
 'faint-text':(1,D,'<p style="position:absolute;left:1500px;bottom:80px;color:#55534f">3 arquivos alterados, nada para enviar</p>'),
 'faint-light':(1,L,'<p style="position:absolute;left:1500px;bottom:80px;color:#bbb;font-size:12px">Termos de uso</p>'),
 'one-icon':(1,D,'<svg style="position:absolute;left:1700px;bottom:90px" width="16" height="16" stroke="#aaa" fill="none" stroke-width="1.5"><circle cx="7" cy="7" r="5"/><path d="M11 11l4 4"/></svg>'),
 'code':(1,D,'<pre style="position:absolute;left:60px;bottom:0;font:14px Consolas">'+'\n'.join('    if (value > %d) { return compute(value, %d, "some longer line that goes on and on until the middle of the screen, and then more words, and more, and more, and more, and more, and more, and more"); } // note number %d about it'%(i,i,i) for i in range(12))+'</pre>'),
 'thumbs':(1,D,''.join(f'<div style="position:absolute;bottom:40px;left:{900+i*340}px;width:320px;height:180px;border-radius:12px;background:linear-gradient(120deg,#743,#247)"></div>' for i in range(5))),
 'button':(1,L,'<div style="position:absolute;left:1650px;bottom:80px;width:140px;height:40px;border-radius:8px;background:#2563eb"></div>'),
 'empty-dark':(0,D,''),'empty-light':(0,L,''),
 'gradient':(0,'background:linear-gradient(#0b1020,#2a1a40);',''),
 'glow':(0,'background:radial-gradient(circle at 50% 100%,#3b2a66,#0b0b12 60%);',''),
 'line-across':(0,D,'<div style="position:absolute;left:0;right:0;bottom:90px;height:1px;background:#444"></div>'),
 'panels':(0,D,'<div style="position:absolute;left:0;top:0;bottom:0;width:1700px;background:#262524;border-right:1px solid #3a3937"></div>'),
 'footer':(0,D,'<div style="position:absolute;left:0;right:0;bottom:0;height:88px;background:#2b2a28"></div>'),
 'scroll':(0,L,'<div style="position:absolute;right:0;top:0;bottom:0;width:14px;background:#eee"></div>'),
 'noise':(0,'','<svg width="3440" height="1440" style="position:absolute;inset:0;opacity:.05"><filter id="n"><feTurbulence baseFrequency=".8"/></filter><rect width="100%" height="100%" filter="url(#n)"/></svg>'),
 'dots':(0,'background:#141414 radial-gradient(#2a2a2a 1px,transparent 1px) 0 0/24px 24px;',''),
}
edge=r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
from PIL import Image
if __name__=='__main__':
    import sys
    ps=[]
    for i,(n,(b,s,h)) in enumerate(P.items()):
        if 'shots' not in sys.argv: break
        open(f'{here}/{n}.html','w',encoding='utf-8').write(f'<meta charset=utf-8><body style="margin:0;height:1440px;overflow:hidden;font:16px Segoe UI;{s}">{h}')
        ps.append(subprocess.Popen([edge,'--headless','--disable-gpu','--hide-scrollbars','--window-size=3440,1440',f'--user-data-dir={here}/prof{i%4}-{i}',f'--screenshot={here}/{n}.png',f'file:///{here}/{n}.html'.replace('\\','/')],stdout=-3,stderr=-3))
        if len(ps)==4: [p.wait(60) for p in ps]; ps=[]
    [p.wait(60) for p in ps]
    for n in P:
        im=Image.open(f'{here}/{n}.png').convert('RGBA').crop((0,1235,3440,1440)); im.save(f'{here}/{n}-strip.png')
        open(f'{here}/{n}.raw','wb').write(im.tobytes())
    # a dock of 760 x 62, 57 above the edge
    open(f'{here}/answers.txt','w').write(''.join(f'{n} {b} 3440 205 1340 86 2100 148\n' for n,(b,_,_) in P.items()))
    print(len(P),im.size)
