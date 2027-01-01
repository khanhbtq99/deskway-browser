# Băng ở hai đầu tab ngủ: tinh thể mọc từ mép vào, nhánh không đè nhau (như sương giá trên cửa kính). Vẽ bằng mã, không lấy ảnh của ai.
import random,math,os
from PIL import Image, ImageDraw, ImageFilter
import numpy as np
H,S,K,W,GAP=36,2,4,96,120   # GAP: khoảng trống giữa hai nửa, để mỗi nửa tab chỉ thấy phần của mình
def half(seed):
    r=random.Random(seed); u=S*K; im=Image.new('L',(W*u,H*u),0); d=ImageDraw.Draw(im)
    G=4; occ=np.zeros((H*G+8*G,(W+4)*G),bool)
    def free(x,y):
        i,j=int((y+4)*G),int((x+2)*G)
        return 0<=i<occ.shape[0] and 0<=j<occ.shape[1] and not occ[i,j]
    todo=[]
    def grow(x,y,a,l,w,dep):
        pts=[(x,y)]; step=.5; n=int(l/step); own=[]; bend=r.uniform(-.012,.012)
        for i in range(n):
            a+=bend+r.uniform(-.03,.03); nx,ny=x+math.cos(a)*step,y+math.sin(a)*step
            if i>3 and not all(free(nx+math.cos(a+b)*.9,ny+math.sin(a+b)*.9) for b in (-.5,0,.5)): break
            x,y=nx,ny; pts.append((x,y)); own.append((x,y,a,i/n))
        for px,py in pts[:-1]:
            i,j=int((py+4)*G),int((px+2)*G)
            if 0<=i<occ.shape[0] and 0<=j<occ.shape[1]: occ[i,j]=True
        L=len(pts)
        for i in range(L-1):
            t=1-i/max(1,n); d.line([(pts[i][0]*u,pts[i][1]*u),(pts[i+1][0]*u,pts[i+1][1]*u)],fill=int(255*(.45+.55*t)*(1,.82,.62)[dep]),width=max(1,round(w*(.3+.7*t)*u)))
        if dep<2:
            gap=(3.0,1.9)[dep]; k=r.uniform(.5,1)*gap/step
            while k<len(own)-2:
                x,y,a,t=own[int(k)]
                for s in (-1,1):
                    if r.random()<.9: todo.append((x+math.cos(a+s)*.5,y+math.sin(a+s)*.5,a+s*r.uniform(.72,.95),(l*(1-t)*.42+2)*r.uniform(.6,1.1)*(1,.55)[dep],w*.66,dep+1))
                k+=gap/step*r.uniform(.75,1.3)
    ys=[r.uniform(1,6),r.uniform(10,15),r.uniform(20,25),r.uniform(30,35)]; r.shuffle(ys)
    for q,y in enumerate(ys): grow(-1,y,r.uniform(-.28,.28)+(18-y)*.006,(r.uniform(44,58),r.uniform(26,38),r.uniform(16,26),r.uniform(12,20))[q],.95,0)
    for q in range(4): # mọc từ mép trên, mép dưới
        x=r.uniform(6,40); b=r.random()<.5; grow(x,-1 if b else H+1,(1 if b else -1)*r.uniform(.7,1.1),r.uniform(6,13),.7,1)
    while todo:
        nxt=todo[:]; todo.clear(); r.shuffle(nxt)
        for b in nxt: grow(*b)
    a=np.asarray(im.resize((W*S,H*S),Image.LANCZOS)).astype(float)/255; x=np.arange(W*S)/S
    a*=np.clip(1.25-x/64,0,1)
    rng=np.random.default_rng(seed); n=Image.fromarray((rng.random((H*S,W*S))*255).astype('uint8')).filter(ImageFilter.GaussianBlur(.7)); n=np.clip((np.asarray(n).astype(float)/255-.5)*4+.5,0,1)
    return np.clip(a+n*.30*np.clip(1-x/26,0,1)**1.5,0,1)
out=[]
for mode,c,k in (('dark',(232,243,255),.78),('light',(66,106,152),.58)):
    sheet=np.zeros((H*S*4,(2*W+GAP)*S,4),'uint8')
    for i in range(4):
        for j,a in ((0,half(3+i*7)),(1,half(41+i*5)[:,::-1])):
            x0=j*(W+GAP)*S; b=sheet[i*H*S:(i+1)*H*S,x0:x0+W*S]; b[...,:3]=c; b[...,3]=(a*255*k).astype('uint8')
    p=os.path.join(os.path.dirname(__file__),'../../ui/pics',f'ice-{mode}.webp'); im=Image.fromarray(sheet,'RGBA'); im.save(p,'WEBP',quality=60,alpha_quality=75,method=6); print(mode,os.path.getsize(p))
