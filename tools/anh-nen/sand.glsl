float hgt(vec2 p){ vec2 w=p+.55*vec2(vn(p*.45+2.),vn(p*.45+7.)); float a=w.x*.55+w.y*.95+.7*vn(w*.55+4.); float s=fract(a*.95), r=s<.72?smoothstep(0.,1.,s/.72):1.-smoothstep(0.,1.,(s-.72)/.28); return r*.34*(.55+.8*vn(w*.38+11.))+.10*vn(p*1.3); }
float rip(vec2 p){ vec2 w=p+.10*vec2(vn(p*2.2),vn(p*2.2+5.)); return sin(w.y*46.+w.x*17.+2.6*vn(p*3.)); }
vec3 wall(vec2 p, vec2 q){
  vec3 ro=vec3(1.,2.3,-1.6); vec2 uv=vec2(p.x-.80,.5-p.y); float pt=-.66; vec3 f=vec3(0.,sin(pt),cos(pt)),u=vec3(0.,cos(pt),-sin(pt)); vec3 rd=normalize(f*1.35+vec3(1.,0.,0.)*uv.x+u*uv.y);
  float t=1.2; for(int i=0;i<90;i++){ vec3 x=ro+rd*t; float d=x.y-hgt(x.xz); if(d<.0006*t) break; t+=d*.42; }
  vec3 x=ro+rd*t; float e=.004; vec2 g=vec2(hgt(x.xz+vec2(e,0.))-hgt(x.xz-vec2(e,0.)),hgt(x.xz+vec2(0.,e))-hgt(x.xz-vec2(0.,e)))/(2.*e);
  float sl=length(g), ra=exp(-t*.16)*(1.-smoothstep(.5,1.1,sl))*.085; g+=ra*vec2(rip(x.xz+vec2(e,0.))-rip(x.xz-vec2(e,0.)),rip(x.xz+vec2(0.,e))-rip(x.xz-vec2(0.,e)))/(2.*e)*.06*u_k;
  vec3 n=normalize(vec3(-g.x,1.,-g.y)), L=normalize(vec3(-.62,.50,-.34)); float df=clamp(dot(n,L),0.,1.), sh=1.; float s=.03; for(int i=0;i<36;i++){ vec3 y=x+L*s; float d=y.y-hgt(y.xz); sh=min(sh,clamp(.5+.5*d/(.05*s),0.,1.)); s+=clamp(d*.5,.02,.12); }
  sh=sh*sh*(3.-2.*sh); float amb=.5+.5*n.y, li=df*sh;
  float fog=1.-exp(-t*.10);
  if(u_light>.5){ vec3 c=mix(vec3(.700,.775,.900),vec3(.800,.850,.945),amb*amb); c=mix(c,vec3(1.,.900,.868),smoothstep(0.,.85,li)); c=mix(c,vec3(1.,.968,.950),smoothstep(.70,1.,li)*.7); return mix(c,vec3(.900,.945,.995),fog*.55); }
  vec3 c=mix(vec3(.022,.034,.066),vec3(.040,.060,.110),amb*amb); c=mix(c,vec3(.165,.190,.290),smoothstep(0.,.9,li)*.9); c=mix(c,vec3(.300,.265,.330),smoothstep(.72,1.,li)*.55); return mix(c,vec3(.090,.125,.215),fog*.6); }
