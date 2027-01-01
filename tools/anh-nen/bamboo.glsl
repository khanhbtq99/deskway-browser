// rừng tre trong sương, nhiều lớp thân tre, lớp xa chìm vào sương
float leaf(vec2 p,float s,float bl){ // một lớp lá: mỗi ô vài lá dài nhọn rủ xuống
  float m=0.; vec2 g=floor(p/s);
  for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){ vec2 c=g+vec2(float(i),float(j)); vec2 h=h22(c+s*17.); float keep=step(h21(c*1.7+s),.62);
    float a=mix(.35,1.35,h21(c+4.4))*(h.x<.5?-1.:1.); vec2 o=(c+.5+(h-.5)*.9)*s, q=p-o; q=vec2(q.x*cos(a)+q.y*sin(a),-q.x*sin(a)+q.y*cos(a)); float L=s*mix(.55,.95,h.y), t=clamp(q.y/L+.5,0.,1.), w=s*.085*sin(3.1416*pow(t,.7))+1e-5; q.x-=s*.10*(t-.5)*(t-.5);
    m=max(m,keep*(1.-smoothstep(w-bl,w+bl,abs(q.x)))*step(0.,q.y/L+.5)*step(q.y/L,.5)); }
  return m; }
vec3 wall(vec2 p, vec2 q){
  float L=u_light; float sun=exp(-dot((p-vec2(.98,.20))*vec2(.9,1.1),(p-vec2(.98,.20))*vec2(.9,1.1))*2.1);
  vec3 fogc=mix(mix(vec3(.060,.092,.108),vec3(.235,.300,.290),sun),mix(vec3(.800,.868,.870),vec3(.995,.985,.940),sun),L);
  fogc=mix(fogc,mix(vec3(.050,.070,.078),vec3(.860,.890,.850),L),smoothstep(.62,1.05,p.y)*.55);
  vec3 near=mix(vec3(.012,.026,.026),vec3(.600,.690,.610),L), lit=mix(vec3(.150,.215,.165),vec3(.865,.905,.790),L);
  vec3 c=fogc;
  for(int i=0;i<8;i++){ float f=float(i), z=f/7.; float w=mix(.030,.185,z*z), bl=mix(.0026,.0008,z)+.0045*smoothstep(.86,1.,z); float fog=mix(.90,mix(.06,.16,L),pow(z,.75));
    for(int k=-1;k<=1;k++){ float id=floor(p.x/w)+float(k); vec2 h=h22(vec2(id,f*5.3+1.)); if(h21(vec2(id,f+31.))>mix(.86,.50,z)) continue;
      float x=(id+.5+(h.x-.5)*.8)*w+(p.y-.5)*(h.y-.5)*.16+.012*sin(p.y*2.+h.x*9.)*z, r=mix(.0032,.0190,z*z)*mix(.7,1.15,h.y); float d=(p.x-x)/r;
      float seg=mix(.085,.27,z)*mix(.85,1.2,h.x), ny=fract(p.y/seg+h.y*7.), nd=min(ny,1.-ny)*seg; float rr=1.+.10*exp(-nd/(r*.35)); 
      float m=1.-smoothstep(r*rr-bl,r*rr+bl,abs(p.x-x)); if(m<=0.) continue;
      float sh=sqrt(max(1.-d*d/(rr*rr),0.)); float side=clamp(.5+.5*d*sign(.98-x),0.,1.); vec3 s=mix(near,lit,pow(side,2.2)*sh*(.35+.65*sun)+.10*sh); s*=mix(vec3(1.),mix(vec3(.9,1.,.92),vec3(.90,1.04,.88),h.x),.8);
      s*=1.-mix(.38,.17,L)*exp(-pow(nd/(r*.16),2.)); s+=lit*.16*exp(-pow((ny*seg-r*.5)/(r*.28),2.))*L; s*=.93+.14*vn(vec2(p.x*900.,p.y*14.));
      c=mix(c,mix(s,fogc,fog),m); }
    if(i>1){ float lz=mix(.040,.120,z); vec2 lp=p+vec2(f*.37,f*.21); float dens=smoothstep(.80,.02,p.y+.25*vn(p*3.+f*4.)-.10)*mix(.9,.75,z); float l=leaf(lp,lz,bl)+.0; l*=step(vn(p*4.2+f*7.7),dens*.95); vec3 s=mix(near*1.25,lit,.30+.60*sun*h21(floor(lp/lz)+f)); c=mix(c,mix(s,fogc,fog*.9),clamp(l,0.,1.)*mix(.9,.55,L)); }
    c=mix(c,fogc,.05); }
  float ray=.5+.5*sin((p.x-.98)/(p.y+.55)*13.)*sin((p.x-.98)/(p.y+.55)*29.+1.); c+=mix(vec3(.030,.040,.036),vec3(.060,.055,.035),L)*ray*sun*1.2;
  return c;
}
