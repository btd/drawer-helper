use image::*; use std::collections::BinaryHeap; use std::cmp::Reverse; use std::time::Instant;
type V=[f64;3];
fn a(p:V,q:V)->V{[p[0]+q[0],p[1]+q[1],p[2]+q[2]]} fn m(p:V,k:f64)->V{[p[0]*k,p[1]*k,p[2]*k]} fn sub(p:V,q:V)->V{a(p,m(q,-1.))}
fn dot(p:V,q:V)->f64{p[0]*q[0]+p[1]*q[1]+p[2]*q[2]} fn len(p:V)->f64{dot(p,p).sqrt()} fn n(p:V)->V{m(p,1./len(p))}
fn cap(p:V,x:V,y:V,r:f64)->f64{let d=sub(y,x);let q=sub(p,x);let h=(dot(q,d)/dot(d,d)).clamp(0.,1.);len(sub(q,m(d,h)))-r}
fn ell(p:V,c:V,r:V)->f64{let q=sub(p,c);let k=len([q[0]/r[0],q[1]/r[1],q[2]/r[2]]);(k-1.)*r[0].min(r[1]).min(r[2])}
fn boxx(p:V,c:V,b:V,r:f64)->f64{let q=sub(p,c);let d=[q[0].abs()-b[0],q[1].abs()-b[1],q[2].abs()-b[2]];len([d[0].max(0.),d[1].max(0.),d[2].max(0.)])+d[0].max(d[1]).max(d[2]).min(0.)-r}
const NAMES:[&str;9]=["ground","cloak","armour","belt","boots","face","sword","shield","hair"];
// distance and part
fn scene(p:V)->(f64,usize){let mut b=(1e9,0); let mut t=|d:f64,i|if d<b.0{b=(d,i)};
 t(ell(p,[0.,-1.05,0.],[0.95,0.12,0.95]),0);
 let w=0.35+0.42*((0.75-p[1])/1.7).clamp(0.,1.); let ang=(p[2]+0.25).atan2(p[0]); let f=0.045*(ang*11.).sin()*((0.8-p[1])/1.7).clamp(0.,1.);
 let sh=((p[0]/1.15).powi(2)+(p[2]+0.12).powi(2)).sqrt()-w-f; let shell=(sh.abs()-0.025).max(p[1]-0.72).max(-0.85-p[1]).max(p[2]-0.12)*0.6; t(shell,1);
 t(ell(p,[0.,0.38,0.05],[0.34,0.36,0.24]),2); for s in [-1.,1.]{t(ell(p,[s*0.4,0.6,0.05],[0.2,0.17,0.2]),2);t(cap(p,[s*0.45,0.5,0.08],[s*0.5,0.12,0.25],0.095),2);
  t(cap(p,[s*0.16,0.,0.08],[s*0.2,-0.45,0.12],0.13),2);t(cap(p,[s*0.2,-0.5,0.12],[s*0.21,-0.85,0.12],0.12),4);t(cap(p,[s*0.21,-0.88,0.12],[s*0.23,-0.9,0.32],0.09),4);}
 t(ell(p,[0.,0.06,0.06],[0.33,0.07,0.26]),3); t(boxx(p,[0.,0.06,0.32],[0.05,0.05,0.02],0.01),6);
 t(ell(p,[0.,0.96,0.08],[0.16,0.2,0.17]),5); t(ell(p,[0.,1.04,0.03],[0.18,0.2,0.17]).max(-(1.01-p[1]).min(p[2]-0.1)).max(-(p[2]-0.13).min(1.08-p[1])),8);
 t(boxx(p,[0.52,0.55,0.32],[0.035,0.55,0.012],0.005),6);
 t(ell(p,[-0.52,0.08,0.38],[0.24,0.32,0.06]),7); b}
fn normal(p:V)->V{let e=1e-3;n([scene([p[0]+e,p[1],p[2]]).0-scene([p[0]-e,p[1],p[2]]).0,scene([p[0],p[1]+e,p[2]]).0-scene([p[0],p[1]-e,p[2]]).0,scene([p[0],p[1],p[2]+e]).0-scene([p[0],p[1],p[2]-e]).0])}
fn render(col:[V;9],w:u32,h:u32)->(RgbImage,Vec<usize>){let mut im=RgbImage::new(w,h);let mut id=vec![99;(w*h) as usize];let l1=n([-0.5,0.9,0.8]);let l2=n([0.9,0.2,0.3]);
 for y in 0..h{for x in 0..w{let u=(x as f64-w as f64/2.)/h as f64*2.7;let v=-(y as f64-h as f64/2.)/h as f64*2.7+0.05;
  let o=[u,v,3.];let mut t=0.;let mut c=[0.16-0.05*v,0.17-0.05*v,0.2-0.05*v];
  for _ in 0..160{let p=[o[0],o[1],o[2]-t];let(d,i)=scene(p);if d<1.5e-3{let no=normal(p);let mut s=1.;let mut k=0.02;while k<1.2{let q=a(p,a(m(no,0.01),m(l1,k)));let d=scene(q).0;if d<1e-3{s=0.15;break}s=f64::min(s,12.*d/k);k+=d.max(0.015)}
   let mut ao=0.;for j in 1..5{let r=0.05*j as f64;ao+=(r-scene(a(p,m(no,r))).0)/2f64.powi(j)}let ao=(1.-3.*ao).clamp(0.15,1.);
   let hv=n(a(l1,[0.,0.,1.]));let metal=matches!(i,2|6|7);let sp=dot(no,hv).max(0.).powf(if metal{45.}else{18.})*if metal{0.9}else{0.06}*s;
   let li=(0.28+0.1*no[1])*ao+0.85*dot(no,l1).max(0.)*s; let rim=0.25*dot(no,l2).max(0.)*ao; let env=if metal{0.25*(no[1]*6.).sin().max(0.)*ao}else{0.};
   let tex=1.+0.06*((p[0]*91.).sin()*(p[1]*83.).sin()); 
   for q in 0..3{c[q]=col[i][q]*(li*tex+env)+rim*[0.7,0.85,1.][q]*(0.3*col[i][q]+0.1)+sp;} id[(y*w+x) as usize]=i;break}
   t+=d*0.8;if t>6.{break}}
  im.put_pixel(x,y,Rgb(c.map(|c|{let c=c.clamp(0.,1.);((if c<0.0031308{12.92*c}else{1.055*c.powf(1./2.4)-0.055})*255.).round() as u8})));}}(im,id)}
fn lab(p:&Rgb<u8>)->V{let l=p.0.map(|c|{let c=c as f64/255.;if c<=0.04045{c/12.92}else{((c+0.055)/1.055).powf(2.4)}});
 let x=(0.4124*l[0]+0.3576*l[1]+0.1805*l[2])/0.95047;let y=0.2126*l[0]+0.7152*l[1]+0.0722*l[2];let z=(0.0193*l[0]+0.1192*l[1]+0.9505*l[2])/1.08883;
 let f=|t:f64|if t>0.008856{t.cbrt()}else{7.787*t+16./116.};[116.*f(y)-16.,500.*(f(x)-f(y)),200.*(f(y)-f(z))]}
struct Pic{w:usize,h:usize,lab:Vec<V>}
impl Pic{fn new(i:&RgbImage)->Self{let b=imageops::blur(i,1.2);Pic{w:i.width() as usize,h:i.height() as usize,lab:b.pixels().map(lab).collect()}}
 fn near(&self,p:usize)->impl Iterator<Item=usize>{let(w,h)=(self.w,self.h);let(x,y)=(p%w,p/w);[(x>0).then(||p-1),(x+1<w).then(||p+1),(y>0).then(||p-w),(y+1<h).then(||p+w)].into_iter().flatten()}
 fn seed(&self,s:usize)->V{let(w,h)=(self.w as i64,self.h as i64);let(x,y)=(s as i64%w,s as i64/w);let mut c=[0.;3];let mut k=0.;for j in -3..=3{for i in -3..=3{let(u,v)=(x+i,y+j);if u>=0&&v>=0&&u<w&&v<h{c=a(c,self.lab[(v*w+u) as usize]);k+=1.}}}m(c,1./k)}
 // colour distance that forgives light
 fn diff(&self,p:V,q:V,l:f64)->f64{let d=sub(p,q);((d[0]*l).powi(2)+d[1]*d[1]+d[2]*d[2]).sqrt()}
 fn dist(&self,s:usize,o:&Opt)->Vec<f64>{let c=self.seed(s);let chroma=(c[1]*c[1]+c[2]*c[2]).sqrt();let lw=if chroma>12.{o.l}else{o.lg};let mut d=vec![f64::MAX;self.lab.len()];let mut q=BinaryHeap::new();d[s]=0.;q.push((Reverse(0u64),s));
  while let Some((Reverse(k),p))=q.pop(){let k=k as f64/1e3;if k>d[p]+2e-3||k>o.max*3.{continue}for z in self.near(p){let e=self.diff(self.lab[p],self.lab[z],o.e);
   let mut g=self.lab[z];if chroma>12.&&g[0]>1.{let r=(c[0]/g[0].max(8.)).clamp(0.5,2.);g[1]*=r;g[2]*=r;} let far=self.diff(g,c,lw);let n=k+e*o.ek+(far-o.free).max(0.).powi(2)*o.fk+0.004;if n<d[z]{d[z]=n;q.push((Reverse((n*1e3) as u64),z))}}}d}}
struct Opt{l:f64,lg:f64,e:f64,ek:f64,free:f64,fk:f64,max:f64}
fn mask(add:&[Vec<f64>],rem:&[Vec<f64>],o:&Opt,w:usize)->Vec<bool>{let n=add[0].len();let g=|v:&[Vec<f64>],p:usize|v.iter().map(|d|d[p]).fold(f64::MAX,f64::min);
 let mut k:Vec<bool>=(0..n).map(|p|{let x=g(add,p);x<o.max&&x<g(rem,p)}).collect();
 for r in [true,false]{for _ in 0..2{let c=k.clone();for p in w..n-w{let x=p%w;if x>0&&x+1<w{let v=[p-1,p+1,p-w,p+w].iter().filter(|q|c[**q]).count();if r&&v>=3{k[p]=true}if !r&&v<=1{k[p]=false}}}}}k}
fn iou(k:&[bool],t:&[bool])->f64{let(mut i,mut u)=(0,0);for(a,b)in k.iter().zip(t){i+=(*a&&*b) as usize;u+=(*a||*b) as usize}i as f64/u.max(1) as f64}
// the point deepest inside a set
fn deepest(s:&[bool],w:usize)->(usize,i32){let n=s.len();let mut d=vec![0i32;n];for p in 0..n{if s[p]&&p>=w&&p%w>0{d[p]=1+d[p-1].min(d[p-w])}}let mut b=(0,0);for p in(0..n).rev(){if s[p]{if p+w<n&&p%w+1<w{d[p]=d[p].min(1+d[p+1].min(d[p+w]))}else{d[p]=0}if d[p]>b.1{b=(p,d[p])}}}b}
fn over(im:&RgbImage,k:&[bool],pts:&[(usize,bool)])->RgbImage{let w=im.width() as usize;let mut o=im.clone();for p in w..k.len()-w{if k[p]&&(!k[p-1]||!k[p+1]||!k[p-w]||!k[p+w]){for q in [p,p-1,p-w]{o.put_pixel((q%w) as u32,(q/w) as u32,Rgb([255,255,255]))}}}
 for(p,ad)in pts{for j in -4i32..=4{for i in -4i32..=4{let(x,y)=((p%w) as i32+i,(p/w) as i32+j);if i*i+j*j<=16&&x>=0&&y>=0&&x<w as i32&&(y as u32)<im.height(){o.put_pixel(x as u32,y as u32,if *ad{Rgb([80,180,255])}else{Rgb([255,90,60])})}}}}o}


fn rects(k:&[bool],w:usize)->serde_json::Value{let h=k.len()/w;let mut v=vec![];for y in 0..h{let mut x=0;while x<w{if k[y*w+x]{let s=x;while x<w&&k[y*w+x]{x+=1}let f=|a:usize,b:usize|serde_json::json!([(a as f64/w as f64).min(1.),(b as f64/h as f64).min(1.)]);v.push(serde_json::json!([f(s,y),f(x,y),f(x,y+1),f(s,y+1)]))}else{x+=1}}}v.into()}
fn stroke(s:&[bool],w:usize,p:usize,depth:i32)->Vec<usize>{let h=s.len()/w;let(x,y)=((p%w) as f64,(p/w) as f64);let mut b=vec![p];for i in 0..12{let t=i as f64*std::f64::consts::PI/12.;let mut v=vec![];for g in [1.,-1.]{let mut r=0.;loop{let ok=|r:f64|{let(a,c)=(x+g*r*t.cos(),y+g*r*t.sin());a>=0.&&c>=0.&&(a as usize)<w&&(c as usize)<h&&s[c as usize*w+a as usize]};if !ok(r+(depth as f64*0.5).max(3.)){break}v.push((y+g*r*t.sin()) as usize*w+(x+g*r*t.cos()) as usize);r+=7.;if r>160.{break}}}if v.len()>b.len(){b=v}}b}

use paint_core::{reference::read_areas,photo::Picture};
// one stroke as one source: colour range of the whole stroke, brush pixels are certain
fn brush(w:usize,n:usize,pts:&[usize],r:i64)->Vec<usize>{let h=(n/w) as i64;let mut v=vec![];for p in pts{let(x,y)=((p%w) as i64,(p/w) as i64);for j in -r..=r{for i in -r..=r{let(a,b)=(x+i,y+j);if i*i+j*j<=r*r&&a>=0&&b>=0&&a<w as i64&&b<h{v.push((b*w as i64+a) as usize)}}}}v.sort();v.dedup();v}
impl Pic{fn whole(&self,s:&[usize],o:&Opt)->Vec<f64>{
  // up to 6 typical colours of the stroke
  let mut c:Vec<V>=s.iter().map(|p|self.lab[*p]).collect();c.sort_by(|a,b|a[0].total_cmp(&b[0]));let k=6.min(c.len());let cs:Vec<V>=(0..k).map(|i|c[(i*2+1)*c.len()/(2*k)]).collect();
  let mut d=vec![f64::MAX;self.lab.len()];let mut q=BinaryHeap::new();for p in s{d[*p]=0.;q.push((Reverse(0u64),*p))}
  while let Some((Reverse(k),p))=q.pop(){let k=k as f64/1e3;if k>d[p]+2e-3||k>o.max*3.{continue}for z in self.near(p){let e=self.diff(self.lab[p],self.lab[z],o.e);
   let far=cs.iter().map(|c|{let ch=c[1].hypot(c[2]);let mut g=self.lab[z];if ch>12.&&g[0]>1.{let r=(c[0]/g[0].max(8.)).clamp(0.5,2.);g[1]*=r;g[2]*=r}self.diff(g,*c,if ch>12.{o.l}else{o.lg})}).fold(f64::MAX,f64::min);
   let n=k+e*o.ek+(far-o.free).max(0.).powi(2)*o.fk+0.004;if n<d[z]{d[z]=n;q.push((Reverse((n*1e3) as u64),z))}}}d}}
fn main(){let hx=|h:u32|{[16,8,0].map(|s|{let c=((h>>s)&255) as f64/255.;if c<=0.04045{c/12.92}else{((c+0.055)/1.055).powf(2.4)}})};
 let schemes:Vec<(&str,[u32;9])>=vec![("vivid",[0x5a5648,0x4b2f9b,0x9aa0a8,0x7a4a22,0x4a2a18,0xd8a080,0xc0c4cc,0xa03020,0x5a3010]),("similar",[0x5a5648,0x7a4a2a,0x9aa0a8,0x5a3418,0x4a2a18,0xd8a080,0xb0a070,0x8a5a2a,0x3a2010]),("greys",[0x505050,0x303238,0x8a9098,0x3a3028,0x26221e,0xc89878,0xc0c4cc,0x5a6470,0x888480])];
 let data:Vec<_>=std::thread::scope(|s|schemes.into_iter().map(|(n,c)|s.spawn(move||{let(im,id)=render(c.map(hx),620,800);let f=format!("{n}.png");im.save(&f).unwrap();std::fs::write(format!("{n}.id"),id.iter().map(|i|*i as u8).collect::<Vec<_>>()).unwrap();(Pic::new(&im),id,Picture::open(std::path::Path::new(&f)).unwrap())})).collect::<Vec<_>>().into_iter().map(|h|h.join().unwrap()).collect());
 // variant: whole stroke?, brush radius, max add, factor for take away, edge weight
 let vars:Vec<(&str,bool,i64,f64,f64,f64,f64)>=vec![("whole 8 .5",true,5,8.,0.5,0.9,9.),("whole 6 .5",true,5,6.,0.5,0.9,9.),("whole 10 .5",true,5,10.,0.5,0.9,9.)];
 let data=&data;let out:Vec<String>=std::thread::scope(|s|vars.into_iter().map(|(nm,wh,r,mx,rf,ek,fr)|s.spawn(move||{let o=Opt{l:0.12,lg:0.45,e:0.35,ek,free:fr,fk:0.006,max:mx};let mut sum=[[0f64;4];4];let mut slow=0f64;
  for(pic,id,p) in data{let w=pic.w;let n=id.len();let rd=|k:&[bool]|{let v:Vec<Vec<Vec<f64>>>=serde_json::from_value(rects(k,w)).unwrap();read_areas(p,&[("a",&v)]).remove(0).ok()};
   for part in 1..9{let t:Vec<bool>=id.iter().map(|i|*i==part).collect();if t.iter().filter(|x|**x).count()<300{continue}let want=rd(&t).unwrap();let(mut ad,mut re)=(vec![f64::MAX;n],vec![f64::MAX;n]);let mut sure=vec![0i8;n];let(mut s,mut add)=(t.clone(),true);
    for c in 0..5{let(q,d)=deepest(&s,w);if d>=2{let tm=Instant::now();let line=stroke(&s,w,q,d);let b=if r>0{brush(w,n,&line,r.min(d as i64/2))}else{line.clone()};let ds=if wh{vec![pic.whole(&b,&o)]}else{line.iter().map(|q|pic.dist(*q,&o)).collect()};slow=slow.max(tm.elapsed().as_secs_f64());let to=if add{&mut ad}else{&mut re};for d in ds{for(a,b)in to.iter_mut().zip(d){*a=a.min(b)}}if r>0{for q in b{sure[q]=if add{1}else{-1}}}}
     let lim=o.max*rf;let mut k:Vec<bool>=(0..n).map(|p|ad[p]<o.max&&!(re[p]<ad[p]&&re[p]<lim)).collect();
     for r in [true,false]{for _ in 0..2{let c=k.clone();for p in w..n-w{let v=[p-1,p+1,p-w,p+w].iter().filter(|q|c[**q]).count();if r&&v>=3{k[p]=true}if !r&&v<=1{k[p]=false}}}}
     for p in 0..n{if sure[p]!=0{k[p]=sure[p]>0}}
     let miss:Vec<bool>=k.iter().zip(&t).map(|(a,b)|!a&&*b).collect();let much:Vec<bool>=k.iter().zip(&t).map(|(a,b)|*a&&!b).collect();if deepest(&miss,w).1>=deepest(&much,w).1{s=miss;add=true}else{s=much;add=false}
     if let Some(z)=[0,1,2,4].iter().position(|x|*x==c){sum[z][0]+=iou(&k,&t);let g=rd(&k);for(a,b)in [(want.shadow,g.as_ref().and_then(|g|g.shadow)),(Some(want.base),g.as_ref().map(|g|g.base)),(want.highlight,g.as_ref().and_then(|g|g.highlight))]{if let Some(a)=a{sum[z][1]+=1.;if let Some(b)=b{let d=paint_core::colour::delta_e(a.colour,b.colour);if d<3.{sum[z][2]+=1.}if d<5.{sum[z][3]+=1.}}}}}}}}
  let mut l=format!("{nm:15}");for z in sum{l+=&format!(" | {:.2} {:.0}% {:.0}%",z[0]/21.,z[2]/z[1]*100.,z[3]/z[1]*100.)}l+&format!("  slowest {:.0} ms",slow*1e3)})).collect::<Vec<_>>().into_iter().map(|h|h.join().unwrap()).collect());
 println!("strokes 1 | 2 | 3 | 5: mean IoU, tones within 3, within 5");for l in out{println!("{l}")}}
