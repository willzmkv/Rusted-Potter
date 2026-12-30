#!/usr/bin/env python3
"""Draws the signs of the spells and things (SVG, 512 square) for the HUD: python3 tools/icons/signs.py rust/crates/hp2-ui/assets/signs
All of it is drawn here, after the look of the game's own signs; nothing is taken from its files. Needs fontTools."""
import sys
D=sys.argv[1]
def rad(cx,cy,r,*st): return f'<radialGradient id="g" gradientUnits="userSpaceOnUse" cx="{cx}" cy="{cy}" r="{r}">'+stops(st)+'</radialGradient>'
def lin(x1,y1,x2,y2,*st): return f'<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}">'+stops(st)+'</linearGradient>'
def stops(st): return ''.join(f'<stop offset="{o}" stop-color="{c}"/>' for o,c in st)
INK='#050302'
def ink(d,w=30): return f'<path d="{d}" fill="{INK}" stroke="{INK}" stroke-width="{w}" stroke-linejoin="round" fill-rule="evenodd"/>'
def fill(d,p='url(#g)'): return f'<path d="{d}" fill="{p}" fill-rule="evenodd"/>'
def line(d,w,c=INK): return f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>'
def save(n,defs,body): open(f'{D}/{n}.svg','w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">\n<defs>{defs}</defs>\n{body}\n</svg>\n')
def simple(n,g,*ds,over=''): save(n,g,'\n'.join([ink(d) for d in ds]+[fill(d) for d in ds]+([over] if over else [])))

simple('flipendo',rad(345,365,340,(0,'#00B2BC'),(.45,'#048A92'),(1,'#0A5E62')),
 'M202 64Q204 45 224 45Q239 46 245 66L270 146L320 272Q335 300 358 305Q384 292 392 250Q401 215 438 213Q474 214 471 233Q440 264 428 312Q414 352 412 408Q406 434 380 442L272 478Q202 493 166 480Q126 436 78 335Q112 288 162 255Q206 230 243 208L214 118Z',
 'M55 160Q63 154 69 168L105 274L76 308Q40 262 40 216Q42 182 55 160Z',
 'M80 131Q98 92 114 94Q121 98 124 116L140 176L164 232L126 260L100 206Z',
 'M137 87Q152 58 172 60Q180 62 183 78L194 122L221 212L183 229L154 158Z',
 over=line('M330 290Q258 282 257 334L257 390',15))
simple('lumos',rad(268,258,240,(0,'#B2EE8C'),(.42,'#A2E25C'),(.62,'#86CC22'),(1,'#64AC04')),
 'M202 56Q244 36 287 42Q296 58 294 112L291 178Q302 196 320 194L334 160L360 88Q370 68 396 84Q432 112 456 156Q442 170 372 202Q340 216 346 242L386 243Q440 228 484 230Q494 264 489 303Q458 312 386 288Q350 282 352 306L456 386Q432 428 389 459Q378 448 366 410L334 344Q312 342 308 362L303 491Q262 497 222 490L254 366Q250 352 232 350L188 294Q180 288 160 298L65 328Q40 292 42 252L130 250Q186 254 192 240Q194 226 182 220L62 182Q84 134 116 119Q162 118 196 150L234 186Q252 192 256 178Q244 116 202 56Z',
 over=ink('M247 267L265 291L130 440L92 403Z',28)+fill('M247 267L265 291L130 440L92 403Z','#FFFFFF'))
simple('diffindo',lin(110,480,400,70,(0,'#CE5CBA'),(.45,'#9A3C90'),(.8,'#632566'),(1,'#521E56')),
 'M72 174Q150 156 238 179Q302 190 311 205Q292 226 200 250L50 303Q41 244 52 196Q58 178 72 174Z',
 'M290 112Q295 62 347 62Q404 68 405 120Q400 160 380 186Q352 226 346 300Q312 402 268 484Q264 491 250 491Q198 488 158 458L256 322Q316 250 322 190Q292 152 290 112ZM319 114Q328 138 348 139Q370 138 369 121Q362 97 341 96Q322 98 319 114Z',
 'M371 201Q398 190 430 200Q486 216 487 262Q484 306 432 318Q388 312 371 270Q360 232 371 201ZM408 226Q399 252 416 275Q428 286 440 268Q446 244 434 228Q420 216 408 226Z')
S0='M115 112Q196 126 258 86L290 88Q340 165 455 200Q444 256 402 315Q344 428 205 467L180 452Q92 352 98 222Z'
save('expelliarmus',rad(205,292,300,(0,'#F4E128'),(.3,'#EDB424'),(.58,'#E28E1E'),(1,'#C87222')),
 fill('M108 76Q190 112 262 72Q286 58 294 34Q318 132 490 182Q482 272 420 346Q350 450 214 496Q162 482 120 402Q64 292 75 180Q90 120 108 76Z',INK)+fill(S0)+line('M274 72Q230 214 219 278Q204 372 196 478',24)+line('M82 236L216 284L424 328',21))
simple('skurge',rad(275,218,250,(0,'#2CB048'),(.32,'#4CC440'),(.62,'#8FDB26'),(1,'#A9E51C')),
 'M222 46Q262 20 310 36Q326 50 311 76Q298 100 305 118Q320 136 346 128Q366 98 396 95Q456 106 470 178Q466 199 440 193Q384 194 365 216Q354 246 376 262Q456 286 475 336Q480 402 430 410Q390 396 365 340Q336 284 305 282Q292 290 297 330Q326 400 315 450Q300 497 248 497Q190 490 187 430Q194 390 225 350Q246 312 248 268Q232 248 190 262Q178 242 188 222Q156 216 156 200L176 181L160 155L88 149Q68 132 85 110Q106 78 130 76Q160 84 180 112Q216 124 222 104Z',
 'M160 238Q124 250 76 282Q38 320 40 362Q56 418 100 418Q150 402 150 350Q146 310 125 290Q130 264 160 238Z')
simple('avifors',lin(90,440,450,120,(0,'#34C0B4'),(.35,'#36A0B4'),(.62,'#4478C0'),(1,'#5046BC')),
 'M208 99Q262 90 310 88Q350 66 400 82Q446 96 470 150Q494 210 485 276Q484 332 470 358Q428 350 385 305Q366 286 358 270Q366 304 388 342L352 378Q310 340 283 280Q290 332 323 405L298 432Q250 400 208 300Q216 354 272 455Q266 480 245 485Q160 430 116 305Q120 392 172 465Q164 474 140 455Q50 390 45 282L46 216Q55 188 80 187Q220 184 290 195Q340 203 373 205Q350 136 270 115Q236 108 208 99Z',
 over=fill('M347 101Q370 91 392 104Q380 117 364 111Z',INK))
simple('incendio',rad(292,352,300,(0,'#4430DA'),(.4,'#5A1EEC'),(.75,'#7F04FC'),(1,'#9400FF')),
 'M340 85Q376 112 372 190Q374 232 338 275Q400 270 440 216Q452 190 452 165Q470 196 455 240Q430 292 382 325Q386 352 430 358Q450 358 462 350Q455 402 410 430Q370 460 325 475Q346 440 343 400Q310 430 275 420Q236 390 245 340Q254 302 278 283Q210 298 185 345Q164 402 188 466Q120 446 75 380Q34 312 45 230Q60 254 70 285Q100 320 155 325Q138 266 165 230Q190 200 250 190Q328 160 340 85Z',
 'M265 68Q269 106 235 122Q182 136 145 148Q164 100 215 92Q246 88 265 68Z')
simple('alohomora',lin(70,350,460,200,(0,'#F6E01C'),(.4,'#EAC020'),(.75,'#DC9020'),(1,'#D07024')),
 'M42 228L285 190Q300 184 302 160Q306 88 350 62Q400 58 440 120Q480 190 450 290Q430 336 390 330Q344 318 322 268L240 287L262 348Q250 362 234 365L206 304Q180 298 146 322L186 420Q160 438 130 445ZM366 160Q386 148 400 170Q416 200 408 224Q396 242 382 226Q356 196 366 160Z')
big=lambda s,k,cx,cy:f'<g transform="translate(256 256) scale({k}) translate({-cx} {-cy})">{s}</g>'
B='M210 92Q256 70 316 90Q386 130 383 200Q366 270 290 330Q226 368 217 386L233 402L229 422L190 416Q178 400 206 382Q206 366 170 296Q144 230 155 170Q166 114 210 92Z'
save('balloons',lin(152,190,384,230,(0,'#FFEE20'),(.2,'#FFD81C'),(.5,'#EDAE1E'),(.75,'#A67E1C'),(1,'#5A3C0C'))+'<radialGradient id="h"><stop offset="0" stop-color="#FCFF9A"/><stop offset=".5" stop-color="#F6F65A" stop-opacity=".75"/><stop offset="1" stop-color="#FFE020" stop-opacity="0"/></radialGradient><clipPath id="c"><path d="'+B+'"/></clipPath>',
 big(ink(B,28)+fill(B)+'<g clip-path="url(#c)"><ellipse cx="226" cy="194" rx="30" ry="86" transform="rotate(12 226 194)" fill="url(#h)"/>'+line('M352 122Q384 176 372 218Q356 262 322 296',15,'#F6E3B4')+line('M196 392L212 414',12,'#FFE83C')+'</g>',1.28,268,250))
save('pellets','<linearGradient id="g" x1="0" y1=".25" x2="1" y2=".7"><stop offset="0" stop-color="#FF9FD6"/><stop offset=".3" stop-color="#C46AA2"/><stop offset=".62" stop-color="#8A4676"/><stop offset="1" stop-color="#2E1424"/></linearGradient><linearGradient id="k" x1="0" y1=".2" x2="1" y2=".8"><stop offset="0" stop-color="#5E1640"/><stop offset=".6" stop-color="#7E3262"/><stop offset="1" stop-color="#A4608C"/></linearGradient><radialGradient id="m" cx=".45" cy=".5" r=".55"><stop offset="0" stop-color="#FFA49C"/><stop offset=".45" stop-color="#FF4468"/><stop offset="1" stop-color="#C80838"/></radialGradient>',
 big('<circle cx="275" cy="257" r="152" fill="'+INK+'"/><circle cx="275" cy="257" r="138" fill="url(#g)"/>'
 +''.join(f'<path d="M275 257L275 119" transform="rotate({a} 275 257)" stroke="#4A1838" stroke-opacity=".5" stroke-width="7"/>' for a in (24,72,118,162,205,250,296,340))
 +'<path d="M150 210Q166 160 212 134Q190 178 172 226Z" fill="#FFB4E0" fill-opacity=".75"/><circle cx="266" cy="250" r="84" fill="url(#k)"/><circle cx="246" cy="242" r="43" fill="url(#m)"/><ellipse cx="238" cy="232" rx="15" ry="11" fill="#FFC8BE" fill-opacity=".8"/>',1.44,275,257))
def broom(n,arrow,g):
    H='M196 338L402 112Q412 98 418 112L414 136L214 352Z'
    T='M78 407Q84 382 118 350Q146 326 188 318L207 344Q200 372 168 392Q150 406 134 407Z'
    Y='M190 316Q206 308 212 330L222 372Q214 378 208 366L196 340Z'
    save(n,g+'<linearGradient id="w" gradientUnits="userSpaceOnUse" x1="290" y1="210" x2="310" y2="230"><stop offset="0" stop-color="#A8381A"/><stop offset="1" stop-color="#4C0C06"/></linearGradient><linearGradient id="t" gradientUnits="userSpaceOnUse" x1="110" y1="340" x2="160" y2="410"><stop offset="0" stop-color="#FF8440"/><stop offset=".6" stop-color="#F0602A"/><stop offset="1" stop-color="#B83E18"/></linearGradient>',
     big(ink(H)+ink(T)+ink(Y)+fill(H,'url(#w)')+fill(T,'url(#t)')+line('M100 398Q132 362 186 336M130 402Q160 378 194 346',5,'#8E2C12')+fill(Y,'#FFC42A')+ink(arrow)+fill(arrow),1.2,250,258))
broom('broom','M137 158Q178 122 250 120L262 122L257 140Q360 180 383 290Q340 338 290 365Q281 350 282 326Q276 236 202 209Q180 214 165 238Q140 202 137 158Z',rad(300,230,200,(0,'#10E428'),(.5,'#06C01A'),(1,'#029A10')))
broom('land','M210 121Q262 114 320 165Q358 210 358 247L384 233Q382 318 345 360Q300 356 264 330L296 312Q290 240 212 226L135 214Q164 158 210 121Z',rad(290,215,190,(0,'#EE3C06'),(.5,'#D41A04'),(1,'#A00404')))
P='M206 176V214Q132 246 132 334Q134 444 240 448Q344 444 346 334Q346 246 274 214V176L278 134Q280 124 268 112L244 62Q238 50 232 62L208 112Q196 124 200 134Z'
save('potion',lin(150,250,330,420,(0,'#6E2A86'),(.4,'#520A70'),(.75,'#6A1C8A'),(1,'#8C66A0'))+'<linearGradient id="s" x1="0" x2="1"><stop offset="0" stop-color="#6E6C72"/><stop offset=".55" stop-color="#F6F4F6"/><stop offset="1" stop-color="#5C5A60"/></linearGradient><linearGradient id="f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#D2CCDA"/><stop offset="1" stop-color="#6C6870"/></linearGradient><clipPath id="c"><path d="'+P+'"/></clipPath>',
 big(ink(P,28)+fill(P)+'<g clip-path="url(#c)"><path d="M190 40H290V206H190Z" fill="url(#s)"/><path d="M200 144H280M202 168H278M202 190H278" stroke="#3E3C42" stroke-width="7"/><path d="M120 366Q146 352 158 380Q176 412 196 396Q204 380 194 370Q222 362 232 388Q230 408 240 414Q262 378 286 364Q296 346 280 338Q300 332 300 356Q292 384 272 392Q290 410 312 392Q320 372 314 350Q340 340 356 372V460H120Z" fill="url(#f)"/><ellipse cx="258" cy="288" rx="19" ry="34" transform="rotate(-14 258 288)" fill="#A66CB8" fill-opacity=".7"/><ellipse cx="172" cy="290" rx="12" ry="34" transform="rotate(24 172 290)" fill="#A66CB8" fill-opacity=".35"/></g>',1.12,239,250))
# Gryffindor's sword, upright about x = 0 and turned as one piece; its ornament drawn after the film's sword.
import glob,math
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
def mir(d): return f'<g>{d}</g><g transform="scale(-1 1)">{d}</g>'
def letters(text,y,step,size,font):
    f=TTFont(font);gs=f.getGlyphSet();cm=f.getBestCmap();k=size/f['OS/2'].sCapHeight;out=''
    for c in text:
        if c==' ': y+=step*.8;continue
        if c=='I': out+=f'M-3 {y+9:.0f}H3V{y+size:.0f}H-3ZM0 {y-3:.0f}l4.5 4.5l-4.5 4.5l-4.5 -4.5z';y+=step;continue
        g=gs[cm[ord(c)]];pen=SVGPathPen(gs,lambda v:('%.1f'%v));g.draw(TransformPen(pen,(k,0,0,-k,-g.width*k/2,y+size)))
        out+=pen.getCommands()+(f'M0 {y+size/2-4:.0f}l4 4l-4 4l-4 -4z' if c=='O' else '');y+=step
    return out
SV,DK,LT,MD='url(#v)','#1E1F1A','#E4E2D7','#A3A194'
F=lambda d,c=LT:f'<path d="{d}" fill="{c}"/>'
L=lambda d,w=2.5,c=LT:f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>'
def rose(x,y,r):
    p=''.join(f'<ellipse cx="{x+r*.5*math.sin(a):.1f}" cy="{y-r*.5*math.cos(a):.1f}" rx="{r*.27:.1f}" ry="{r*.24:.1f}" fill="{LT}"/>' for a in [k*2*math.pi/5 for k in range(5)])
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{DK}" stroke="{LT}" stroke-width="{r*.22:.1f}"/>{p}<circle cx="{x}" cy="{y}" r="{r*.2:.1f}" fill="#F6F5EE"/>'
def gem(x,y,rx,ry,b=2.5):
    return f'<ellipse cx="{x}" cy="{y}" rx="{rx+b}" ry="{ry+b}" fill="{LT}"/><ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="url(#r)"/><ellipse cx="{x-rx*.35:.1f}" cy="{y-ry*.45:.1f}" rx="{rx*.3:.1f}" ry="{ry*.17:.1f}" fill="#FFE9E0"/>'
def spiral(x,y,r,s=1):  # a volute, closing inwards
    pts=[(x+s*(r*(1-t/15))*math.cos(-math.pi/2+t*.62),y+(r*(1-t/15))*math.sin(-math.pi/2+t*.62)) for t in range(13)]
    return 'M'+'L'.join(f'{a:.1f} {b:.1f}' for a,b in pts)
def palmette(y,up=1):  # nine rounded leaves fanned over a double volute
    leaf=''.join(f'<path transform="rotate({a})" d="M0 -6Q{w} {-l*.72:.0f} 0 {-l}Q{-w} {-l*.72:.0f} 0 -6Z" fill="{LT}" stroke="{DK}" stroke-width="1.2"/>' for a,l,w in ((-88,24,7),(88,24,7),(-66,28,7),(66,28,7),(-44,33,7),(44,33,7),(-22,39,7.5),(22,39,7.5),(0,46,8)))
    return f'<g transform="translate(0 {y}) scale(1 {up})">{leaf}'+L('M-16 11Q-20 -5 0 -6Q20 -5 16 11',3.2)+mir(L('M16 11Q8 16 5 9Q6 3 11 5',2.8))+'</g>'
def bell(x,y,s):  # the hanging flower in the grip's corners
    return f'<g transform="translate({x} {y}) scale({s} {abs(s)})">'+F('M-8 0Q0 -9 8 0L6 7Q14 14 12 24Q6 30 8 38L0 33L-8 40Q-9 30 -13 25Q-14 14 -6 7Z')+L('M-4 12Q-7 20 -4 28M4 12Q7 20 3 28',2.6,DK)+'</g>'
def collar(y,w):  # laurel between two mouldings, round ends, a ruby
    b=''.join(F(f'M{x} {y}Q{x+7} {y-8} {x+19} {y}Q{x+7} {y+8} {x} {y}Z')+F(f'M{x+2} {y-3}Q{x+8} {y-11} {x+20} {y-10}Q{x+14} {y-3} {x+2} {y-3}ZM{x+2} {y+3}Q{x+8} {y+11} {x+20} {y+10}Q{x+14} {y+3} {x+2} {y+3}Z',MD)+L(f'M{x+3} {y}H{x+13}',1.2,DK) for x in range(13,w-14,15))
    return f'<rect x="{-w-9}" y="{y-13}" width="{2*w+18}" height="26" rx="13" fill="{SV}"/><path d="M{-w+4} {y-12}H{w-4}V{y+12}H{-w+4}Z" fill="{DK}"/>'+mir(b)+f'<path d="M{-w+2} {y+12}H{w-2}V{y+18}H{-w+2}ZM{-w+2} {y-18}H{w-2}V{y-12}H{-w+2}Z" fill="{SV}"/>'+gem(0,y,9.5,9.5)
blade='M-53 960L-34 1800L0 1886L34 1800L53 960Z'
grip='M-60 255Q-74 390 -75 480Q-75 600 -66 705H66Q75 600 75 480Q74 390 60 255Z'
cross='M-64 728H64Q66 797 122 799L182 797V881L122 875Q68 877 62 945H-62Q-68 877 -122 875L-182 881V797L-122 799Q-66 797 -64 728Z'
cuff='M180 796H212Q236 800 252 792Q266 792 266 839Q266 888 252 890Q236 880 212 880H180Z'
dome='M262 798Q292 806 292 840Q292 876 262 884Z'
shield='M-58 972Q-56 1056 0 1099Q56 1056 58 972Z'
W=44
sw=''.join(ink(d,W) for d in (blade,grip,cross,shield,'M-66 232H66V258H-66ZM-78 705H78V731H-78ZM-76 945H76V971H-76Z','M-42 93L-46 78L-35 66Q-24 44 0 44Q24 44 35 66L46 78L42 93Z'))+mir(ink(cuff,W)+ink(dome,W))+f'<ellipse cy="162" rx="{88+W/2}" ry="{70+W/2}" fill="{INK}"/>'
# blade
sw+=fill(blade)+F('M-30 960L-19 1800L0 1886L19 1800L30 960Z','url(#u)')+F('M-34 1800L0 1886V1790Z','#EDEDF2')+F('M34 1800L0 1886V1790Z','#6E6E78')
sw+=F(letters('GODRIC GRYFFINDOR',1118,39,31,glob.glob(D+'/../fonts/Cinzel-Bold*')[0]),'#121216')
# shield: ticked rim with studs, roses, the unicorn
sw+=F(shield,SV)+F('M-52 978Q-49 1052 0 1090Q49 1052 52 978Z',DK)
rim=[(-46+3*t,1004+10*t) for t in range(5)]
rb=lambda t:((1-t)**2*50+2*(1-t)*t*46,(1-t)**2*982+2*(1-t)*t*1052+t*t*1090)
ri=lambda t:((1-t)**2*38+2*(1-t)*t*34,(1-t)**2*990+2*(1-t)*t*1040+t*t*1070)
sw+=mir(''.join(L('M%.1f %.1fL%.1f %.1f'%(*rb(t/20),*ri(t/20)),2.2,MD) for t in range(3,19))+''.join('<circle cx="%.1f" cy="%.1f" r="4" fill="%s"/>'%((rb(t)[0]+ri(t)[0])/2,(rb(t)[1]+ri(t)[1])/2,LT) for t in (.32,.62))+L('M36 1002Q31 1042 0 1072',3))+rose(-40,991,10)+rose(40,991,10)
sw+=F('M-27 988L-9 1003L-13 1009Z','#F6F5EE')+F('M-31 1024Q-30 1018 -22 1016Q-14 1011 -13 1006Q-9 998 0 1000L4 991L8 1001Q22 1006 25 1024Q25 1042 14 1054Q2 1046 -18 1055Q-20 1046 -9 1039Q2 1032 4 1022Q-4 1031 -12 1027Q-16 1033 -22 1034Q-30 1032 -31 1024Z')+L('M4 1022Q0 1030 -10 1028M8 1002Q20 1014 16 1034',1.8,'#77766A')+L('M-12 1002Q-5 996 0 1003Q6 1000 8 1006',2.6,MD)+'<circle cx="-6" cy="1012" r="2.4" fill="'+DK+'"/><circle cx="-26" cy="1025" r="1.6" fill="'+DK+'"/>'+rose(0,1060,8.5)
# cross: polished edge, dark ground
sw+=F(cross,SV)+F('M-56 734H56Q60 805 122 808L182 806V871L122 867Q62 869 55 939H-55Q-62 869 -122 867L-182 871V806L-122 808Q-60 805 -56 734Z',DK)
# arms: acanthus closing on an eye
sw+=mir(F('M94 839L104 829Q100 822 106 818Q114 826 122 820Q118 812 130 812Q132 822 142 818Q148 812 156 818Q150 826 158 830Q172 830 180 839Q172 850 158 850Q150 854 156 862Q146 866 142 860Q132 858 130 868Q118 868 122 859Q114 854 106 861Q100 856 104 849Z',MD)+L('M96 839H146M106 832Q116 830 120 822M106 846Q116 848 120 857M126 832Q138 830 142 820M126 846Q138 848 142 858',1.8,DK)+F('M146 839Q160 829 174 839Q160 850 146 839Z',DK)+L('M66 806Q78 812 84 822M70 802Q82 806 92 816M66 872Q78 868 86 858M72 876Q84 872 94 864',3.4,MD)
 +F(cuff,'url(#w)')+L('M184 798V880M208 798V880',2.6,'#3A392F')+gem(196,825,5.5,6)+gem(196,854,5.5,6)+gem(195,803,4.5,2.5,1.6)+gem(195,875,4.5,2.5,1.6)
 +''.join(F(f'M213 {y}Q230 {y-9} 248 {y+d}Q230 {y+9} 213 {y}Z','#8B897C')+L(f'M213 {y}Q230 {y-9} 248 {y+d}Q230 {y+9} 213 {y}M216 {y}L242 {y+d*.8:.0f}',1.8,'#3A392F') for y,d in ((809,-5),(829,-2),(849,2),(869,6)))+L('M252 794Q262 800 262 840Q262 880 252 888',3,'#5A584C')+F(dome,'url(#r)')+F('M274 812Q282 820 282 832Q276 826 272 818Z','#FFE9E0'))
# plate: roses in their scrolls, the bud, the palm heart, volutes
sw+=mir(L('M46 776Q52 754 36 746Q18 740 11 754Q8 768 18 778',3)+rose(28,762,12.5)+F('M20 786Q36 776 57 778Q44 788 26 789Z')+L('M4 744Q12 748 16 743',4)+F('M0 742Q8 752 6 760Q9 768 13 770Q5 772 0 764Z')+F('M2 768Q8 780 20 784Q28 792 24 802Q28 808 24 816Q18 808 19 800Q14 790 4 784Z',MD)+L(spiral(42,807,12),3)+L('M42 795Q54 794 62 808Q70 818 82 821',3)+F('M62 802Q56 790 62 784Q68 794 68 806Z',MD)+F('M60 808Q66 816 56 822Q52 814 60 808Z',MD)+L(spiral(42,880,11),3)+L('M42 869Q52 870 56 862Q66 856 80 852M54 872Q60 882 57 900',3))
sw+=F('M0 776Q12 788 13 794Q9 802 0 796Q-9 802 -13 794Q-12 788 0 776Z')+F('M0 784L5 792Q0 796 -5 792Z',DK)
# the winged lion
wing=F('M15 852Q27 842 25 831Q27 820 38 823Q56 827 74 824L91 819Q92 830 85 835Q86 843 78 845Q76 853 67 855Q62 863 52 862Q48 868 40 866Q37 873 30 874Q22 878 16 866Z')
wing+=L('M44 831Q66 833 84 827M43 838Q62 841 80 838M41 845Q56 849 72 848M38 852Q50 857 60 857M33 858Q40 864 47 863M28 862Q32 869 36 870',1.7,DK)+L('M30 829Q38 832 36 838Q34 844 30 850M35 827Q45 832 42 840Q39 850 33 858',1.7,'#77766A')
sw+=mir(wing)
sw+=F('M-19 815Q-15 806 -6 806L-1 803L5 805Q6 799 9 796Q16 805 17 815Q18 824 15 834Q19 846 19 860Q18 872 14 878H-14Q-19 870 -18 858Q-16 848 -8 842Q-1 834 1 826Q-5 832 -11 832L-11 827Q-6 826 -4 821Q-10 818 -14 821Q-19 820 -19 815Z')
sw+=L('M12 812Q14 828 6 840Q10 850 12 860M8 826Q2 842 -6 850M3 836Q-2 846 -10 854M15 838Q12 846 15 856',1.7,'#77766A')+'<circle cx="-5" cy="811" r="1.9" fill="'+DK+'"/>'+L('M-14 814L-9 813',1.4,DK)+f'<ellipse cy="866" rx="8" ry="11" fill="#F6F5EE" stroke="{DK}" stroke-width="2"/>'
sw+=mir(F('M5 874Q15 868 18 876Q20 886 15 891Q20 898 18 905H3Q4 898 6 892Q2 884 5 874Z')+L('M8 899V904M13 899V904M11 878Q14 886 10 892',1.7,DK))
# on its bundle of lightning
sw+=mir(F('M0 905H22V916H0Z','#CFCDC1')+L('M24 916L29 905M29 916L34 905M34 916L39 905',3)+F('M39 905L51 910L39 916Z')+L('M13 919L32 931L29 919L45 929',3)+F('M39 931L51 934L47 922Z'))+L('M0 918V927',3.2)+F('M-8 924L0 934L8 924L0 927Z')
sw+=collar(958,67)
# grip
sw+=F(grip,SV)+F('M-50 264Q-60 390 -61 480Q-61 600 -52 702H52Q61 600 61 480Q60 390 50 264Z','#77766A')+F('M-46 266Q-56 390 -57 480Q-57 600 -48 702H48Q57 600 57 480Q56 390 46 266Z',DK)
tail=lambda:mir(L('M2 288Q-2 270 -14 270Q-38 268 -44 300',3.2)+F('M0 284Q6 274 12 281Q12 290 0 298Z')+bell(-29,288,.95))+L('M-22 283Q-24 272 -14 274M22 283Q24 272 14 274',2.6)
sw+=tail()+palmette(350)+f'<g transform="translate(0 967) scale(1 -1)">{tail()}</g>'+palmette(610,-1)
sw+=mir(L('M26 370Q38 358 50 368',3)+L('M26 592Q38 604 50 594',3)+rose(41,378,10.5)+rose(41,584,10.5))
sw+=f'<path d="M-24 374H24L41 402V558L24 588H-24L-41 558V402Z" fill="#17180F" stroke="{LT}" stroke-width="4.5" stroke-linejoin="round"/>'+rose(-26,407,10.5)+rose(27,407,10.5)+mir(L('M36 424Q26 434 18 424M36 432Q26 440 33 450',2.6,MD)+L('M36 566Q22 580 16 570',4))
# Godric: pointed hat, long beard, cloak, the scroll in his hand
sw+=F('M-20 440Q-20 424 -12 415Q-10 402 -8 398L-1 396L10 398Q14 404 11 411Q22 430 25 450Q30 462 28 476Q32 482 30 494Q26 502 28 520Q26 534 30 546Q28 556 16 556H-22Q-18 500 -20 440Z',MD)
sw+=F('M-20 440Q-19 427 -11 418Q0 424 2 436V556H-22Q-18 500 -20 440Z')+L('M-8 432Q-10 490 -9 550M-15 440Q-15 500 -16 550',1.6,'#8E8C80')
sw+=F('M-13 379Q2 383 9 398L12 402Q0 398 -13 405Q-8 392 -13 379Z')+F('M-2 401Q8 400 11 408L9 414L0 412Z','#F6F5EE')+L('M5 405H8',1.6,DK)
sw+=F('M-10 412Q0 406 10 413Q20 428 25 450L28 470L20 464Q8 446 2 432Q-6 420 -12 422Z','#F6F5EE')+L('M-4 414Q8 426 15 448M3 412Q14 430 22 456M-8 417Q2 424 8 438',1.6,'#6E6C60')
sw+=F('M7 474Q8 462 14 464Q22 468 20 478L12 480Z','#F6F5EE')+F('M17 478Q30 470 31 484Q29 498 21 508Q15 528 27 544L25 553Q10 560 4 546Q-1 522 5 506Q13 492 17 478Z','#F6F5EE')+L('M17 480Q12 496 6 506Q0 524 5 545M21 508Q15 528 27 544M20 548Q24 540 27 544',1.8,'#6E6C60')
sw+=rose(1,566,8.5)+collar(718,69)+collar(245,57)
# pommel: rays and studs about the great ruby, two roses, the small ruby on its cap
sw+=F('M-37 70Q-28 44 0 44Q28 44 37 70Z','url(#r)')+'<ellipse cx="-8" cy="56" rx="8" ry="4" transform="rotate(-10 -8 56)" fill="#FFF1EA"/>'+F('M-40 71Q0 60 40 71Q50 78 42 94H-42Q-50 78 -40 71Z','url(#w)')+L('M-38 88H38',2,'#5A584C')
sw+=f'<ellipse cy="162" rx="89" ry="70" fill="{SV}"/><ellipse cy="162" rx="82" ry="63" fill="{DK}"/>'
el=lambda a,rx,ry,cy:(rx*math.sin(a),cy-ry*math.cos(a))
sw+=''.join(L('M%.1f %.1fL%.1f %.1f'%(*el(math.radians(a),79,60,162),*el(math.radians(a),67,50,160)),1.9,MD) for a in range(-150,151,6))+''.join('<circle cx="%.1f" cy="%.1f" r="4.4" fill="%s"/>'%(*el(math.radians(a),73,55,161),LT) for a in (-125,-92,-58,-28,0,28,58,92,125))
sw+=f'<ellipse cy="158" rx="66" ry="49" fill="{SV}"/><ellipse cy="158" rx="61" ry="44" fill="url(#r)"/><path d="M-6 116Q36 122 50 152Q46 180 18 196Q-22 190 -28 172Q-8 150 -6 116Z" fill="#FF3A30" fill-opacity=".38"/>'+F('M-35 136Q-26 127 -18 129Q-26 136 -35 136Z','#FFF1EA')+'<ellipse cx="46" cy="164" rx="4" ry="8.5" fill="#FFF1EA"/>'
sw+=mir(rose(30,209,14.5)+L('M16 218Q12 226 6 220Q4 214 9 215',2.6))+f'<circle cy="209" r="4" fill="{LT}"/>'+collar(245,57)
save('sword','<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="-53" y1="0" x2="53" y2="0"><stop offset="0" stop-color="#F7F7FA"/><stop offset=".22" stop-color="#C9C9D0"/><stop offset=".24" stop-color="#8A8A94"/><stop offset=".76" stop-color="#C4C4CC"/><stop offset="1" stop-color="#83838D"/></linearGradient><linearGradient id="u" gradientUnits="userSpaceOnUse" x1="-30" y1="0" x2="30" y2="0"><stop offset="0" stop-color="#A2A2AC"/><stop offset="1" stop-color="#D6D6DC"/></linearGradient><linearGradient id="v" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFFFFA"/><stop offset=".45" stop-color="#B8B6AA"/><stop offset="1" stop-color="#6E6D62"/></linearGradient><linearGradient id="w" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9A988C"/><stop offset=".3" stop-color="#FBFAF4"/><stop offset=".7" stop-color="#B4B2A6"/><stop offset="1" stop-color="#5E5C52"/></linearGradient><radialGradient id="r" cx=".5" cy=".62" r=".62"><stop offset="0" stop-color="#F03A28"/><stop offset=".55" stop-color="#C01414"/><stop offset="1" stop-color="#5A0408"/></radialGradient>',
 '<g transform="translate(256 256) rotate(45) scale(.36) translate(0 -965)">'+sw+'</g>')
# the medallion itself: gilt ring with little stars, dark bronze within; the sign fills the hole (radius 158 of 256)
import math
star=lambda a:(lambda x,y,q:f'<path transform="translate({x:.1f} {y:.1f}) rotate({q})" d="M0 -17Q2.5 -2.5 14 0Q2.5 2.5 0 17Q-2.5 2.5 -14 0Q-2.5 -2.5 0 -17Z" fill="#FFF8DC"/>')(256+203*math.sin(math.radians(a)),256-203*math.cos(math.radians(a)),a)
save('frame','<linearGradient id="o" x1=".15" y1="0" x2=".85" y2="1"><stop offset="0" stop-color="#E9D27C"/><stop offset=".3" stop-color="#A9883A"/><stop offset=".55" stop-color="#7E601E"/><stop offset=".8" stop-color="#B8954A"/><stop offset="1" stop-color="#5E4412"/></linearGradient><linearGradient id="r" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFF3BE"/><stop offset=".5" stop-color="#C29E4C"/><stop offset="1" stop-color="#6A4C16"/></linearGradient><linearGradient id="q" x1="1" y1="1" x2="0" y2="0"><stop offset="0" stop-color="#FFEFB4"/><stop offset=".6" stop-color="#B08C3C"/><stop offset="1" stop-color="#5E4412"/></linearGradient><radialGradient id="b" cx=".55" cy=".35" r=".75"><stop offset="0" stop-color="#54483A"/><stop offset=".6" stop-color="#33291A"/><stop offset="1" stop-color="#1A130A"/></radialGradient>',
 '<circle cx="256" cy="256" r="252" fill="#2A1D08"/><circle cx="256" cy="256" r="246" fill="url(#r)"/><circle cx="256" cy="256" r="235" fill="url(#o)"/><circle cx="256" cy="256" r="172" fill="url(#q)"/><circle cx="256" cy="256" r="161" fill="url(#b)"/>'
 +''.join(star(a) for a in (-17,25,70,112,150,188,220,253,298)))
