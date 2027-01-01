// mặt nước nhìn chếch xuống, phản chiếu trời. Vẽ hoàn toàn bằng công thức.
vec3 sky(vec3 r){
  float e=clamp(r.y,0.,1.); float az=dot(normalize(r.xz),normalize(vec2(.55,1.)));
  if(u_light>.5){
    vec3 hor=mix(vec3(1.,.900,.862),vec3(1.,.800,.760),smoothstep(.2,1.,az)), mid=vec3(.900,.905,.965), zen=vec3(.560,.735,.930);
    vec3 c=mix(hor,mid,smoothstep(.10,.46,e)); c=mix(c,zen,smoothstep(.40,.95,e));
    return c+vec3(.10,.08,.05)*exp(-pow((e-.34)/.10,2.))*smoothstep(.55,1.,az);
  }
  vec3 hor=mix(vec3(.210,.235,.360),vec3(.520,.400,.440),smoothstep(.3,1.,az)), mid=vec3(.130,.190,.330), zen=vec3(.040,.066,.130);
  vec3 c=mix(hor,mid,smoothstep(.08,.40,e)); return mix(c,zen,smoothstep(.34,.92,e));
}
vec2 waves(vec2 p,float foot){ // đạo hàm độ cao
  vec2 g=vec2(0.); p+=.16*vec2(vn(p*.8)-.5,vn(p*.8+9.)-.5)*2.;
  float lam=3.4;
  for(int i=0;i<30;i++){ float f=float(i), a=(h21(vec2(f,3.))-.5)*2.5+.5*sin(f*1.7); vec2 d=vec2(sin(a),cos(a)); float k=6.2832/lam, ph=dot(p,d)*k+h21(vec2(f,8.))*6.28;
    float w=(1.-smoothstep(.20,.55,foot/lam))*(.45+.9*vn(p*.55/max(lam,.4)+f*3.1)); float s=sin(ph); g+=d*w*cos(ph)*(1.+.55*s)*u_k; lam*=.885; }
  return g;
}
vec3 wall(vec2 p, vec2 q){
  vec3 ro=vec3(0.,1.35,0.); vec2 uv=vec2(p.x-.80,.5-p.y);
  float pt=-.74; vec3 f=vec3(0.,sin(pt),cos(pt)), u=vec3(0.,cos(pt),-sin(pt)); vec3 rd=normalize(f*1.25+vec3(1.,0.,0.)*uv.x+u*uv.y);
  float t=ro.y/max(-rd.y,.02); vec2 x=(ro+rd*t).xz; float foot=t*.0016/max(-rd.y,.1);
  vec2 g=waves(x*1.0+vec2(3.,1.),foot); vec3 n=normalize(vec3(-g.x,1.,-g.y));
  vec3 r=reflect(rd,n); r.y=abs(r.y); float co=clamp(dot(-rd,n),0.,1.), fr=.04+.96*pow(1.-co,5.);
  vec3 body=u_light>.5?mix(vec3(.620,.780,.900),vec3(.930,.830,.850),smoothstep(.2,1.3,p.y+.25*p.x-.25)):mix(vec3(.034,.060,.112),vec3(.058,.056,.098),smoothstep(.2,1.3,p.y+.25*p.x-.25));
  vec3 s=sky(r); float m=u_light>.5?.34+.66*clamp(fr*3.2,0.,1.):.30+.70*clamp(fr*3.2,0.,1.);
  // sườn sóng đón sáng, sườn kia khuất: nét chuyển mềm ở vùng nước gần
  float l=dot(g,normalize(vec2(-.55,-.83)))*(1.-smoothstep(.30,.75,fr*3.2)); vec3 o=mix(body,s,m);
  float up=smoothstep(.015,.30,l), dn=smoothstep(.015,.30,-l);
  return u_light>.5?mix(mix(o,vec3(.985,.950,.960),up*.62),vec3(.520,.705,.900),dn*.42):mix(mix(o,vec3(.185,.215,.350),up*.72),vec3(.014,.026,.060),dn*.55);
}
