"""Draws our own art in place of the game's flat pictures: python3 tools/icons/art.py rust/crates/hp2-ui/assets/art

Each file is as large as the picture it stands for, times eight (four for the large ones), and what is in it has the
same place and outline, for the game lays them out. Shapes and materials are from photos of the film props."""
import math, pathlib, sys

INK = '#0a0705'


class Art:
    def __init__(self, w, h):
        self.w, self.h, self.defs, self.body, self.n = w, h, [], [], 0

    def _id(self):
        self.n += 1
        return f'd{self.n}'

    def grad(self, kind, at, *stops, move=''):
        i = self._id()
        names = ('cx', 'cy', 'r', 'fx', 'fy') if kind == 'radial' else ('x1', 'y1', 'x2', 'y2')
        a = ' '.join(f'{k}="{v}"' for k, v in zip(names, at))
        s = ''.join(f'<stop offset="{o[0]}" stop-color="{o[1]}"' + (f' stop-opacity="{o[2]}"' if len(o) > 2 else '') + '/>' for o in stops)
        m = f' gradientTransform="{move}"' if move else ''
        self.defs.append(f'<{kind}Gradient id="{i}" gradientUnits="userSpaceOnUse" {a}{m}>{s}</{kind}Gradient>')
        return f'url(#{i})'

    def rad(self, cx, cy, r, *stops, **k): return self.grad('radial', (cx, cy, r), *stops, **k)
    def lin(self, x1, y1, x2, y2, *stops, **k): return self.grad('linear', (x1, y1, x2, y2), *stops, **k)

    def blur(self, r):
        i = self._id()
        self.defs.append(f'<filter id="{i}" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="{r}"/></filter>')
        return f'filter="url(#{i})"'

    def clip(self, d):
        i = self._id()
        self.defs.append(f'<clipPath id="{i}"><path d="{d}"/></clipPath>')
        return f'clip-path="url(#{i})"'

    def add(self, s):
        self.body.append(s)

    def fill(self, d, c, extra=''): self.add(f'<path d="{d}" fill="{c}" {extra}/>')

    def line(self, d, w, c=INK, extra=''):
        self.add(f'<path d="{d}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round" {extra}/>')

    def disc(self, x, y, r, c, extra=''): self.add(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}" {extra}/>')

    def group(self, extra): self.add(f'<g {extra}>')
    def end(self): self.add('</g>')

    def save(self, folder, name):
        open(f'{folder}/{name}.svg', 'w').write(
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{self.h}" viewBox="0 0 {self.w} {self.h}">\n'
            f'<defs>{"".join(self.defs)}</defs>\n' + '\n'.join(self.body) + '\n</svg>\n')


def f(v): return f'{v:.1f}'.rstrip('0').rstrip('.')
def circle(x, y, r): return f'M{f(x-r)} {f(y)}A{f(r)} {f(r)} 0 1 1 {f(x+r)} {f(y)}A{f(r)} {f(r)} 0 1 1 {f(x-r)} {f(y)}Z'
def poly(ps): return 'M' + 'L'.join(f'{f(x)} {f(y)}' for x, y in ps) + 'Z'


GOLD = ((0, '#5e3c0c'), (.14, '#c99a3a'), (.32, '#fff3bd'), (.5, '#e4bb58'), (.78, '#a87424'), (1, '#4d2f08'))


def remembrall():
    a = Art(512, 512)
    cx, cy, r = 256, 252, 226
    ball = circle(cx, cy, r)
    a.disc(cx, cy, r + 14, INK)
    a.fill(ball, a.rad(256, 300, 260, (0, '#8a1026'), (.45, '#a81a34'), (.72, '#b0506e'), (.88, '#a99ac6'), (1, '#cfd0ee')))
    a.group(a.clip(ball))
    # the smoke: thick in the middle and low, thin under the crown of the glass
    a.fill(ball, a.lin(0, 40, 0, 300, (0, '#c9cdf0', .85), (.35, '#a79cc8', .55), (1, '#5a0a1c', 0)))
    soft, softer = a.blur(9), a.blur(20)
    a.fill('M70 330Q90 210 190 190Q290 170 330 220Q360 262 300 290Q240 312 250 350Q280 400 400 350Q440 420 300 470Q120 480 70 330Z', '#e0324a', softer + ' opacity=".8"')
    a.fill('M150 370Q170 300 250 296Q340 290 372 236Q400 300 340 350Q260 400 150 370Z', '#4d0514', softer + ' opacity=".75"')
    for d, w, c, o in (('M96 300Q130 214 214 214Q300 216 318 262Q322 306 262 304Q222 298 236 268', 20, '#ffb0ae', .55),
                       ('M118 390Q200 440 300 416Q392 388 410 300', 16, '#ff8f92', .5),
                       ('M150 178Q220 128 312 152Q386 180 400 236', 14, '#ffd3da', .42),
                       ('M180 350Q250 372 316 340Q360 312 356 268', 11, '#ffc0bd', .5)):
        a.line(d, w, c, f'{soft} opacity="{o}"')
    # the far side of the band, through the glass
    a.group(f'transform="translate({cx} {cy+10}) rotate(-13)"')
    a.fill('M-228 -18A228 92 0 0 1 228 -18L228 20A228 92 0 0 0 -228 20Z', a.lin(-228, 0, 228, 0, (0, '#e8a08c', .75), (.4, '#c26a6c', .7), (.7, '#f0b7a0', .75), (1, '#9c4a4a', .7)))
    a.line('M-228 -18A228 92 0 0 1 228 -18', 5, '#ffe2cc', 'opacity=".6"')
    a.line('M-228 20A228 92 0 0 1 228 20', 6, '#5a1420', 'opacity=".6"')
    a.end()
    # the glass
    a.fill(ball, a.rad(256, 252, 228, (0, '#fff', 0), (.8, '#fff', 0), (.93, '#e8e4ff', .3), (1, '#fff', .75)))
    a.fill(ball, a.lin(120, 60, 400, 470, (0, '#fff', .16), (.5, '#fff', 0), (1, '#1a0010', .42)))
    a.end()
    # the band in front: two raised rims with the maker's beads between them, as on the prop
    a.group(f'transform="translate({cx} {cy+10}) rotate(-13)"')
    R, r2, h = 240, 98, 33
    front = f'M-{R} -{h}A{R} {r2} 0 0 0 {R} -{h}L{R} {h-6}A{R} {r2} 0 0 1 -{R} {h-6}Z'
    a.line(front, 20)
    a.fill(front, a.lin(-R, 0, R, 0, (0, '#6b430d'), (.1, '#c08d30'), (.27, '#fff0b4'), (.42, '#e2b650'), (.66, '#b98228'), (.84, '#f6d987'), (1, '#6b430d')))
    a.fill(front, a.lin(0, 40, 0, 130, (0, '#fff', .18), (.5, '#fff', 0), (1, '#3a1d00', .45)))
    for y, c, w in ((-h + 5, '#fff6cf', 7), (-h + 14, '#6d430c', 5), (h - 19, '#fff0b8', 6), (h - 11, '#6d430c', 5)):
        a.line(f'M-{R-2} {y}A{R-2} {r2} 0 0 0 {R-2} {y}', w, c)
    for k in range(17):
        t = math.radians(24 + k * 8.25)
        x, y, s = -R * math.cos(t), r2 * math.sin(t) - 2.5, math.sin(t)
        if k == 8:
            star = [(x + (13 if j % 2 == 0 else 5.5) * math.sin(j * math.pi / 5), y - (13 if j % 2 == 0 else 5.5) * math.cos(j * math.pi / 5)) for j in range(10)]
            a.fill(poly(star), '#4a2c06')
            continue
        big = k % 4 == 0
        a.add(f'<ellipse cx="{f(x)}" cy="{f(y)}" rx="{f((11 if big else 7.5)*s)}" ry="{11 if big else 7.5}" fill="#4a2c06"/>')
        a.add(f'<ellipse cx="{f(x-1)}" cy="{f(y-1.5)}" rx="{f((6 if big else 3.6)*s)}" ry="{6 if big else 3.6}" fill="#f8dc8c"/>')
    a.end()
    # light on the glass, over the band's upper edge as well
    a.fill('M112 172Q142 78 250 58Q300 54 316 68Q226 82 176 134Q140 172 130 214Q108 206 112 172Z', a.lin(110, 60, 230, 200, (0, '#fff', .95), (1, '#fff', .12)))
    a.add('<ellipse cx="368" cy="122" rx="24" ry="13" transform="rotate(42 368 122)" fill="#fff" opacity=".7"/>')
    a.line('M330 446Q404 414 442 338', 10, '#ffd9e0', a.blur(3) + ' opacity=".75"')
    return a


K = 8  # a texel of the game's picture in ours


def pts(text):
    """'12 5, 14! 7': points in texels of the game's picture; a ! makes a corner."""
    return [(float(p.split()[0]) * K, float(p.split()[1].strip('!')) * K, '!' in p) for p in text.split(',')]


def smooth(text, closed=True):
    """A curve through all points, with the marked ones as corners."""
    p = pts(text) if isinstance(text, str) else [(x, y, False) for x, y in text]
    n = len(p)
    at = lambda i: p[i % n] if closed else p[max(0, min(n - 1, i))]

    def handle(i, way):
        a, b, c = at(i - 1), at(i), at(i + 1)
        if b[2]: return (0, 0)
        t = (c[0] - a[0], c[1] - a[1])
        o = c if way > 0 else a
        far, whole = math.dist(b[:2], o[:2]), math.hypot(*t) or 1
        return (way * t[0] / whole * far / 3, way * t[1] / whole * far / 3)
    d = f'M{f(p[0][0])} {f(p[0][1])}'
    for i in range(n if closed else n - 1):
        a, b, u, v = at(i), at(i + 1), handle(i, 1), handle(i + 1, -1)
        d += f'C{f(a[0]+u[0])} {f(a[1]+u[1])} {f(b[0]+v[0])} {f(b[1]+v[1])} {f(b[0])} {f(b[1])}'
    return d + ('Z' if closed else '')


def straight(text): return poly([p[:2] for p in pts(text)])


def taper(text, widths):
    """A body along the points, as wide in texels as the widths say."""
    p = [q[:2] for q in pts(text)]
    n, line = len(p), []
    for i in range(n - 1):
        a, b, c, d = p[max(0, i - 1)], p[i], p[i + 1], p[min(n - 1, i + 2)]
        for s in range(10 if i < n - 2 else 11):
            t = s / 10
            x, y = (0.5 * (2*b[k] + (c[k]-a[k])*t + (2*a[k]-5*b[k]+4*c[k]-d[k])*t*t + (3*b[k]-a[k]-3*c[k]+d[k])*t**3) for k in (0, 1))
            line.append((x, y, (widths[i] * (1 - t) + widths[i + 1] * t) * K / 2))
    left, right = [], []
    for i, (x, y, w) in enumerate(line):
        a, b = line[max(0, i - 1)], line[min(len(line) - 1, i + 1)]
        l = math.dist(a[:2], b[:2]) or 1
        nx, ny = -(b[1] - a[1]) / l * w, (b[0] - a[0]) / l * w
        left.append((x + nx, y + ny)); right.append((x - nx, y - ny))
    return poly(left + right[::-1])


def beast(a, parts, colour, ink=INK, w=9):
    """Parts that make one body: one outline around them all, the seams between them thin."""
    for d in parts: a.line(d, 2 * w, ink); 
    for d in parts: a.fill(d, colour)


def lion(a):
    gold = a.lin(120, 130, 350, 370, (0, '#ffe27a'), (.5, '#f3b51c'), (1, '#c47a08'))
    tail = taper('38 36, 41.6 35, 42.6 31.5, 40.4 27.5, 38.8 24, 39.6 20.5', [2.6, 2, 1.8, 1.7, 1.6, 1.4])
    parts = [tail,
        smooth('38.4 21.4, 39 17.2!, 41 18.6, 43.4 17.8!, 43.2 20.4, 45.2 22!, 43.2 23, 43.8 25.6!, 41.4 24.2, 39.6 23.6'),
        smooth('27 22, 33 19, 36 24, 36.6 30, 39.4 34.6, 39 39, 34 39.6, 30 37, 28 33.4, 24 31, 22.6 27'),
        smooth('31 34, 35 36, 32 39, 28.2 39.4, 26.6 41.4, 28 43, 30 43.6!, 28.6 44.6, 28.8 46.4!, 26.8 45.2, 25 46.6!, 24.6 44.8, 22.2 45.4!, 22.8 43.2, 21.4 42.2!, 23 40.6, 23.6 37.6, 27 35'),
        smooth('34 34, 39.4 33.6, 41.2 37.6, 40 40.4, 42 41.8, 44.4 41.8!, 43.2 43.4, 44.8 45!, 42.2 44.8, 41.2 46.6!, 39.6 45, 37.4 46.2!, 37.4 44, 35 42.5, 33.6 39'),
        smooth('27 24.6, 23 23.4, 20.8 22, 20.4 18.6!, 18.8 18.6, 18 16!, 17 18.6, 15.2 18!, 16.4 20.4, 15.4 21.8!, 17.8 22.8, 20 25, 23.5 28.5, 27 30'),
        smooth('26 27.8, 22 28, 19.8 26.6!, 18.8 28.2, 16.6 27.6!, 17 29.8, 15 30.8!, 17.2 31.6, 16.6 33.4!, 19.2 32.4, 22 32.8, 26 33.2, 29 32'),
        smooth('25 17.4, 27.4 14.8!, 29 16.4, 31.6 14.6!, 32.6 16.8, 36 15.8!, 35.6 19, 38.2 21!, 36.2 23, 38 26.4!, 35 27, 35.4 30.6!, 32 29.4, 30 32.4!, 28.4 29, 25.4 30.2!, 25.8 26.6, 23.6 26!, 25 23.6'),
    ]
    head = smooth('26 17, 23.8 17.8, 22.2 19.4, 20 19.8!, 20.2 21.2, 22.8 21.8, 21.6 23.2!, 23.4 24.4, 26.4 24.4, 29.4 22.6, 29.6 19, 28 17.2')
    beast(a, parts + [head], gold)
    # mane, joints and ribs in the darker gold
    for d in ('30 18, 32 20, 31.4 23, 32.6 26', '33 17.6, 34.4 20.4, 33.8 24, 34.6 27.4', '29.6 24.6, 30 27, 29 29.6', '27.4 25.4, 27.4 27.4',
              '35.6 30, 35 34, 36 37.6', '31 33.4, 33 35.6', '38.6 38.6, 37.4 41, 38 43.4', '26.8 37.4, 25.4 39.8, 25.6 42.8', '19 20, 18.8 21.6', '17.8 29, 19 29.8'):
        a.line(smooth(d, False), 6, '#8a4a04')
    a.line(smooth('30 16.6, 31.6 18.6, 31 21', False), 4, '#ffefa8')
    a.fill(smooth('20 21.6, 18 22.2, 17.6 23.8!, 19.2 23.4, 21.4 22.6'), '#c8101c')
    a.disc(25.2 * K, 19.6 * K, 6, '#3a0a00'); a.disc(24.9 * K, 19.3 * K, 2, '#fff')
    a.line(smooth('26.8 18, 25.2 17.9, 24.2 18.8', False), 5, '#7a3c02')


def badger(a):
    gold = a.lin(140, 120, 340, 370, (0, '#ffe45c'), (.55, '#f6b90e'), (1, '#c77e04'))
    parts = [
        smooth('43 36, 45.6 38.6, 47 42!, 44 41.8, 42 41'),
        smooth('33 36.4, 29 36.6, 26.8 35.8!, 26.8 37.4, 24.6 37.8!, 26.2 39.2, 25.4 41!, 28 40.4, 30 41, 34 41'),
        smooth('25 22, 29 24, 34 23.4, 39 25.8, 43 30.4, 44.8 36, 44 41, 40 42, 36 41, 33 38, 31 34.4, 28 33.6, 25 32, 23.4 27'),
        smooth('37 38, 34.8 42, 32.6 42.4!, 32.4 43.8, 30 44.6!, 32.2 45.6, 32 47.2!, 34.4 46, 37 45, 41 42.8, 43.4 39.6'),
        smooth('25 28.4, 21.4 25.4, 18.8 21.8, 17.4 20.4, 14.8 19.4!, 16.6 18.4, 16 15.8!, 18.2 17.2, 19.2 14.8!, 20 17.4, 22.2 17.2!, 21.6 20, 23.6 22.4, 26 24'),
        smooth('25.4 29, 22.4 32.4, 20 33.6, 17.6 33.8!, 18.6 35.4, 17.2 37.2!, 19.6 37, 20 39!, 21.8 37.4, 23.8 37.6!, 23.8 36, 26.6 34.4, 29.6 33'),
    ]
    head = smooth('24.4 25, 24 20, 25 17.4, 25.4 14.6!, 27.8 15, 31 14.8, 35 16.2, 38.4 17.4, 40 18.4, 39.4 20, 36.4 21.2, 33.6 22.6, 31 25.4, 27.6 26.4')
    beast(a, parts + [head], gold)
    dark = '#4a1c02'
    a.fill(smooth('38 18, 34.6 17.2, 30.6 16.8, 27.4 18.2, 25.4 21.6, 25.6 25!, 28 25.4!, 28.4 22, 30.4 19.8, 34 19'), dark)
    a.line(smooth('27.4 26, 31.4 26.6, 36 27.6, 40 31.4, 41.8 36.6', False), 12, '#b36a02')
    for d in ('34.6 26.4, 36.6 24.8', '38.4 29, 41 27.8', '40.6 32.6, 43.6 32', '41.8 36.6, 44.4 36.8', '26 29.6, 28.6 30.6', '35.8 38, 37.4 34.8, 40 34'):
        a.line(smooth(d, False), 5, '#8a4a04')
    a.disc(32.8 * K, 18.2 * K, 5.5, '#fff3b0'); a.disc(33 * K, 18.2 * K, 3, '#000')
    a.disc(39.4 * K, 18.6 * K, 6, '#1a0800')
    a.line(smooth('38.6 20.2, 36 20.2, 34.4 20.8', False), 4, dark)


def raven(a):
    grey = a.lin(150, 110, 330, 370, (0, '#eef2fb'), (.5, '#aab3cb'), (1, '#6d7793'))
    for d in ('31 37.6, 29.6 40.4, 25.4 41.6, 21 42.4', '25.4 41.6, 21.4 40.6', '25.4 41.6, 23 44.4', '34 38.4, 33.4 41.2, 30 43.4', '33.4 41.2, 34.6 44', '33.4 41.2, 29 41.8'):
        a.line(smooth(d, False), 17); a.line(smooth(d, False), 8, '#c3cadb')
    body = smooth('15.4 14.8!, 18.6 13.4, 21.4 13.2, 24.6 13.8, 27.2 16.8, 28.2 20, 31.2 24, 35.4 29.4, 40.4 35.2, 46 41.6!, 43.4 41.6, 45 46!, 41 43, 38.6 43!, 36.6 39.6, 33 38.8, 29 37, 25 33.6, 22.4 29, 21.4 24, 21.2 20.4, 19.6 18.6, 15.8 19.2!, 18 16.8')
    beast(a, [body], grey)
    wing = smooth('25 22.4, 28.8 22.8, 33.4 28.6, 38.2 34.4, 43 40.6!, 39 39.4, 37 38.6!, 34.4 37.4, 32 35.6!, 29.4 34, 27.4 31!, 25.6 28')
    a.fill(wing, a.lin(200, 180, 340, 330, (0, '#8f9ab6'), (1, '#4c5674'))); a.line(wing, 5, '#2d3550')
    for d in ('27 24.6, 30.4 29, 34.6 33.4, 40.6 38.8', '26 26.4, 29.4 30.6, 33 34, 37 37.4', '29 23.6, 33 28.6, 38 34.2'):
        a.line(smooth(d, False), 5, '#dfe5f2')
    for x, y in ((23.6, 21.6), (24, 25), (23.8, 28.2), (25.6, 31.4), (28.6, 34.8), (32, 37), (25.8, 19.8)):
        a.line(smooth(f'{x} {y}, {x+.9} {y+1}, {x+2} {y+1.1}', False), 4, '#66708e')
    a.line(smooth('16.4 16.8, 19 16.4, 20.6 16.8', False), 5, '#2d3550')
    a.disc(22.6 * K, 16 * K, 7, '#12182c'); a.disc(22.3 * K, 15.7 * K, 2.4, '#fff')


def snake(a):
    silver = a.lin(160, 110, 340, 380, (0, '#f4f2f8'), (.5, '#b5aebd'), (1, '#7e7789'))
    whole = taper('23.6 19.6, 26.4 16.6, 31 15.2, 35.6 16.4, 38 20.2, 37 24.8, 32 28.2, 26.6 31, 24.6 34.4, 27.6 37, 33 36.8, 37.6 37.4, 39.8 40.6, 37 44, 31 45, 25.4 44.8, 21.6 46, 19.4 44.6, 20 42',
                  [3, 3.4, 3.8, 4.1, 4.4, 4.6, 4.8, 4.8, 4.8, 4.7, 4.5, 4.4, 4.2, 3.9, 3.4, 2.7, 2, 1.3, .3])
    a.line(whole, 17, '#04180a'); a.fill(whole, silver)
    # the rings of its belly
    for x, y, u, v in ((33, 16, 33.6, 18.2), (37.2, 18.4, 35.2, 19.6), (38.6, 22.6, 36.2, 22), (36, 26, 34.6, 24), (31.6, 28.8, 30.8, 26.6), (27, 31.4, 25.4, 29.6), (24.4, 35, 22.4, 34), (28.4, 39.2, 28.6, 36.8), (33.2, 38.8, 33, 36.4), (39, 43, 37, 41.4), (34.8, 45.8, 34, 43.8), (29.6, 46.2, 29.6, 44.4)):
        a.line(smooth(f'{x} {y}, {u} {v}', False), 4, '#5d5668')
    for d in ('27 15.8, 31 14.2, 35.4 15.2', '39 20.6, 38.2 25, 33 28.6', '23.4 33, 25.6 30', '28 35.2, 33 35, 38 35.8'):
        a.line(smooth(d, False), 4, '#fff', 'opacity=".8"')
    head = smooth('27 16.6, 24.4 16.8, 21.8 18.8, 19.6 21.6, 19.4 23.2, 21.4 23.4, 23.6 22.4, 23.2 24.2, 24.8 24.6, 26.6 22, 27.4 19.2')
    a.line(head, 17, '#04180a'); a.fill(head, silver)
    a.line('M158 184L150 200M158 184L138 196', 5, '#d2182c')
    a.line(smooth('20.6 22.4, 23 21.4, 24.4 20', False), 4, '#3c3644')
    a.fill(smooth('22.6 19.6!, 24.4 18.6, 24.6 20!'), '#0c5a24')


HOUSES = {'gryffindor': (lion, '#a50a10', '#5c0002', '#f0a5a0'), 'hufflepuff': (badger, '#4e1a78', '#230640', '#c9b0e0'),
          'ravenclaw': (raven, '#10207c', '#040a3c', '#a8b4ea'), 'slytherin': (snake, '#0c6428', '#02280e', '#a4d8b0')}


def shield(house, move='', shadow=False):
    animal, mid, deep, light = HOUSES[house]
    a = Art(512, 512)
    outer = smooth('15 3.2, 31 2.8, 47 3.2, 49.8 6!, 50.4 20, 51 36, 48 46.4, 41 54.6, 31 62!, 21 54.6, 14 46.4, 11 36, 11.8 20, 12.2 6!')
    inner = smooth('17.4 9!, 31 8.6, 44.8 9!, 45.2 22, 45.4 36, 42.8 44.4, 37.6 51, 31 56.6!, 24.4 51, 19.2 44.4, 16.8 36, 17.2 22')
    a.group(f'transform="{move}"')
    if shadow: a.fill(outer, '#000', a.blur(12) + ' opacity=".55" transform="translate(26 24)"')
    a.line(outer, 12); a.fill(outer, a.lin(90, 40, 410, 460, (0, '#fffbe6'), (.4, '#b9b39a'), (.7, '#6e6a58'), (1, '#cfc9ae')))
    a.group(a.clip(outer))
    a.group('transform="translate(248 250) scale(.955) translate(-248 -250)"')
    a.fill(outer, mid)
    # a cushioned plate: lit along the top and the left
    a.fill('M80 0H420L360 72H138Z', light, 'opacity=".78"')
    a.fill('M60 10L140 72V288L190 400L248 452V520H60Z', a.lin(0, 60, 0, 420, (0, light, .7), (.7, light, .2), (1, '#000', .35)))
    a.fill('M430 0L358 72V288L320 400L248 452V520H430Z', '#000', 'opacity=".5"')
    a.end(); a.end()
    a.fill(inner, a.rad(230, 190, 300, (0, mid), (1, deep))); a.line(inner, 3, '#000', 'opacity=".5"')
    a.line('M142 74H358', 3, '#fff', 'opacity=".35"')
    animal(a)
    a.end()
    return a


def bean():
    a = Art(512, 512)
    d = smooth('40 8, 47 11, 51.6 18, 52 27, 48.4 37, 42 46.6, 34 53, 25 55.6, 16.4 53.4, 11.4 47, 11 41, 14.4 35.4, 21 31, 25.6 26, 28.6 18.6, 33 11')
    a.line(d, 18)
    a.fill(d, a.rad(300, 250, 270, (0, '#ff5a62'), (.45, '#ec1f33'), (.8, '#b30c20'), (1, '#6d0312'), move='rotate(-52 300 250) scale(1 .8) translate(0 60)'))
    a.group(a.clip(d))
    a.line(smooth('53 16, 53 30, 47 42, 38 52, 26 57, 14 54', False), 50, '#52000c', a.blur(16) + ' opacity=".75"')
    a.line(smooth('47.4 20, 47 29, 42.6 38.6, 35 46', False), 17, '#ff9aa0', a.blur(8) + ' opacity=".6"')
    a.line(smooth('30.4 20, 27.6 27.4, 22.4 32.4, 16 36.6', False), 9, '#ffb9b4', a.blur(5) + ' opacity=".55"')
    a.end()
    # the sugar shell, as a jelly bean's under a lamp
    a.fill(smooth('39.6 13.4, 43.2 14.6, 43.6 20, 41 26.6, 38 29.4, 36.8 25, 37.4 18'), a.lin(320, 110, 320, 240, (0, '#fff'), (1, '#ffd9d2', .25)))
    a.fill(smooth('19.4 39.6, 23 37, 28.4 37.2, 30 39.4, 26.4 42, 21.4 42.6'), a.lin(150, 0, 250, 0, (0, '#fff'), (1, '#ffd9d2', .2)))
    a.disc(43.6 * K, 32 * K, 7, '#fff', 'opacity=".55"')
    return a


def sickle():
    """The film's silver coin: a dragon in a ring of beads, studs on the rim."""
    a = Art(512, 512)
    cx, cy = 260, 252
    a.disc(cx, cy, 226, INK)
    a.disc(cx, cy, 214, a.lin(110, 80, 410, 430, (0, '#fffef6'), (.3, '#cfccc4'), (.5, '#f7f5ee'), (.72, '#a39f98'), (1, '#ebe8df')))
    a.add(f'<circle cx="{cx}" cy="{cy}" r="207" fill="none" stroke="#6f6b66" stroke-width="4"/>')
    for k in range(20):
        t = math.radians(k * 18 + 9)
        x, y = cx + 184 * math.cos(t), cy + 184 * math.sin(t)
        r = 10 if k % 5 == 2 else 6
        a.disc(x + 2, y + 2, r + 3, '#6b6660'); a.disc(x - 1, y - 1, r, '#fffdf4')
    a.disc(cx, cy, 160, '#7d7871')
    a.disc(cx + 2, cy + 2, 155, a.rad(210, 180, 260, (0, '#8f8b86'), (.6, '#b9b5ae'), (1, '#e9e6de')))
    for k in range(44):
        t = math.radians(k * 360 / 44)
        a.disc(cx + 143 * math.cos(t), cy + 143 * math.sin(t), 4.2, '#f6f3ea')
    metal = a.lin(150, 130, 380, 380, (0, '#ffffff'), (.5, '#dedbd3'), (1, '#a9a59d'))
    tail = taper('33 44, 27.5 43.6, 22.4 40.4, 19.6 35.4, 20.4 30.2, 24 28.4, 26 31, 24 33', [4.6, 4, 3.4, 2.8, 2.4, 2, 1.5, .6])
    wing = smooth('38.6 31, 36.4 23, 33.2 14.6!, 31.4 18.4, 27.6 17!, 28 21, 23 21.4!, 25.4 24.6, 21 27.4!, 26 29, 28 33.6, 33 36')
    body = smooth('45.6 21.4, 43.2 23.4, 42.6 27, 43 30.4, 42 36, 38.6 41, 33.6 45.6, 32.6 48.4, 34.6 51!, 30.6 49.4, 29.4 45, 28.4 39, 31 34.6, 34.8 31, 36.4 26.6, 37 22, 39.4 17.6, 43 16.4')
    head = smooth('39.6 19, 35.4 16.4!, 39.4 16, 37.6 12.6!, 42 14, 45.4 14.8, 48.4 16.4, 51.4 17, 52.8 18.8, 52 20.6!, 46.8 19.8!, 48.6 21.6, 51.4 22.6!, 49.4 24.4, 45.4 24, 42 23.4')
    arm = smooth('41.4 31, 45.4 31.6, 47.4 29.4!, 47.8 31.8, 50 32!, 48 33.8, 48.6 35.8!, 45.8 34.8, 41 35.4')
    a.group('transform="translate(5 6)" opacity=".8"')
    for d in (tail, wing, body, head, arm): a.line(d, 12, '#4d4944')
    a.end()
    for d in (tail, wing, arm, body, head):
        a.line(d, 7, '#55514b'); a.fill(d, metal)
    for d in ('38 31, 35.4 24, 33.2 16.4', '37 32, 32.8 25, 28.4 18.8', '35.6 33, 30.4 27.4, 24.4 22.4', '34 34.4, 28.6 29.4, 22.8 27.4'):
        a.line(smooth(d, False), 6, '#6a665f'); a.line(smooth(d, False), 2.4, '#fff', 'transform="translate(-3 -3)"')
    for y in range(6):
        x = 40.6 - y * 1.6; q = 26 + y * 3.4
        a.line(smooth(f'{x-1} {q}, {x+.6} {q+.9}, {x+1.8} {q+.4}', False), 4, '#77736b')
    for t in ('37 21.4, 34.6 22.6, 36.6 23.8', '36 25.2, 33.6 26.6, 35.6 27.6'):
        a.line(straight(t), 6, '#55514b'); a.fill(straight(t), metal)
    a.disc(45.2 * K, 17.4 * K, 4.5, '#2b2824'); a.line(smooth('43.6 16.2, 45.6 16, 47 17', False), 4, '#55514b'); a.disc(50.8 * K, 18.4 * K, 2.6, '#2b2824')
    a.fill('M92 190Q120 84 230 58Q150 110 128 214Z', '#fff', a.blur(7) + ' opacity=".7"')
    return a


def house_points():
    a = Art(512, 512)
    outer = smooth('6 8.4!, 18 4.2, 31 3, 45 4.2, 57 8.4!, 57.6 22, 55 36, 48 47.4, 39 54.6, 29.6 59.4!, 20 54.6, 12 47, 7.4 36, 6 22')
    inner = smooth('9.6 11!, 19.6 7.4, 31 6.4, 43 7.2, 53 10.6!, 53.6 22, 51.2 34.4, 45.2 44.6, 37.6 51, 29.6 55!, 21.8 51, 15 44.4, 10.8 34.4, 9.6 22')
    a.line(outer, 16)
    a.fill(outer, a.lin(50, 30, 470, 440, (0, '#7a5312'), (.2, '#d9b04c'), (.42, '#fff2bb'), (.6, '#c8932c'), (.8, '#6d4708'), (1, '#c79a3e')))
    a.line(inner, 9, '#3e2605')
    a.group(a.clip(inner))
    red = lambda x, y: a.rad(x, y, 230, (0, '#d81a1c'), (.6, '#a80408'), (1, '#6c0004'))
    gold = lambda x, y: a.rad(x, y, 210, (0, '#ffe05a'), (.45, '#f9b40c'), (1, '#e47c00'))
    for (x, y), c in (((0, 0), red(200, 100)), ((236, 0), gold(310, 90)), ((0, 224), gold(200, 250)), ((236, 224), red(290, 270))):
        a.fill(f'M{x} {y}h280v300h-280Z', c)
    a.fill('M236 0V480M0 224H512', '#000')
    a.line('M236 0V480M0 224H512', 13, '#5a3404'); a.line('M234 0V480M0 222H512', 6, '#ffe38a')
    a.fill('M60 60Q240 20 440 70L420 130Q240 70 84 140Z', '#fff', 'opacity=".2"')
    a.fill(inner, a.lin(0, 260, 0, 450, (0, '#000', 0), (1, '#200', .35)))
    a.end()
    for x, y in ((7.8, 14), (55.2, 14), (29.6, 57.2), (31, 4.7)):
        a.disc(x * K, y * K, 8, '#4a2d06'); a.disc(x * K - 1.5, y * K - 1.5, 5, '#ffeeb0')
    return a


def two_houses():
    """Gryffindor against Slytherin, behind the counter of a duel."""
    a = Art(1024, 1024)
    outer = smooth('21 26!, 42 19.6, 64 17.6, 86 19.6, 106.6 26!, 107 44, 104.6 64, 98 82, 84 99, 64 110!, 45 100, 30.4 82, 23.4 64, 21 44')
    inner = smooth('28 31!, 45 25.8, 64 24.4, 83 25.8, 99.6 31!, 99.6 46, 97.6 62, 92 78, 80 92, 64 101.4!, 48.4 92, 36.6 78, 30.4 62, 28 46')
    a.line(outer, 24)
    a.fill(outer, a.lin(170, 140, 850, 860, (0, '#8a5f1a'), (.25, '#e4bf62'), (.45, '#fff0b8'), (.6, '#c39030'), (.85, '#6d460a'), (1, '#b98a34')))
    a.line(inner, 14, '#3b2404')
    a.group(a.clip(inner))
    a.fill('M0 0H1024V1024H0Z', a.rad(420, 300, 460, (0, '#d42024'), (1, '#7c060a')))
    cut = 'M280 670L840 220V1024H280Z'
    a.fill(cut, a.rad(640, 660, 380, (0, '#3d9a1c'), (1, '#0f4c10')))
    a.group('transform="translate(0 0)"')
    a.group(a.clip('M0 0H870L280 655H0Z'))
    # the mane, lock by lock from the back
    red = a.lin(230, 260, 480, 600, (0, '#ffa62e'), (1, '#c44c08'))
    for far, wide, step in ((25, 12, 0), (17.5, 11, 13)):
        for k in range(9):
            t = math.radians(-66 - k * 26 - step)
            q = [(50 + r * math.cos(t - b), 48 + r * math.sin(t - b)) for r, b in ((3, 0), (far * .5, .02), (far * .82, .16), (far * 1.06, .42))]
            lock = taper(', '.join(f'{x:.2f} {y:.2f}' for x, y in q), [wide, wide, wide * .6, .1])
            a.line(lock, 11, '#5a1804'); a.fill(lock, red)
    face = smooth('42 37, 50 34.4, 57 38, 62.6 40.4, 67 41.4, 69.4 43.2, 68.4 46.4, 65.6 48, 60 48.6, 57.4 50.6!, 60.4 53.6, 65.6 53.6!, 66 56.4, 63 59, 57 60.4, 48 59, 41 50')
    a.line(face, 13, '#5a1804'); a.fill(face, a.lin(380, 300, 520, 480, (0, '#ffdc84'), (1, '#f0982c')))
    a.fill(smooth('59 50.4!, 66 48.6!, 65.4 53.4!, 61 52.8'), '#5c0a08'); a.fill(smooth('60.6 51.4, 65 50.6, 70 51.4, 72.6 49.6!, 71.6 53.4, 67 53.6, 62 52.8'), '#e0303a')
    a.fill(straight('66.8 47.4, 64 48.2, 65.6 51.2'), '#fff'); a.fill(straight('64.4 54, 62 53.8, 63.4 51.2'), '#fff')
    a.fill(smooth('65.4 41.2, 69.2 42.8!, 68.6 45.4!, 66 44'), '#3a0c04')
    a.fill(smooth('55.4 43.4!, 58 42, 60.8 44!, 58 44.8'), '#fff4c0'); a.disc(58.6 * K, 43.4 * K, 7, '#2a0800')
    a.line(smooth('53.6 41.2, 57.4 40.4, 61.4 42.6', False), 9, '#7a2a04')
    for t in ('62 45.6, 60 47', '49 41, 47.6 46', '52 54.6, 56 57'): a.line(smooth(t, False), 7, '#b05a10')
    a.end(); a.end()
    silver = a.lin(480, 500, 740, 740, (0, '#f2f7ee'), (1, '#8aa388'))
    body = taper('76 65.6, 67 66.4, 59 71.4, 55.6 78.6, 59.6 85.6, 67.4 87.4, 74 90.6, 76 95.6', [8, 9.6, 10, 9.6, 8.4, 6.6, 4.2, .4])
    jaw = smooth('78 69!, 84 72.6, 91 76!, 88.6 79, 82 78.6, 74 74.4, 71 69')
    skull = smooth('70 61.6, 77 58.8, 84 60, 90 62.4, 95.6 66!, 95.4 69.4, 90 70.6, 84 70, 78 71.6!, 71.4 71')
    for d in (body, jaw): a.line(d, 18, '#0a3208'); a.fill(d, silver)
    a.fill(straight('78 70.6, 92 70, 87 75.4'), '#7c0c16')
    a.line(smooth('82 73, 88 73.4, 93 72.4, 96 74.6', False), 8, '#e0283c'); a.line(smooth('93 72.4, 96.4 71.8', False), 6, '#e0283c')
    a.line(skull, 18, '#0a3208'); a.fill(skull, silver)
    for t in ('92.6 69.6, 89.6 70.4, 91.4 75.4', '86.4 69.8, 84 70.2, 85.4 73.4'): a.fill(straight(t), '#fff')
    for x, y, u, v in ((69.6, 71, 68, 62.6), (63.4, 73.6, 58, 66.6), (60, 77.6, 51.6, 75.4), (60, 80.6, 52.6, 84), (63, 82.4, 59.6, 89)):
        a.line(smooth(f'{x} {y}, {u} {v}', False), 7, '#5f7a5c')
    a.fill(smooth('81.4 64!, 84.6 62.4, 88 65!, 84.6 66'), '#ffd23c'); a.line('M676 502L680 526', 8, '#1a0a00'); a.line(smooth('79 62.6, 84 61, 89.4 64', False), 8, '#29462a')
    a.line('M280 670L840 220', 34, '#5a3806'); a.line('M280 670L840 220', 21, '#ffd766'); a.line('M278 664L836 215', 6, '#fff6cc')
    a.fill('M230 250Q512 170 800 250L780 320Q512 240 250 330Z', '#fff', 'opacity=".18"')
    a.end()
    return a


def pentagon_box():
    """The tray of the wizard cards, its ten places shown."""
    a = Art(512, 512)
    d = straight('32 3.2, 61 26, 50.6 59.4, 13 59.4, 2.8 26')
    a.line(d, 18); a.fill(d, a.lin(60, 60, 440, 470, (0, '#8d857a'), (.5, '#5d574f'), (1, '#3c3732')))
    a.group(a.clip(d))
    for t in ('32 34.6, 32 3', '32 34.6, 60 26.4', '32 34.6, 50 59', '32 34.6, 13.6 59', '32 34.6, 3.6 26.4', '32 34.6, 46.4 14.6', '32 34.6, 55.6 43', '32 34.6, 32 60', '32 34.6, 8.4 43', '32 34.6, 17.6 14.6'):
        p = pts(t); s = f'M{p[0][0]} {p[0][1]}L{p[1][0]} {p[1][1]}'
        a.line(s, 13, '#2a2622'); a.line(s, 6, '#cfc6b6')
    a.line(d, 14, '#d8cfbd', 'opacity=".35"')
    a.end()
    a.disc(256, 277, 15, '#2a2622'); a.disc(256, 277, 10, '#e4dccb')
    return a


def pentagon_pieces():
    """One tenth of the card each, enamelled blue: outline, then which of its sides is the card's outer one."""
    a = Art(1024, 1024)
    for text in ('7.2 4.8, 22.6 15.6, 15.5 25.6, 12.6 18, 7.2 16.2', '44 7.6, 59.4 20.6, 43.6 24.8, 36.4 19', '89.8 7.4, 85 24.2, 71 19.6, 75 15.8, 74 12',
                 '120.4 9, 114.6 26.4, 103 12.6, 106 5', '25 55.4, 5 55.4, 5 49.6, 14 40.2', '57 55.4, 39.4 55.4, 49 40.8, 57 50',
                 '78 58.4, 71.6 41.6, 84 37.8, 88 44.2', '109 57, 103.4 38.8, 120.2 45, 117 48.4, 120 52.6', '5.8 82.4, 19.4 71.6, 27 80, 26 84.4, 21.5 87.8',
                 '41.2 80.4, 56 68.6, 56 80, 52 83, 48.5 90.4'):
        d, p = straight(text), pts(text)
        cx, cy = sum(q[0] for q in p) / len(p), sum(q[1] for q in p) / len(p)
        a.group(a.clip(d))
        a.fill(d, a.lin(cx - 60, cy - 70, cx + 60, cy + 70, (0, '#7f92ee'), (.45, '#4553b4'), (1, '#28307c')))
        for i in range(1, len(p)):
            b, c = p[i], p[(i + 1) % len(p)]
            lit = (b[1] + c[1]) / 2 < cy or (b[0] + c[0]) / 2 < cx - 20
            a.line(f'M{f(b[0])} {f(b[1])}L{f(c[0])} {f(c[1])}', 20, '#d5dcff' if lit else '#151a4c', 'opacity=".9"')
        s = f'M{f(p[0][0])} {f(p[0][1])}L{f(p[1][0])} {f(p[1][1])}'
        a.line(s, 46, '#e2b84e'); a.line(s, 30, INK)
        a.end()
    return a


def pentagon_glow():
    a = Art(1024, 1024)
    d = straight('64 26, 102 56, 88 103, 40 103, 26 56')
    a.line(d, 34, '#fffcc4', a.blur(26)); a.fill(d, '#fffcc4', a.blur(16))
    return a


def wizard():
    a = Art(512, 512)
    d = smooth('31 14.6, 35 18, 37.2 24, 38.4 27.6, 43 29.6, 47 33, 46 36, 41 38.6, 39.6 43, 36 50, 31.4 54, 27 50, 23.6 43, 22.4 39.4, 17 37.4, 15.8 35.4, 19 32, 24.4 28.4, 25.4 23, 27.4 18')
    a.line(d, 14, '#fff27a', a.blur(6)); a.line(d, 12, '#f4ec34')
    a.group(a.clip(d))
    a.fill(d, a.lin(120, 0, 380, 0, (0, '#7a3a9c'), (.5, '#3b2168'), (1, '#5d2a80')))
    for s in ('20 34, 24 33.4', '41.6 32, 39 35.4', '24.4 30.4, 25 37'): a.line(smooth(s, False), 6, '#a773cc')
    hat = smooth('31 14, 34.4 18.4, 36.4 23.6, 38.4 28.4!, 31 26.4, 24.2 28.4!, 26.2 22.6, 28 18')
    a.fill(hat, a.lin(200, 0, 310, 0, (0, '#5c74d8'), (.5, '#2c3c9c'), (1, '#141c58'))); a.line(hat, 5)
    for x, y, r in ((30.4, 19.6, 7), (33, 23.4, 6), (28.4, 24, 5)):
        a.fill(poly([(x * K + (r if j % 2 == 0 else r * .42) * math.sin(j * math.pi / 5), y * K - (r if j % 2 == 0 else r * .42) * math.cos(j * math.pi / 5)) for j in range(10)]), '#ffe36a')
    a.fill(smooth('26.4 27.6, 31 26, 36 27.6, 36.4 32, 34 35, 28.6 35, 26 32'), '#f3c4a0')
    beard = smooth('26 28.6!, 27 32.4, 29.6 32.6, 31.2 31.8, 33 32.6, 35.4 32.4, 36.4 28.6!, 38 33.4, 37.4 41, 35 47.4, 31.4 53.4!, 27.8 47.4, 25 41, 24.6 33.4')
    a.fill(beard, a.lin(200, 0, 304, 0, (0, '#fff'), (.6, '#eef0fb'), (1, '#b7bcdc'))); a.line(beard, 4, '#6c6f94')
    for s in ('27.6 35, 28.4 41, 30.6 49', '31.2 36, 31 43, 31.6 51', '35 35, 34.4 41, 32.6 48'): a.line(smooth(s, False), 4, '#a4a9ce')
    a.fill(smooth('31.2 32.6!, 27.8 33, 26.4 36.4!, 29.6 35.8, 31.2 34.4, 33 35.8, 36 36.4!, 34.6 33'), '#fff'); a.line(smooth('28 36, 30.6 35.4, 31.2 34.2, 32 35.4, 34.6 36', False), 3, '#8d92ba')
    for x in (29, 33.6):
        a.disc(x * K, 29.6 * K, 9, '#fff', 'stroke="#c99a2c" stroke-width="3"'); a.disc(x * K, 29.8 * K, 4, '#1c3a80')
    a.line('M242 237H258', 3, '#c99a2c'); a.line(smooth('31.2 29.6, 30.6 31.6, 31.8 31.8', False), 4, '#b87a58')
    a.line(smooth('27.2 27.8, 29 27.2, 30.4 28', False), 5, '#fff'); a.line(smooth('32.4 28, 33.8 27.2, 35.6 27.8', False), 5, '#fff')
    a.end()
    return a


def scar():
    a = Art(256, 512)
    d = straight('6.6 4, 21 4, 21.8 13, 22.4 18, 24.2 18, 24.2 24, 21.8 25, 22.4 31, 24.2 31, 24.2 38, 22.2 39, 23.2 48, 24.4 61.4, 20 55, 13.4 43, 8.6 36, 7 31.4, 11.6 31, 10 24, 7.2 18.4, 12 17.6, 9.4 11')
    a.line(d, 11); a.fill(d, '#fffaf0')
    e = straight('10 6.6, 18.8 6.6, 20 19.6, 21.8 20.4, 21.8 22.4, 19.2 23.6, 20.6 33, 21.8 33.6, 21.6 36, 19.8 37.2, 21 47, 22 54.4, 16 44, 11.4 36, 10.8 33.6, 14.4 33.4, 12.4 22.6, 11 20.4, 14.6 19.4')
    a.fill(e, a.lin(0, 50, 0, 440, (0, '#8a4a08'), (.35, '#c9801c'), (.7, '#f2bd54'), (1, '#ffe9ae')))
    a.line(e, 4, '#5e3004', 'opacity=".7"')
    a.line('M96 66L118 158L108 164L130 176L142 262L112 276L160 372', 5, '#ffe9a8', 'opacity=".75"')
    a.line('M140 60L152 168M154 196L160 270M162 300L172 400', 4, '#6a3804', 'opacity=".45"')
    return a


def tube(kind):
    """The life meters' glass tube and what fills it. The game lays the pieces end to end, so whatever runs off a side
    is even along it."""
    a = Art(128, 256)
    if kind == 'mid': d, shape = 'M-20 84H148M-20 172H148', 'M-20 84H148V172H-20Z'
    elif kind == 'right': d = 'M-20 84H88Q108 84 108 104V152Q108 172 88 172H-20'; shape = d + 'Z'
    else: d = 'M148 84H40Q20 84 20 104V152Q20 172 40 172H148'; shape = d + 'Z'
    a.fill(shape, a.lin(0, 88, 0, 170, (0, '#000', .72), (.3, '#000', .42), (.75, '#000', .36), (1, '#1c1c24', .6)))
    a.line(d, 28); a.line(d, 15, '#f4f1ee')
    # the lower side of the rim in shade
    if kind == 'mid': low = 'M-20 177H148'
    elif kind == 'right': low = 'M-20 177H88Q101 177 107 168'
    else: low = 'M148 177H40Q27 177 21 168'
    a.line(low, 5, '#a9a2a8')
    return a


def juice(end, red):
    a = Art(128, 256)
    c = ('#ffb09a', '#f02a1c', '#8c0808') if red else ('#e6ff9a', '#7ee018', '#2f7c06')
    x0, x1 = (32, 148) if end == 'left' else (-20, 92) if end == 'right' else (-20, 148)
    r = 0 if not end else 18
    d = f'M{x0+r} 108H{x1-r}' if r else f'M{x0} 108H{x1}V148H{x0}Z'
    if r:
        d = (f'M{x0+18} 108H{x1}V148H{x0+18}A20 20 0 0 1 {x0+18} 108Z' if end == 'left' else f'M{x0} 108H{x1-16}A20 20 0 0 1 {x1-16} 148H{x0}Z')
    a.fill(d, a.lin(0, 108, 0, 148, (0, c[0]), (.35, c[1]), (1, c[2])))
    a.line(d, 5, c[2], 'opacity=".8"')
    return a


PURPLE = ('#f3b4f6', '#c266cc', '#7c1f86', '#4e0f5a')


def facets(a, corners, tones, w=13):
    """A cut stone: one tone for every side, from the middle."""
    p = [(x * K, y * K) for x, y in corners[1:]]
    c = (corners[0][0] * K, corners[0][1] * K)
    a.line(poly(p), 2 * w)
    for i, tone in enumerate(tones):
        b, d = p[i], p[(i + 1) % len(p)]
        a.fill(poly([c, b, d]), tone, f'stroke="{tone}" stroke-width="1.5"')
    for i in range(len(p)):
        a.line(f'M{f(c[0])} {f(c[1])}L{f(p[i][0])} {f(p[i][1])}', 3, '#ffd9ff', 'opacity=".45"')


def arrows():
    a = Art(512, 512)
    l, m, d, e = PURPLE
    facets(a, [(8.6, 16), (2.2, 1.8), (30, 16), (2.2, 29.8), (6.4, 16)], [l, d, m, e])
    facets(a, [(55.4, 16), (61.8, 1.8), (57.6, 16), (61.8, 29.8), (34, 16)], [e, m, d, l])
    facets(a, [(48.6, 37), (36, 34), (48.6, 35.4), (61.4, 34), (48.6, 47)], [m, m, e, l])
    facets(a, [(15.6, 59.6), (3.2, 62), (15.6, 49), (28.4, 62), (15.6, 60.6)], [l, e, d, d])
    return a


def frame():
    a = Art(512, 512)
    a.add(f'<rect x="20" y="20" width="472" height="464" rx="56" fill="none" stroke="{INK}" stroke-width="40"/>')
    a.add(f'<rect x="20" y="20" width="472" height="464" rx="56" fill="none" stroke="{a.lin(0, 0, 512, 512, (0, "#fff"), (.5, "#e9e4d8"), (1, "#fff"))}" stroke-width="24"/>')
    return a


def box():
    a = Art(256, 256)
    a.add(f'<rect x="42" y="50" width="172" height="164" rx="16" fill="none" stroke="{INK}" stroke-width="32"/>')
    a.add('<rect x="42" y="50" width="172" height="164" rx="16" fill="none" stroke="#4a3a28" stroke-width="7"/>')
    return a


def tick():
    a = Art(256, 256)
    d = smooth('4 16!, 7.6 13.6, 11.6 12.6, 14.2 16.4!, 18.4 11.6, 23 7.2, 28.6 4!, 28.4 12.4!, 22 16.4, 15.4 23!, 10 19.4')
    a.line(d, 9, '#5c0004'); a.fill(d, a.lin(60, 40, 170, 190, (0, '#ff6a5c'), (.4, '#ee1418'), (1, '#a80008')))
    a.line(smooth('6.4 15.6, 11 14, 14.2 18.4!, 20 11.8, 26.6 6.6', False), 5, '#ffb3a6', 'opacity=".85"')
    return a


def blank_card():
    a = Art(256, 256)
    d = straight('16 1.4, 31.4 12.6, 25.6 30.8, 6.4 30.8, .6 12.6')
    a.fill(d, a.lin(40, 30, 220, 240, (0, '#fff'), (1, '#d3d3d3')), 'stroke="#f4f4f4" stroke-width="7" stroke-linejoin="round"')
    a.fill(straight('16 5, 28 13.8, 23.4 27.8, 8.6 27.8, 4 13.8'), '#e6e6e6')
    return a


def held_card():
    a = Art(256, 256)
    outer, inner = '16 1.4, 31.6 12.6, 25.6 31.4, 6.4 31.4, .4 12.6', '16 5.6, 27.4 14, 23 27.6, 9 27.6, 4.6 14'
    o, i = pts(outer), pts(inner)
    a.line(straight(outer), 5, '#1a1c50')
    for k, c in enumerate(('#5a62bc', '#262a78', '#20246a', '#7d88dc', '#d9defa')):
        a.fill(poly([o[k][:2], o[(k + 1) % 5][:2], i[(k + 1) % 5][:2], i[k][:2]]), c, f'stroke="{c}" stroke-width="1.5"')
    a.fill(straight(inner), a.lin(60, 40, 190, 220, (0, '#6a76dc'), (.5, '#474fae'), (1, '#333a8c')))
    a.line(straight(inner), 3, '#e2b84e')
    # a wizard's hat, as on the lid of a frog's box
    a.fill(smooth('16 10!, 18.2 14.6, 19.6 19.4!, 23 21.4!, 16 23.4, 9 21.4!, 12.4 19.4!, 13.8 14.6'), '#e9c766', 'opacity=".9"')
    a.line(smooth('12.4 19.4, 16 20.6, 19.6 19.4', False), 6, '#474fae')
    return a


def card_border():
    a = Art(512, 512)
    d = straight('32 12.6, 52.2 27.4, 44.6 51.4, 19.4 51.4, 11.8 27.4')
    a.line(d, 27); a.line(d, 15, a.lin(90, 90, 430, 420, (0, '#a8782a'), (.3, '#fff0ae'), (.55, '#d6a53a'), (.8, '#8c5c14'), (1, '#f0cf78')))
    return a


def star():
    a = Art(256, 256)
    p = [(133 + (66 if j % 2 == 0 else 31) * math.sin(j * math.pi / 5), 126 - (66 if j % 2 == 0 else 31) * math.cos(j * math.pi / 5)) for j in range(10)]
    a.line(poly(p), 24, '#120400', a.blur(5)); a.line(poly(p), 15, '#7c1f04')
    for j in range(10):
        a.fill(poly([(133, 126), p[j], p[(j + 1) % 10]]), ('#ffd21e', '#ff8a12')[j % 2] if j < 5 else ('#ff9a14', '#ffc21a')[j % 2], 'stroke="#ff9a14" stroke-width="1"')
    a.disc(133, 122, 27, '#fff27a', a.blur(8))
    return a


def little_harry():
    """Where Harry is, on the map: school robes, the lining and the scarf's red."""
    a = Art(256, 256)
    robe = smooth('10.6 11.8, 7.6 15.4, 5.6 19.4, 7.8 21.8, 11 20!, 10.8 24, 9.4 28!, 13 29.2, 15.7 28.4, 18.4 29.2, 22 28!, 20.8 24, 20.6 20!, 23.8 21.8, 26 19.4, 24 15.4, 21 11.8')
    a.line(robe, 12); a.fill(robe, a.lin(50, 0, 210, 0, (0, '#17151d'), (.3, '#393645'), (.5, '#15131a'), (.75, '#353241'), (1, '#121017')))
    a.fill(straight('14 14, 17.6 14, 18.8 28.6, 12.8 28.6'), '#6e6a74'); a.line('M126 170V228', 4, '#3a3742')
    a.fill(straight('13.4 13.4, 18.2 13.4, 18.4 21, 13.2 21'), '#8d1a1e'); a.fill(straight('14.6 13.4, 17 13.4, 15.8 16.4'), '#f1eee6')
    a.fill(straight('15.2 14.2, 16.4 14.2, 16.6 19, 15.8 20.2, 15 19'), '#d9a520')
    for s in ('12.6 13, 12.8 20, 11.6 28.4', '19 13, 18.8 20, 20 28.4', '6 19.2, 8 21.4', '25.6 19.2, 23.6 21.4'): a.line(smooth(s, False), 7, '#c4161c')
    a.line('M80 100L72 150M174 100L182 150', 4, '#4d495a')
    hair = smooth('11.2 9.6, 10.6 5.4, 13 2.4, 15 2.8, 17 1.6!, 18.4 2.8, 20.8 5, 20.6 9.6, 19 11, 12.6 11')
    face = smooth('12 6.6, 15.8 4.8, 19.6 6.6, 19.4 10, 17.6 12.6, 15.8 13.4, 14 12.6, 12.2 10')
    a.line(hair, 12); a.line(face, 12); a.fill(face, a.lin(90, 0, 160, 0, (0, '#ffdcc0'), (1, '#e8ac88')))
    a.fill(smooth('11.2 9.6, 10.4 5.4, 13 2.4, 15 2.8, 17 1.4!, 18.4 2.8, 20.8 5, 20.6 9.4!, 19.4 7.2!, 18.4 8!, 17.4 6!, 16 7.4!, 15 5.8!, 13.6 7.8!, 12.6 7!'), a.lin(90, 20, 150, 70, (0, '#4b4450'), (1, '#151217')))
    for x in (14, 17.7): a.disc(x * K, 9.2 * K, 9, '#fff', 'fill-opacity=".45" stroke="#1a1518" stroke-width="3.4"'); a.disc(x * K, 9.3 * K, 3.4, '#1f6a2c')
    a.line('M121 73H132', 3, '#1a1518'); a.line(smooth('14.8 11.6, 15.8 12, 16.8 11.6', False), 3.4, '#9a4a3a')
    a.line('M130 46L126 53L131 54L127 60', 2.6, '#c0392b')
    return a


def snitch(a, ox=0, oy=0, k=1):
    """Gold ball, engraved; ribbed wings that fold into it."""
    a.group(f'transform="translate({ox} {oy}) scale({k})"')
    g = a.lin(0, 50, 0, 150, (0, '#fff2b8'), (.45, '#eeb63c'), (1, '#9a5a10'))
    for side in (1, -1):
        a.group(f'transform="translate(240 0) scale({side} 1)"')
        wing = smooth('5 14.6, 11 14, 17 10.6, 23 7.4, 30.4 5.6!, 30 9.6, 27.4 13, 22.4 16, 15 17.8, 6 18')
        a.line(wing, 13); a.fill(wing, g)
        a.line(smooth('5 15.4, 11.4 15, 17.4 11.8, 23.4 8.6, 29.6 6.6', False), 7, '#fff6cf')
        for j in range(9):
            x = 11.4 + j * 2; y = 14.2 - max(0, x - 12) * .46
            a.line(smooth(f'{x} {y+1.2}, {x-.3} {y+2.4}, {x+.2} {min(17.4, y+4.6 - max(0, j-5)*.8)}', False), 3.6, '#7a4408')
        a.end()
    a.disc(240, 142, 60, INK); a.disc(240, 142, 53, a.rad(222, 112, 92, (0, '#fffbe0'), (.25, '#ffdf78'), (.6, '#dc9a24'), (1, '#7a4006')))
    for d in ('M190 138Q240 162 290 138', 'M190 146Q240 170 290 146', 'M240 160V195', 'M206 104Q240 122 274 104'): a.line(d, 4, '#7c4608')
    for x in (212, 268): a.line(f'M{x} 124q-12 -4 -10 -12q8 -4 12 4q-2 6 -8 4', 3.6, '#7c4608')
    a.line('M212 176q14 -10 22 2M268 176q-14 -10 -22 2', 3.6, '#7c4608')
    a.add('<ellipse cx="220" cy="106" rx="15" ry="8" transform="rotate(-30 220 106)" fill="#fff" opacity=".9"/>')
    a.end()


def snitch_mark():
    a = Art(512, 256)
    snitch(a, 6, 0, 1.0)
    return a


def coin_rim(back, edge):
    a = Art(512, 512)
    a.disc(256, 252, 150, INK)
    a.disc(256, 252, 143, a.lin(150, 130, 360, 380, (0, '#fffbe0'), (.35, '#e8bd62'), (.6, '#a06a1c'), (1, '#4a2a06')))
    a.disc(256, 252, 124, INK); a.disc(256, 252, 121, a.rad(230, 210, 180, (0, back), (1, edge)))
    a.group(a.clip(circle(256, 252, 121)))
    return a


def disc_gryffindor():
    a = coin_rim('#ffd9a0', '#c97a34')
    # Harry, three quarters to the right, in the team's red
    robe = smooth('14 50!, 17 45, 23 42, 29 41!, 33 45.4, 37.4 41.4!, 43 43, 48 50!')
    a.line(robe, 10); a.fill(robe, a.lin(0, 330, 0, 390, (0, '#d21a1c'), (1, '#6c0006'))); a.fill(straight('28.6 41, 33.2 46.4, 37.6 41.4, 36 39, 30 39'), '#e9b78f')
    a.line(smooth('28.4 41, 33 46.6!, 37.8 41.4', False), 11, '#f0b81c')
    face = smooth('25.6 27, 30 23.4, 36 23, 40.4 26, 41 31, 40.4 36, 37.6 41, 33.6 43, 29.6 40.6, 26.4 35.4')
    a.line(face, 10); a.fill(face, a.lin(200, 0, 330, 0, (0, '#d98f68'), (.4, '#fbcfa8'), (1, '#ffe3c4')))
    ear = smooth('25.4 31, 23.4 31, 23.8 34.6, 26.4 36.4'); a.line(ear, 7); a.fill(ear, '#e09a72')
    hair = smooth('24.4 34!, 21.4 30, 21 24.6, 23.4 20.4!, 26 20.6, 28 17.8!, 31 18.8, 34 17!, 36 18.6, 39.6 18.4!, 41.4 21.6, 43.4 23!, 42.6 28, 41 31!, 40 26.4!, 37 27.4!, 36.4 24.4!, 32 28!, 31.4 25!, 27.8 30!, 26.4 28.6!')
    a.line(hair, 7); a.fill(hair, a.lin(180, 140, 300, 230, (0, '#4a3630'), (.5, '#1e1412'), (1, '#0c0606')))
    for d in ('24 26, 26.4 22', '29 23, 31.4 20', '35 21.6, 38 20.4'): a.line(smooth(d, False), 4, '#7a5a4a')
    for x, r in ((31.6, 19), (38.2, 16)):
        a.disc(x * K, 32 * K, r, '#fff', 'fill-opacity=".5" stroke="#1a1214" stroke-width="5"'); a.disc((x + .4) * K, 32.2 * K, 6.4, '#2c7a34'); a.disc((x + .4) * K, 32.2 * K, 3, '#000')
    a.line('M271 254H288', 5, '#1a1214'); a.line('M234 254L212 250', 5, '#1a1214')
    a.line(smooth('35.6 32.6, 36.8 35.4, 35 36', False), 4.6, '#a8603e'); a.line(smooth('31.6 38.6, 34.4 39.4, 36.8 38.4', False), 5, '#8c3c2c')
    a.line(smooth('29 28.8, 31.8 28, 33.6 28.8', False), 5, '#1e1412'); a.line('M283 210L277 219L285 221L279 230', 4, '#c0392b')
    a.end(); return a


def disc_hufflepuff():
    a = coin_rim('#5a1f8a', '#1c0530')
    d = smooth('20 52!, 18.6 42, 19.4 34, 23 28, 26 25!, 28.4 25.6, 33 25.4, 38 27, 43 28.8, 45.6 30.4, 44.6 32.8, 40 34, 36 36.4!, 42 37.4!, 40.6 40, 36 41.4, 33.6 46, 34 52!')
    a.line(d, 11); a.fill(d, a.lin(150, 200, 330, 380, (0, '#ffe45c'), (.5, '#f8bc10'), (1, '#c87c04')))
    a.fill(smooth('43.6 29.8, 38.4 28.2, 32 27.6, 26.6 30.4, 23 37, 22.4 46!, 26.6 46!, 27 38, 30 33.4, 35 31.6, 40 31.4'), '#421a02')
    a.disc(35 * K, 29.8 * K, 9, '#fff6c8'); a.disc(35.4 * K, 29.8 * K, 4.6, '#000'); a.disc(44.6 * K, 30.8 * K, 9, '#160700')
    a.line(smooth('36 36.4, 31.6 36, 29.6 37.6', False), 6, '#7a4604'); a.fill(straight('38 35.4, 40 34.6, 39.4 37.4'), '#fff')
    a.fill(smooth('24.6 27.6, 23.6 24!, 27.4 24.4, 28.4 27'), '#f8bc10', f'stroke="{INK}" stroke-width="6"')
    a.end(); return a


def disc_ravenclaw():
    a = coin_rim('#1c2f9c', '#040a38')
    d = smooth('46 52!, 47 42, 44 33, 39.6 26.6, 34 22.6, 29 21.8, 22.6 21.6, 17.6 24!, 22 25, 25.6 26.2!, 19.6 28.4!, 25 30, 28.4 31, 30 35.6, 28.6 42, 27.6 52!')
    a.line(d, 11); a.fill(d, a.lin(170, 180, 370, 390, (0, '#f0f4ff'), (.45, '#a3afd2'), (1, '#e9edf8')))
    a.fill(smooth('28.6 21.8, 34 22.6, 39.6 26.8, 43.6 33, 40 36.6!, 38.4 33.6!, 36.4 37.6!, 34.6 33.8!, 32.4 36.8!, 31 32, 27.6 28.6, 26.4 24.6'), a.lin(220, 180, 330, 290, (0, '#8c9ac8'), (1, '#46548c')))
    for t in ('33 39, 34 43', '37 40, 38.6 45', '41.4 38, 42.6 42', '30.8 41, 31 46'): a.line(smooth(t, False), 5, '#7c88ae')
    a.disc(30.2 * K, 25.6 * K, 9, '#ffe8a0'); a.disc(30 * K, 25.6 * K, 5, '#000')
    a.line(smooth('19.4 24, 23.4 23.6, 26.4 24.4', False), 4, '#5a668e')
    a.end(); return a


def disc_slytherin():
    a = coin_rim('#147a34', '#022a10')
    silver = a.lin(170, 170, 360, 400, (0, '#fff'), (.5, '#c4bccb'), (1, '#8e8698'))
    body = taper('27 27, 30.6 22.8, 36 22.4, 40.6 25.6, 41 31, 36 35, 29 38, 25.4 42.6, 27 50', [4, 5.6, 6, 6.2, 6.4, 6.6, 7, 7.4, 8])
    head = smooth('32 23, 28 22, 23.6 24, 19.4 28.4, 18.6 31.4!, 22 32, 26 30.6!, 24 33.4!, 27.4 34, 31 30.6, 33 27')
    a.line(body, 13, '#04180a'); a.fill(body, silver)
    for x, y, u, v in ((36.4, 19.6, 36, 25), (43, 23.6, 38.4, 27), (44, 32, 38.4, 30), (38, 38, 34.6, 33), (31, 41, 27.4, 35.6), (28.6, 43.6, 22, 41.4)): a.line(smooth(f'{x} {y}, {u} {v}', False), 5, '#5f5868')
    a.line(smooth('21 31.6, 18.4 35, 16.4 35.6', False), 6, '#e0283c'); a.line(smooth('18.4 35, 18.6 37.6', False), 5, '#e0283c')
    a.line(head, 13, '#04180a'); a.fill(head, silver)
    a.fill(smooth('23.6 27.6!, 26 25.6, 28.4 27!, 26 28.2'), '#f2cf3a'); a.line('M208 212V224', 4, '#000'); a.line(smooth('22.6 26.4, 26 24.2, 29.4 26', False), 5, '#4a4454')
    a.line(smooth('20 30.6, 23.6 30, 26 28.8', False), 4, '#4a4454')
    a.end(); return a


def broom():
    """The Nimbus of the film along the boost's bar: mahogany, brass, a full tail. The game shows as much of it as
    there is boost."""
    a = Art(2048, 512)
    # handle
    path = smooth('86 30.5, 104 30.4, 117 27, 128 20.4, 140 18, 160 17.6, 200 17.6, 226 17.8, 240 17', False)
    a.line(path, 52); a.line(path, 34, '#5a1c08'); a.line(path, 26, '#a8461a')
    a.group('transform="translate(0 -6)"'); a.line(path, 8, '#f0a060', 'opacity=".9"'); a.end()
    tip = smooth('222 14.8!, 236 13.6, 242.6 15.2, 242 21!, 234 24.4, 226 21.4')
    a.line(tip, 16); a.fill(tip, a.lin(1780, 110, 1900, 190, (0, '#c86a2c'), (1, '#4e1604'))); a.line('M1808 150H1900', 9, '#f2c24e')
    # the tail, twig by twig
    tail = smooth('78 24.6, 66 22, 50 21, 34 24, 20 30.4, 15.4 34!, 24 36.4, 36 40.4, 52 41.4, 68 39.4, 78 36.4')
    a.line(tail, 20); a.fill(tail, a.lin(0, 170, 0, 330, (0, '#d98a34'), (.4, '#a3551c'), (1, '#4c1e08')))
    a.group(a.clip(tail))
    for j in range(17):
        v = j / 16
        y0, y1, y2 = 25 + v * 11, 21.4 + v * 19.6, 31 + v * 4.4
        a.line(smooth(f'78 {y0:.1f}, 52 {y1:.1f}, 32 {(y1*.55+y2*.45):.1f}, 15 {y2:.1f}', False), 5 if j % 2 else 7, ('#f0b45e', '#3e1604', '#c87830')[j % 3], 'opacity=".85"')
    a.end()
    for j in range(5): a.line(smooth(f'{30-j*2} {25.6+j*3.2:.1f}, {20-j} {27+j*2.6:.1f}', False), 6, '#a3551c')
    # brass bands and the foot rest
    for x, h in ((74.5, 7.4), (80.5, 6.6), (86.5, 5.6)):
        a.add(f'<rect x="{x*K:.0f}" y="{(30.4-h)*K:.0f}" width="42" height="{2*h*K:.0f}" rx="12" fill="{a.lin(0, (30.4-h)*K, 0, (30.4+h)*K, *GOLD)}" stroke="{INK}" stroke-width="9"/>')
    rest = smooth('90 34, 96 40, 99 46, 98 51', False)
    a.line(rest, 26); a.line(rest, 13, '#e0ac42'); a.line('M768 408H812', 26); a.line('M768 408H812', 13, '#f4cf72')
    return a


def pitch():
    """The Quidditch pitch from above, the ground the seekers' marks move on."""
    a = Art(2048, 512)
    cx, rx, ry = 1024, 538, 214
    e = lambda y, x, r, c, extra='': a.add(f'<ellipse cx="{cx}" cy="{y}" rx="{x}" ry="{r}" fill="{c}" {extra}/>')
    e(274, rx + 14, ry + 14, INK); e(274, rx, ry, a.lin(500, 0, 1560, 0, (0, '#4e2a08'), (.3, '#d9a24c'), (.55, '#8e5a1c'), (.8, '#e8bc68'), (1, '#4e2a08')))
    for k in range(27):
        t = math.radians(8 + k * 6.3); a.line(f'M{f(cx+rx*math.cos(t))} {f(238+ry*.98*math.sin(t))}V{f(272+ry*math.sin(t))}', 5, '#4a2806', 'opacity=".7"')
    e(238, rx, ry - 6, '#f0d08a'); e(238, rx - 12, ry - 14, a.rad(960, 200, 520, (0, '#7cae4a'), (.7, '#4c7f2c'), (1, '#2f5a1c')))
    a.group(a.clip(f'M{cx-rx+12} 238A{rx-12} {ry-14} 0 1 1 {cx+rx-12} 238A{rx-12} {ry-14} 0 1 1 {cx-rx+12} 238Z'))
    for k in range(-5, 6, 2): a.fill(f'M{cx+k*96-48} 0h96v512h-96Z', '#fff', 'opacity=".07"')
    a.end()
    for s in (-1, 1):
        a.add(f'<ellipse cx="{cx+s*372}" cy="238" rx="88" ry="104" fill="#d8cfa8" fill-opacity=".45" stroke="#f4f0d8" stroke-width="6"/>')
        for dy, r in ((-46, 15), (0, 19), (46, 15)): a.add(f'<ellipse cx="{cx+s*392}" cy="{238+dy}" rx="{r*.6:.0f}" ry="{r}" fill="none" stroke="#fff6c0" stroke-width="7"/>')
    a.line(f'M{cx} 40V436', 7, '#f4f0d8'); a.add(f'<ellipse cx="{cx}" cy="238" rx="78" ry="62" fill="none" stroke="#f4f0d8" stroke-width="7"/>')
    return a


def lettered(box, text, font='CrimsonText-SemiBold', slant=.16):
    """The words of a font as a path, leaning, filling the box (left, top, right, bottom in texels)."""
    from fontTools.pens.boundsPen import BoundsPen
    from fontTools.pens.svgPathPen import SVGPathPen
    from fontTools.pens.transformPen import TransformPen
    from fontTools.ttLib import TTFont
    t = TTFont(f'{pathlib.Path(__file__).parents[2]}/rust/crates/hp2-ui/assets/fonts/{font}.ttf')
    glyphs, names = t.getGlyphSet(), t.getBestCmap()
    def lay(pen, m):
        x = 0
        for c in text:
            g = glyphs[names[ord(c)]]
            g.draw(TransformPen(pen, m.translate(x, 0))); x += g.width
    from fontTools.misc.transform import Transform
    b = BoundsPen(glyphs); lay(b, Transform(1, 0, slant, 1, 0, 0)); x0, y0, x1, y1 = b.bounds
    l, u, r, d = (v * K for v in box)
    sx, sy = (r - l) / (x1 - x0), (d - u) / (y1 - y0)
    p = SVGPathPen(glyphs, ntos=f); lay(p, Transform(sx, 0, 0, -sy, l - x0 * sx, d + y0 * sy).transform((1, 0, slant, 1, 0, 0)))
    return p.getCommands()


def gilded(w, h, *words, ink=4, bevel=1.4, **k):
    """Letters of gold on a thick black edge: a race's countdown, its laps and places."""
    a = Art(w * K, h * K)
    ds = [lettered(box, text, **k) for text, box in words]
    for d in ds: a.line(d, 2 * ink * K)
    for d, (_, (l, t, r, b)) in zip(ds, words):
        a.fill(d, a.lin(0, t * K, 0, b * K, (0, '#ffd878'), (.3, '#eeb040'), (.75, '#d9962a'), (1, '#b86a14')))
        a.group(a.clip(d))
        s = bevel * K
        a.line(d, 2 * s, '#b0661a', f'transform="translate({f(s*.75)} {f(-s*.4)})"')
        a.line(d, 1.5 * s, '#ffcf5c', f'transform="translate({f(-s*.7)} 0)"')
        a.line(d, 1.5 * s, '#fff1cc', f'transform="translate({f(-s*.1)} {f(s*.62)})"')
        a.line(d, 3, '#5a2c06'); a.end()
    return a


def name_sign(text, first, rest, lit=False):
    """Harry's and Fred's names over the gnomes' scores: small capitals, carved and gilded."""
    a = Art(128 * K, 32 * K)
    ds = [(lettered(b, t, 'Cinzel-Bold', 0), b) for t, b in ((text[0], first), (text[1:].upper(), rest))]
    if not lit:
        for d, _ in ds: a.fill(d, '#000', a.blur(12) + ' opacity=".7" transform="translate(16 26)"')
    for d, _ in ds: a.line(d, 26, '#3a1602' if not lit else '#6a2c04')
    for d, b in ds:
        a.fill(d, '#fff' if lit else a.lin(0, b[1] * K, 0, b[3] * K, (0, '#fff0b8'), (.45, '#eec86a'), (1, '#c4923a')))
        a.group(a.clip(d)); a.line(d, 9, '#ffe0c0' if lit else '#8a5a18', 'transform="translate(3 -4)" opacity=".8"')
        if not lit: a.line(d, 6, '#fffbe4', 'transform="translate(-2 3)"')
        a.end()
    return a


def name_glow(x0, x1):
    a = Art(128 * K, 64 * K)
    d = f'M{x0*K} 256Q{x0*K} 172 {(x0+9)*K} 172L{(x1-10)*K} 184Q{x1*K} 192 {x1*K} 266Q{x1*K} 336 {(x1-12)*K} 340L{(x0+16)*K} 328Q{x0*K} 312 {x0*K} 256Z'
    a.fill(d, '#000', a.blur(36) + ' opacity=".5"'); a.fill(d, '#bdbb88', a.blur(9)); a.fill(d, '#dcd9a4', a.blur(24) + ' opacity=".4"')
    return a


def counter(a, x, y, digit=None, flat=1.0, soft=0):
    """A gold counter of a score, a number stamped in it."""
    x, y, rx, ry = x * K, y * K, 13.2 * K, 11.4 * K * flat
    e = lambda rx, ry, c, extra='', dy=0: a.add(f'<ellipse cx="{f(x)}" cy="{f(y+dy)}" rx="{f(rx)}" ry="{f(ry)}" fill="{c}" {extra}/>')
    if soft:
        e(rx * .8, ry, '#d08a3c', a.blur(soft) + ' opacity=".9"'); return
    e(rx, ry, '#4a1c08'); e(rx - 5, ry - 6, a.lin(0, y - ry, 0, y + ry, (0, '#f6dca0'), (.5, '#dc9a46'), (.85, '#a04c1c'), (1, '#5a2008')), dy=-2)
    e(rx - 13, ry - 14, a.rad(x + 26, y - 42, 150, (0, '#ffdf98'), (.4, '#e6a654'), (1, '#c0702c')), dy=-3)
    a.line(f'M{f(x-rx*.72)} {f(y-ry*.5)}Q{f(x)} {f(y-ry*1.02)} {f(x+rx*.72)} {f(y-ry*.5)}', 4, '#fff2cc', 'opacity=".8"')
    if digit is None: return
    w = 3.4 if digit == '1' else 5.2
    X, Y = x / K, y / K
    d = lettered((X - w, Y - 8.2, X + w, Y + 8), digit, 'CrimsonText-SemiBold', 0)
    a.line(d, 8, '#ffe6ae', 'transform="translate(3 5)" opacity=".6"'); a.line(d, 5, '#120602'); a.fill(d, '#120602')


def counters(spin):
    a = Art(128 * K, 128 * K)
    for n in range(10): counter(a, 16 + n % 4 * 32, 15.5 + n // 4 * 32, str(n))
    if spin:
        counter(a, 78, 80, soft=16); counter(a, 111, 79, flat=.42, soft=12); counter(a, 16, 111.5, flat=.3)
    else:
        counter(a, 80, 79.5); counter(a, 112, 79.5)
    return a


def ring():
    """A ring flown through, on the row of them: a plain gold hoop."""
    a = Art(64 * K, 64 * K)
    hoop = lambda x, y, r, w, c, extra='': a.add(f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{c}" stroke-width="{w}" {extra}/>')
    hoop(262, 262, 130, 34, '#000', a.blur(12) + ' opacity=".7"')
    hoop(246, 244, 134, 34, INK); hoop(242, 238, 134, 27, a.lin(120, 110, 360, 370, *GOLD))
    hoop(242, 238, 141, 4, '#ffefb0', 'opacity=".55"'); hoop(242, 238, 126, 5, '#5a3006', 'opacity=".7"')
    a.line('M118 206A130 130 0 0 1 206 113', 9, '#fffbe0'); a.line('M330 336A130 130 0 0 1 270 366', 7, '#ffe9a0')
    return a


def ring_glow():
    a = Art(128 * K, 128 * K)
    for r, w, o, b in ((226, 90, .22, 44), (222, 40, .2, 20)):
        a.add(f'<circle cx="512" cy="512" r="{r}" fill="none" stroke="#d8d8a8" stroke-width="{w}" opacity="{o}" {a.blur(b)}/>')
    return a


def streaks(deep, mid, light, hot):
    """A ring as a flyer sees it pass: two sweeps of light that thin out at the sides."""
    a = Art(64 * K, 64 * K)
    def sweep(up, r0, thick, off, c, b, o=1):
        q, n = [], 40
        for side in (1, -1):
            for i in range(n + 1):
                i = i if side > 0 else n - i
                t = math.radians(180 + 176 * i / n + 2) if up else math.radians(176 * i / n + 2)
                w = thick * math.sin(math.pi * i / n) ** .8 / 2
                q.append((256 + (r0 + off + side * w) * math.cos(t), 250 + (r0 + 26 + off + side * w) * math.sin(t)))
        a.fill(poly(q), c, (a.blur(b) if b else '') + f' opacity="{o}"')
    for up in (True, False):
        sweep(up, 180, 66, 0, deep, 5, .8); sweep(up, 178, 50, 0, mid, 2)
        sweep(up, 190, 16, 0, light, 3, .9); sweep(up, 168, 12, 0, light, 3, .7)
    a.line('M82 200Q92 130 140 84', 20, hot, a.blur(6)); a.line('M392 90Q428 128 436 190', 16, light, a.blur(5)); a.line('M110 380Q150 440 220 462', 10, hot, a.blur(5))
    return a


def clock():
    """The clock of a challenge: a sunburst frame, cast and gilded, about a face of mother-of-pearl."""
    a = Art(128 * K, 128 * K)
    quarter = '60.5 2!, 57.6 9.6!, 55.4 7.6!, 54.4 12.4!, 50.6 9.6!, 50.4 15, 46.6 20.6, 40.4 21.4, 34.6 17, 30 10.6!, 32.6 18, 34 26, 31.4 34, 24 39.6, 18.6 45, 13.6 52.6, 1.6 60.5!'
    cx, cy = 60.5 * K, 60.5 * K
    p = pts(quarter)
    # one corner and its three reflections make the whole edge
    q1 = [(x / K, y / K, c) for x, y, c in p]
    side = q1 + [(x, 121 - y, c) for x, y, c in q1[-2::-1]]
    whole = side + [(121 - x, y, c) for x, y, c in side[-2:0:-1]]
    edge = smooth(', '.join(f'{x} {y}' + ('!' if c else '') for x, y, c in whole))
    gold = a.lin(180, 100, 800, 900, (0, '#fff6b8'), (.25, '#f4d24a'), (.5, '#d8a826'), (.75, '#a87a14'), (1, '#6e4a08'))
    a.line(edge, 44); a.fill(edge, gold)
    a.group(a.clip(edge)); a.line(edge, 26, '#7c5608', 'transform="translate(-7 -8)" opacity=".75"'); a.line(edge, 12, '#fffbd2', 'transform="translate(5 6)"'); a.end()
    for sx, sy in ((1, 1), (-1, 1), (1, -1), (-1, -1)):
        a.group(f'transform="translate({cx} {cy}) scale({sx} {sy}) translate({-cx} {-cy})"')
        lit = '#fff3a4' if sx * sy > 0 or sy > 0 else '#d8ac34'
        for d, w in (('16.4 53, 17.4 46.4, 22 42.6, 26.6 44.4, 26.4 49.4, 22.4 50.4, 21 47.8', [.5, 2.4, 3, 2.8, 2.2, 1.8, 2.2]), ('39 23.4, 40.6 27.4, 45 27.4, 46.4 23.6, 43.4 22.6', [.6, 2, 2, 1.8, 1.8]),
                     ('55.6 20, 52.4 18, 53.4 14, 55.8 15.8', [.6, 2.2, 2, .6])):
            a.fill(taper(d, w), '#1c1002')
        for d in ('4.6 60.4, 16 55.6, 26 54.6', '10 60.5, 20 59, 27 59.4', '59.4 7, 57.6 16, 57 25', '31.6 13, 36.6 23, 41.6 31', '27.6 41, 32 37.6, 35.4 32.4'):
            a.line(smooth(d, False), 9, '#7a5408'); a.line(smooth(d, False), 5, lit, 'transform="translate(4 -7)"')
        a.end()
    a.disc(cx, 59.5 * K, 258, '#5e3e06'); a.disc(cx, 59.5 * K, 252, a.lin(300, 260, 680, 720, *GOLD)); a.disc(cx, 59.5 * K, 236, '#2a1a04')
    a.disc(cx, 59.5 * K, 228, a.lin(300, 280, 660, 680, (0, '#f4f4ee'), (.3, '#c9ccc0'), (.55, '#b3ad8e'), (.8, '#cfc8a4'), (1, '#a3987a')))
    a.group(a.clip(circle(cx, 59.5 * K, 226)))
    for y, o, c in ((300, .3, '#fff'), (390, .16, '#eaf4ff'), (470, .22, '#fff'), (560, .14, '#fff4d0'), (640, .22, '#fff')):
        a.line(f'M{cx-260} {y+70}Q{cx} {y-10} {cx+260} {y-90}', 30, c, a.blur(9) + f' opacity="{o}"')
    a.end()
    for h in range(60):
        t = math.radians(h * 6); r0 = 192 if h % 5 == 0 else 206
        a.line(f'M{f(cx+r0*math.sin(t))} {f(476-r0*math.cos(t))}L{f(cx+214*math.sin(t))} {f(476-214*math.cos(t))}', 8 if h % 5 == 0 else 3, '#5c5440', 'opacity=".75"')
    for text, x, y, w in (('XII', 60.5, 39.6, 4.4), ('III', 80.4, 59.5, 3), ('VI', 60.5, 79.4, 3.4), ('IX', 40.6, 59.5, 3.4)):
        a.fill(lettered((x - w, y - 3, x + w, y + 3), text, 'Cinzel-Bold', 0), '#4c4532')
    a.add(f'<ellipse cx="404" cy="372" rx="92" ry="54" transform="rotate(-42 404 372)" fill="#fff" opacity=".5" {a.blur(16)}/>')
    a.line(f'M{cx-206} 476A206 206 0 0 1 {cx} 270', 6, '#fff', 'opacity=".6"')
    return a


def clock_hand():
    a = Art(32 * K, 64 * K)
    d = smooth('16.4 9.6!, 17.6 17, 18.8 22, 21 29.4!, 19 28.4, 16.4 30.6!, 13.8 28.4, 11.8 29.4!, 14 22, 15.2 17')
    a.fill(d, '#000', a.blur(16) + ' opacity=".7"'); a.fill(d, '#0c0a08'); a.line(d, 7, '#0c0a08')
    a.line('M131 100L131 226', 5, '#8a7a50', 'opacity=".7"')
    return a


def cup():
    """The Quidditch trophy: the Snitch, wings up, on a stem and a foot of three points."""
    a = Art(128 * 4, 256 * 4)
    a.group('transform="scale(.5)"')
    left = smooth('42.4 20.4, 46.4 24!, 47 44, 45.6 70, 44.6 92, 48 106!, 46 117, 38 114, 34 104, 33.6 90, 36 74, 38.6 56, 39.4 34')
    right = smooth('81.6 20.4, 85.4 25, 88 46, 91 64, 96 78, 103.4 90, 104.4 102, 100 112, 90 118, 78 114!, 74.4 105, 74.6 84, 76.6 60, 78 36')
    ball = circle(62 * K, 118 * K, 16 * K)
    stem = smooth('49 128!, 52.6 140, 56.6 146, 56.6 166, 55.6 184, 52 193, 74 193!, 68.6 184, 67 166, 67 146, 71 140, 75 128!')
    foot = smooth('53 192, 62 189.6, 71.4 192, 82 199, 96 203.4!, 87.6 208, 82.6 216, 80 226!, 62 221, 44 218.4, 24.6 217!, 38 210, 47 201')
    all_ = (left, right, ball, stem, foot)
    a.group('transform="translate(38 32)" opacity=".45"')
    for d in all_: a.fill(d, '#000')
    a.end()
    gold = a.lin(260, 160, 860, 1700, (0, '#fff6cc'), (.3, '#f0c660'), (.55, '#ffe9a6'), (.75, '#c98a2c'), (1, '#8e5510'))
    for d in all_: a.line(d, 15, '#5a3206')
    for d in (foot, stem): a.fill(d, a.lin(24 * K, 0, 96 * K, 0, (0, '#ffe9a4'), (.38, '#e6b24a'), (.52, '#fff6cc'), (.68, '#c4832a'), (1, '#7c4608')))
    a.line(smooth('28 216, 46 208, 58 196', False), 6, '#fff6d0'); a.line(smooth('92 203.6, 80 202, 70 196', False), 6, '#8a5010'); a.line(smooth('78 223, 72 208, 65 196', False), 6, '#8a5010')
    a.line('M430 1192H562M438 1216H554M446 1520H546', 9, '#8a5210')
    for d in (left, right): a.fill(d, a.lin(0, 20 * K, 0, 118 * K, (0, '#fffbe2'), (.5, '#f6d684'), (1, '#c98e34')))
    for d in ('42.6 26, 42 60, 38.6 88, 39.4 110', '45 34, 42.6 66, 41.4 92, 42.6 110', '40.4 50, 37.4 78, 36 96',
              '81.6 28, 80 60, 78.4 90, 79.4 112', '83.6 34, 84.4 62, 84 90, 83.6 114', '86 48, 89 70, 90 92, 89 114', '90 68, 95 84, 96.6 98, 94.6 112', '95.6 80, 101 92, 100.6 104'):
        a.line(smooth(d, False), 6, '#9a641c')
    a.line(smooth('77.6 60, 76.4 84, 76 104', False), 9, '#fff')
    a.fill(ball, a.rad(56 * K, 110 * K, 26 * K, (0, '#fffce8'), (.3, '#ffe28c'), (.65, '#dfa036'), (1, '#83480a')))
    for d in ('46.6 116, 62 122.6, 77.6 116', '46.4 119, 62 126, 77.8 119', '62 125, 62 134', '52 108, 62 111.6, 72 108'): a.line(smooth(d, False), 6, '#7c4608')
    a.add(f'<ellipse cx="{55*K}" cy="{109*K}" rx="30" ry="17" transform="rotate(-30 {55*K} {109*K})" fill="#fff" opacity=".85"/>')
    a.end()
    return a


def hogwarts():
    """The school's arms, the four beasts about the H, over its motto."""
    a = Art(64 * K, 64 * K)
    edge = smooth('19 8!, 25 9.4, 32 6.8!, 39 9.4, 45 8!, 46.6 14!, 44.6 18, 47.4 27, 47 35, 41 41.6, 32 46.6!, 23 41.6, 17 35, 16.6 27, 19.4 18, 17.4 14!')
    a.line(edge, 30, '#2c1804'); a.line(edge, 20, '#f0c862'); a.line(edge, 7, '#8a5a14')
    a.group(a.clip(edge))
    for house, x, y in (('gryffindor', 0, 0), ('slytherin', 32, 0), ('hufflepuff', 0, 26), ('ravenclaw', 32, 26)):
        animal, mid, deep, light = HOUSES[house]
        mid = {'hufflepuff': '#f2b61c', 'ravenclaw': '#1e50c8', 'gryffindor': '#c81c22', 'slytherin': '#12803a'}[house]
        deep = {'hufflepuff': '#b87808'}.get(house, deep)
        a.add(f'<rect x="{x*K}" y="{y*K}" width="256" height="{208 if y == 0 else 240}" fill="{a.rad((x+17)*K if x == 0 else (x+14)*K, (y+16)*K, 170, (0, mid), (1, deep))}"/>')
        s = .37
        a.group(f'transform="translate({f((24.4 if x == 0 else 39.8)*K - 30.5*K*s)} {f((17.6 if y == 0 else 33.4)*K - 30.6*K*s)}) scale({s})"')
        if house == 'hufflepuff': a.group('style="filter:none"')
        animal(a)
        if house == 'hufflepuff': a.end()
        a.end()
    a.line('M256 40V390M120 208H392', 13, '#5a3806'); a.line('M256 40V390M120 208H392', 7, '#f0c862'); a.end()
    a.fill(smooth('26.6 20.4!, 32 19, 37.4 20.4!, 38 26, 36.6 30.4, 32 33.4!, 27.4 30.4, 26 26'), '#fbe9b4'); a.line(smooth('26.6 20.4!, 32 19, 37.4 20.4!, 38 26, 36.6 30.4, 32 33.4!, 27.4 30.4, 26 26'), 6, '#5a3806')
    a.fill(lettered((28.4, 21.6, 35.6, 30), 'H', 'Cinzel-Bold', 0), '#1a1410')
    # the scroll, the motto along it
    c = [(3.6 + 56.8 * i / 40, 32 + 24.4 * (1 - ((i - 20) / 20) ** 2) ** .8) for i in range(41)]
    band = 'M' + 'L'.join(f'{f(x*K)} {f(y*K)}' for x, y in c)
    a.line(band, 46, '#2c1804'); a.line(band, 34, '#f7ecca'); a.line(band, 34, '#caa868', 'stroke-dasharray="3 9" opacity=".18"')
    for x in (3.6, 60.4): a.disc(x * K, 32 * K, 19, '#2c1804'); a.disc(x * K, 32 * K, 13, '#e2cd98')
    motto = 'DRACO·DORMIENS·NVNQVAM·TITILLANDVS'
    long = [0]
    for p, q in zip(c, c[1:]): long.append(long[-1] + math.dist(p, q))
    for i, ch in enumerate(motto):
        s = long[-1] * (.06 + .88 * (i + .5) / len(motto)); j = next(j for j in range(1, 41) if long[j] >= s)
        t = (s - long[j-1]) / (long[j] - long[j-1]); (x, y), (u, v) = c[j-1], c[j]
        ang = math.degrees(math.atan2(v - y, u - x))
        if ch == '·': a.disc((x + (u-x)*t) * K, (y + (v-y)*t) * K, 3, '#6a3c0c'); continue
        w = .5 if ch == 'I' else .95
        a.group(f'transform="translate({f((x+(u-x)*t)*K)} {f((y+(v-y)*t)*K)}) rotate({f(ang)})"'); a.fill(lettered((-w, -1.2, w, 1.2), ch, 'Cinzel-Bold', 0), '#6a3c0c'); a.end()
    return a


TEAMS = {'gryffindor': ('#8c1418', '#d63a3c', '#fbdcdc'), 'hufflepuff': ('#1c2030', '#4a5066', '#e6e6f4'),
         'ravenclaw': ('#0e1450', '#2c3a8c', '#e2deff'), 'slytherin': ('#0a4418', '#2c7c38', '#dcf6e2')}


def track(house):
    """Half of the seekers' race for the Snitch: the lane one of them comes along."""
    a = Art(256 * K, 32 * K)
    d = 'M446 46H1480Q1570 46 1632 122V200H518Z' if house == 'gryffindor' else 'M506 38H1636V106Q1570 214 1480 214H444Z'
    deep, mid, light = TEAMS[house]
    a.line(d, 26); a.fill(d, a.lin(440, 0, 1636, 0, (0, deep), (.3, mid), (1, light)))
    a.group(a.clip(d))
    a.fill('M400 30H1660V96H400Z', a.lin(0, 40, 0, 100, (0, '#fff', .55), (1, '#fff', .06))); a.fill('M400 160H1660V220H400Z', a.lin(0, 160, 0, 214, (0, '#000', 0), (1, '#000', .4)))
    for k in range(9): a.line(f'M{640+k*118} 128L{612+k*118} 98M{640+k*118} 128L{612+k*118} 158', 9, '#fff', f'opacity="{f(.12+k*.02)}"')
    a.line(d, 12, light, 'opacity=".55"'); a.end()
    return a


def seeker(house):
    """The same seekers' medals as in the duel, small."""
    a = ALL[f'disc-{house}']()
    b = Art(32 * K, 32 * K)
    b.defs, b.n = a.defs, a.n
    b.body = ['<g transform="translate(128 128) scale(.77) translate(-256 -252)">', *a.body, '</g>']
    return b


def racing_snitch():
    """The Snitch in flight to the right, its wings thrown back by the speed."""
    a = Art(64 * K, 64 * K)
    for side in (1, -1):
        a.group(f'transform="translate(0 264) scale(1 {side}) translate(0 -264)"')
        wing = smooth('42.4 26!, 41 20.6, 37.4 15, 32 10.4, 25.6 8, 17 8!, 21 9.8, 18.4 11.6!, 24 12, 22 14.6!, 28 14.8, 27.4 17.2!, 32.6 18, 36.4 21.6, 38 27!')
        a.line(wing, 15); a.fill(wing, a.lin(150, 60, 340, 220, (0, '#fff3c4', .75), (.4, '#ffe08c'), (1, '#c98a24')))
        for d in ('40 24, 36 17.6, 30 12.6, 20 9', '38.6 25, 34 18.6, 28 14.4, 20.4 12', '37.6 25.6, 33 19.6, 26 16'): a.line(smooth(d, False), 5, '#8a5410')
        a.end()
    a.disc(40 * K, 33 * K, 90, INK); a.disc(40 * K, 33 * K, 82, a.rad(36.6 * K, 28.6 * K, 130, (0, '#fffce6'), (.25, '#ffe58c'), (.6, '#dd9a28'), (1, '#6e3804')))
    for d in ('42.6 23.4, 45 33, 42.6 42.6', '45 24.6, 47.6 33, 45 41.4', '45 33, 50 33', '30.6 29, 36 31, 43.6 29.6', '30.6 37, 36 35.4, 43.6 36.6'): a.line(smooth(d, False), 5, '#7a4406')
    a.add('<ellipse cx="284" cy="224" rx="28" ry="15" transform="rotate(-34 284 224)" fill="#fff" opacity=".9"/>')
    return a


def snitch_trail(boost):
    """The light it leaves; the brighter one while the broom is urged on."""
    a = Art(128 * K, 64 * K)
    d = smooth('24 32!, 46 22.6, 62 15.4, 72 13.2, 84 13.4, 93 18, 100 25, 104 32, 100 39, 93 46.4, 84 50.6, 72 50.8, 62 48.6, 46 41.4')
    if not boost: a.line(d, 9, '#1c1604')
    c = ('#fffef0', '#fff8b4', '#fff29a') if boost else ('#fffbd8', '#ffef7c', '#f2d23c')
    a.fill(d, a.lin(190, 0, 832, 0, (0, c[0]), (.45, c[1]), (1, c[2])))
    a.group(a.clip(d))
    for y, o in ((-13, .5), (-7, .7), (0, .9), (7, .7), (13, .5)):
        a.line(smooth(f'22 32, 50 {32+y*.55}, 74 {32+y}, 92 {32+y*.8}', False), 14, '#fff', a.blur(5) + f' opacity="{o*(1 if boost else .6)}"')
    a.fill(circle(86 * K, 32 * K, 13 * K), '#fffef0', a.blur(26) + ' opacity=".8"'); a.end()
    return a


def pad_buttons():
    """The pad's four buttons, domed and tilted, as the match shows them."""
    a = Art(128 * K, 128 * K)
    for ch, x, y, (dark, mid, light) in (('Y', 64, 33, ('#5a3c02', '#d09a1c', '#ffe48a')), ('X', 34, 63.5, ('#0a1c58', '#2c5cc0', '#b8d4ff')),
                                         ('B', 94.5, 63.5, ('#5a0408', '#c42430', '#ffb0b8')), ('A', 64, 93.5, ('#0c3c0c', '#3c9a34', '#c4f8a8'))):
        a.group(f'transform="translate({x*K} {y*K}) rotate(-16)"')
        e = lambda rx, ry, c, extra='': a.add(f'<ellipse rx="{rx}" ry="{ry}" fill="{c}" {extra}/>')
        e(124, 158, INK); e(110, 144, a.lin(-60, 140, 60, -140, (0, light), (.3, mid), (1, dark))); e(100, 134, a.rad(-20, 60, 190, (0, mid), (1, dark)))
        a.add(f'<ellipse cx="34" cy="-86" rx="42" ry="28" transform="rotate(24 34 -86)" fill="{a.rad(34, -90, 44, (0, "#fff", .95), (1, "#fff", 0))}"/>')
        a.line('M-88 40A100 134 0 0 0 30 124', 9, light, a.blur(4) + ' opacity=".8"'); a.end()
        d = lettered((x - 6.4, y - 8.4, x + 6.4, y + 8.4), ch, 'Cinzel-Bold', 0)
        a.line(d, 12, dark); a.fill(d, light)
    return a


HOOP = circle(62 * K, 61.4 * K, 42.4 * K)


def hooped(a):
    """The medal a teacher's picture stands in: a black hoop with a stud above and below."""
    a.line(HOOP, 20)
    a.line(HOOP, 4, '#6e6654', 'transform="translate(-3 -4)" opacity=".7"')
    for y in (22.4, 106.4):
        a.disc(62.6 * K, y * K, 52, INK); a.disc(62.6 * K, y * K, 40, a.rad(60 * K, (y - 2.4) * K, 60, (0, '#5a5346'), (.5, '#1c1814'), (1, '#050403')))


def hair(a, lines, w, c):
    for d in lines: a.line(smooth(d, False), w, c)


def dumbledore():
    a = Art(128 * K, 128 * K)
    a.group(a.clip('M0 0H1024V480H840A339 339 0 0 1 496 832A339 339 0 0 1 160 480H0Z'))
    white = a.lin(28 * K, 30 * K, 92 * K, 96 * K, (0, '#ffffff'), (.5, '#eef0f8'), (1, '#c6cbe0'))
    back = smooth('56 27.6, 47 34, 40 44, 34 54, 30 65, 31 76, 26 86, 30 96, 46 106, 80 106, 92 92, 91 80, 90 66, 86 52, 81 42, 79 32, 72 28.6')
    a.line(back, 16); a.fill(back, white)
    robe = smooth('30 88, 36 82, 46 80!, 50 90, 50 106!, 24 106')
    a.line(robe, 10); a.fill(robe, a.lin(30 * K, 80 * K, 50 * K, 100 * K, (0, '#c2452a'), (1, '#5e120a')))
    for d in ('34 88, 38 96, 40 104', '41 84, 45 94, 46 104'): a.line(smooth(d, False), 6, '#f0b440')
    face = smooth('57 33, 63 30, 71 30.4, 77 34, 79 42, 79.6 50, 76 58, 70 62, 60 62, 56 54, 55 44')
    a.line(face, 9); a.fill(face, a.lin(55 * K, 0, 80 * K, 0, (0, '#e2a27c'), (.35, '#fbd3b4'), (1, '#f0b896')))
    hair(a, ('60 34.6, 67 33.4, 75 35.6', '61 37.4, 68 36.4, 75 38.2'), 5, '#cf9270')
    beard = smooth('55.6 55, 60 57.4, 65 57, 70.6 59, 75 57, 80 55.6, 84 66, 88 78, 92 90, 86 100, 74 106, 58 106, 50 98, 48 84, 48 70')
    a.line(beard, 9); a.fill(beard, a.lin(48 * K, 56 * K, 90 * K, 100 * K, (0, '#ffffff'), (.6, '#f2f3fa'), (1, '#c4cae0')))
    hair(a, ('52 62, 51 78, 54 94', '57 62, 55 78, 58 100', '62 72, 60 86, 64 104', '68 74, 68 90, 71 104', '74 72, 76 88, 79 100', '79 64, 83 78, 86 94',
             '47 36, 41 50, 36 66, 33 84', '52 34, 46 48, 41 62, 39 78', '54 42, 49 56, 45 70, 43 80', '83 50, 87 64, 87 74'), 7, '#8f98b8')
    hair(a, ('54 66, 53 80, 56 96', '64 74, 63 92', '71 74, 72 94', '49 38, 43 52, 38 68', '51 46, 46 60, 43 72'), 5, '#fff')
    lips = smooth('62 65.4, 69 63.8, 76 65.2, 72 68, 66 68'); a.fill(lips, '#7c3328'); a.line(smooth('62 65.4, 69 65.8, 76 65.2', False), 5, '#3a120c')
    tache = smooth('70 58.6!, 64 58.6, 58 62.6, 55.6 71, 59 74!, 61.6 68, 66 65, 70.6 63.8!, 75 65, 79 68, 81.6 73.6!, 83 70, 80.6 62, 76 58.4')
    a.line(tache, 7, '#59607c'); a.fill(tache, white)
    hair(a, ('68 60.4, 62 63.6, 59.4 70', '73 60.4, 78 63.6, 80.6 70'), 5, '#9aa2bf')
    nose = smooth('69.4 45, 72.6 48, 71.6 51, 74.6 54.6, 74.6 57.6, 71.6 59.2, 67.6 58.4, 67.4 55, 69 51')
    a.fill(nose, '#f7c6a4'); a.line(smooth('70.4 46, 72.8 48, 71.8 51, 74.8 54.8, 74.4 57.8, 71 59', False), 6, '#8a4a30')
    for x, w in ((62, 5.2), (75.6, 3.7)):
        a.fill(smooth(f'{x-w*.8} 47, {x} 44.6, {x+w*.8} 47, {x} 49'), '#fff'); a.disc((x + .6) * K, 46.8 * K, 11, '#3f86c8'); a.disc((x + .6) * K, 46.8 * K, 5, '#07121e')
        a.line(smooth(f'{x-w*.8} 47, {x} 44.4, {x+w*.8} 46.8', False), 6, '#4a2416')
        a.fill(smooth(f'{x-w} 47.6!, {x+w} 47.6!, {x+w*.7} 52.4, {x} 54, {x-w*.7} 52.4'), '#dff0ff', 'opacity=".45"'); a.line(smooth(f'{x-w} 47.6!, {x+w} 47.6!, {x+w*.7} 52.4, {x} 54, {x-w*.7} 52.4'), 7, '#a8781c')
    a.line(smooth('67.2 48, 69.6 46.8, 71.9 48', False), 7, '#a8781c'); a.line('M454 382L444 376', 7, '#a8781c')
    for d in ('55.8 43, 60 39.4, 67.6 42.4', '72 42.4, 76 39.6, 80.6 42.6'): a.fill(taper(d, [1, 3, .8]), '#eef0f8'); a.line(smooth(d, False), 4, '#8f98b8', 'transform="translate(0 12)"')
    fringe = smooth('57 28, 66 26.8, 76 29, 80.6 37, 80 43!, 77.6 36, 72 32, 64 31.6, 58.6 35.6, 56.6 46, 55 56!, 51 48, 51 36')
    a.line(fringe, 7, '#59607c'); a.fill(fringe, white); hair(a, ('58 30, 54.6 38, 54 48', '66 28.8, 73 30, 78 35'), 5, '#9aa2bf')
    a.end(); hooped(a)
    return a


def hooch():
    a = Art(128 * K, 128 * K)
    a.group(a.clip(HOOP))
    robe = smooth('29 92, 36 85, 46 80, 53 77!, 60 86, 65 77!, 76 82, 88 89, 96 96, 96 108!, 26 108!')
    a.line(robe, 12); a.fill(robe, a.lin(34 * K, 80 * K, 90 * K, 104 * K, (0, '#4c4a5a'), (.5, '#26242f'), (1, '#121118')))
    for d in ('42 86, 46 96, 46 106', '78 85, 77 96, 80 106', '86 90, 86 104'): a.line(smooth(d, False), 7, '#6c6a80')
    neck = smooth('52 66, 53 78, 59 86!, 66 78, 66 68'); a.line(neck, 9); a.fill(neck, '#dba07c'); a.fill(smooth('53 72, 60 77.6, 66 72, 66 76, 60 81, 53.4 77'), '#a8654a')
    for d in ('51 76!, 58.6 86!, 54 93!, 46 81.4!', '66.6 76!, 59.6 86!, 65 92!, 71 80!'): a.line(straight(d), 9); a.fill(straight(d), '#fbfbfb')
    tie = straight('56.6 85, 62 85, 61 89.6, 63.4 104, 55.6 104, 57.8 89.6'); a.line(tie, 7); a.fill(tie, '#23232b'); a.fill(straight('57.4 93, 61.8 91, 62.3 94, 57 96.4'), '#d9b13a'); a.fill(straight('56.4 99.6, 62.6 97, 63 100, 56 103'), '#d9b13a')
    a.disc(47 * K, 97 * K, 17, INK); a.disc(47 * K, 97 * K, 12, '#f0c040')
    face = smooth('50 48, 55 43, 64 42, 71 45, 72 54, 71.4 62, 69 69, 64.6 74.4, 60 74.4, 54 70, 50.6 62')
    a.line(face, 11); a.fill(face, a.lin(48 * K, 0, 73 * K, 0, (0, '#e09a74'), (.35, '#fcd9c0'), (1, '#f6c6a6')))
    a.fill(smooth('50.6 60, 54.6 62, 58 69, 60 74, 54 70'), '#c97c58', 'opacity=".6"')
    ear = smooth('50.6 53, 47.6 51.6, 46.6 55, 48.6 60, 51.4 61'); a.line(ear, 8); a.fill(ear, '#eab08c'); a.line(smooth('49.8 54, 48.4 55, 50 58.6', False), 4, '#8a4a30')
    for x, w in ((59, 4), (68.6, 2.8)):
        a.fill(smooth(f'{x-w} 57!, {x} 54.8, {x+w} 56.8!, {x} 59'), '#fffdf0'); a.disc((x + .3) * K, 56.8 * K, 14, '#f0b400'); a.disc((x + .3) * K, 56.8 * K, 14, 'none', 'stroke="#7a4a00" stroke-width="3"'); a.disc((x + .3) * K, 56.8 * K, 6, '#0a0500')
        a.line(smooth(f'{x-w-.4} 57.2, {x} 54.4, {x+w} 56.6', False), 8, '#2c1810'); a.line(smooth(f'{x-w*.6} 59.6, {x} 60.2, {x+w*.7} 59.2', False), 4, '#b06a4a')
    a.fill(taper('54 53.6, 59 50.8, 63.8 53.4', [1, 2, .7]), '#7a7488'); a.fill(taper('66.6 53, 69.6 51, 72 52.6', [.7, 1.8, .7]), '#7a7488')
    a.line(smooth('65 55, 66.6 60, 67.8 63.4, 66 65, 63 64.4', False), 6, '#8a4a30')
    a.fill(smooth('58.6 69!, 63 67.4, 65 68, 67.4 67.4, 69.4 68.6!, 65 71'), '#a04a44'); a.line(smooth('58.4 69, 64 69, 69.6 68.4', False), 5, '#4a1614')
    a.line(smooth('57 64, 56.4 67, 57.4 69', False), 4, '#c07a58')
    cut = smooth('47 62!, 43 62, 44 58!, 39.6 58, 41.4 53.6!, 36.6 51.4, 40.4 48!, 37 43.6, 41.6 42.4!, 40.6 37, 46 37.8!, 48 33.4, 52.6 35.8!, 57 32.6, 60.4 35.4!, 65.6 33.4, 67.6 37!, 73 37.6, 72 41.4!, 75 45, 71.4 48!, 68 43.6!, 65.6 46.4!, 62 43.4!, 58.8 47!, 56 44.6!, 53.6 49!, 51.6 48, 51.4 53!, 48.6 52')
    a.line(cut, 13); a.fill(cut, a.lin(40 * K, 34 * K, 70 * K, 60 * K, (0, '#f4f4fc'), (.5, '#b4b4ca'), (1, '#6c6a86')))
    hair(a, ('48 37, 45 42, 45 48', '53 38, 50 43, 48 50', '58 36, 56 41, 55 44', '64 37, 63 41, 65 44', '69 40, 69 44', '43 46, 44 52, 46 57', '42 54, 45 58'), 6, '#5c5a76')
    hair(a, ('50 37, 47 42, 47 47', '60 37, 59 41', '66 38, 67 42', '44 44, 43 48'), 6, '#ffffff')
    a.end(); hooped(a)
    return a


def foe(edge, back, draw):
    """A foe's likeness on its life's meter, breaking out of its frame."""
    a = Art(512, 512)
    d = smooth(edge)
    a.line(d, 44, '#000', a.blur(9) + ' opacity=".8"'); a.line(d, 26); a.fill(d, '#0a0608')
    a.group(a.clip(d)); a.fill('M36 30H376V384H36Z', a.rad(210, 170, 270, (0, back[0]), (1, back[1]))); draw(a); a.line(d, 26); a.end()
    a.line(d, 11, '#fff')
    return a


def limb(a, d, w, c, ink=INK, edge=10):
    p = taper(d, w); a.line(p, edge, ink); a.fill(p, c)


def aragog(a):
    fur = a.lin(60, 60, 400, 460, (0, '#8a6656'), (.5, '#5c3e38'), (1, '#2a1a1e'))
    for d, w in (('8 40, 6 22, 16 12, 26 18', [2, 4, 4.6, 5]), ('44 40, 45 24, 36 14, 28 20', [2, 3.6, 4.4, 5]), ('5 46, 12 34, 20 28', [3, 4.4, 5]),
                 ('53.6 55, 57 44, 55.6 32, 51 24, 40 26', [1.4, 5, 6, 5.4, 5])): limb(a, d, w, fur)
    body = smooth('9 22, 12 12, 21 7, 31 7, 39 12, 43 22, 41 31, 34 37, 25 39, 15 36, 10 30'); a.line(body, 13); a.fill(body, a.rad(200, 110, 200, (0, '#a4806c'), (.6, '#664640'), (1, '#321e22')))
    for i in range(26):
        t = math.radians(150 + i * 9.4); x, y = 26 + 15.5 * math.cos(t), 21 + 13 * math.sin(t)
        a.line(f'M{f(x*K)} {f(y*K)}L{f((x+3*math.cos(t+.3))*K)} {f((y+3*math.sin(t+.3))*K)}', 6, '#c8a088' if i % 2 else '#2a1618')
    for x, y, r in ((21, 20, 3.7), (30.6, 20, 3.7), (14.6, 18.4, 2.4), (37, 18.4, 2.4), (17, 13.8, 1.8), (34.4, 13.8, 1.8), (22.6, 13, 1.5), (29, 13, 1.5)):
        a.disc(x * K, y * K, r * K + 6, '#160a0c'); a.disc(x * K, y * K, r * K, a.rad((x - r * .3) * K, (y - r * .4) * K, r * K * 1.3, (0, '#e8fffa'), (.3, '#7cd8cc'), (.7, '#1c6c6c'), (1, '#04262c')))
        a.disc((x - r * .32) * K, (y - r * .38) * K, r * 2.1, '#fff')
    for s in (1, -1):
        q = lambda pts_: ', '.join(f'{26 + s * x} {y}' for x, y in pts_)
        limb(a, q(((3.4, 27), (6, 33), (6.6, 42), (5, 52))), [8, 9, 6.4, .6], a.lin(150, 220, 300, 420, (0, '#b48878'), (1, '#3c2224')))
        a.line(smooth(q(((5.4, 32), (7.6, 40), (6.2, 49))), False), 6, '#f0c8b4', 'opacity=".7"')
    for d in ('18 28, 22 31, 26 30, 30 31, 34 28',): a.line(smooth(d, False), 8, '#1a0a0c')


def gargoyle(a):
    stone = a.lin(200, 60, 420, 460, (0, '#dcd8c6'), (.4, '#a09a84'), (1, '#4c4638'))
    wing = smooth('2 34, 6 18, 12 7!, 16 16, 24 10!, 28 24, 26 40, 14 44'); a.line(wing, 11); a.fill(wing, a.lin(30, 60, 200, 340, (0, '#6e6a52'), (1, '#2c2a20')))
    for d in ('12 8, 11 24, 8 40', '24 11, 20 26, 14 42'): a.line(smooth(d, False), 9, '#9c967c')
    body = smooth('18 40, 28 34, 42 34, 49 42, 50 56, 44 62, 30 58, 20 50'); a.line(body, 11); a.fill(body, a.lin(200, 280, 380, 470, (0, '#a89f88'), (1, '#544c3c')))
    for d in ('28 42, 34 48, 44 50', '26 48, 34 54, 44 56'): a.line(smooth(d, False), 7, '#3c362a')
    for d, w in (('24 14, 20 9, 13 7, 8 9', [6, 5, 3, .4]), ('42 11, 46 8, 49 4', [6, 4, .4])): limb(a, d, w, stone)
    ear = smooth('46 18, 53 13!, 53 22, 48 26'); a.line(ear, 10); a.fill(ear, stone)
    head = smooth('19.6 21, 22 13!, 28 11.4, 34.6 8!, 41 11, 48 14!, 50.4 22, 47.4 27!, 48.6 33, 43.6 42!, 34.6 44.4, 25.6 42!, 20.6 33, 22 27!'); a.line(head, 13); a.fill(head, stone)
    a.fill(smooth('22 19!, 29 17, 34 21.4, 39 17, 47 18.4!, 44 23, 39 24, 34 25, 28 24'), '#565040'); 
    for x in (28, 40.6):
        a.disc(x * K, 21.8 * K, 24, '#1a0402'); a.disc(x * K, 21.8 * K, 26, '#ff3a1c', a.blur(9) + ' opacity=".7"'); a.disc(x * K, 21.8 * K, 13, a.rad(x * K, 21 * K, 14, (0, '#fff0a0'), (.5, '#ff6a2a'), (1, '#b01008')))
    a.line(smooth('22 17.6, 28.6 17.4, 33.6 21.6!, 39 17, 47 17', False), 13, '#efeada')
    # a flat, snarling muzzle, wrinkled between the eyes
    snout = smooth('32 21!, 37.2 21!, 38 25.6, 42.4 28.4, 41 31, 37 30.4, 34.6 31.8!, 32.2 30.4, 28.2 31, 26.8 28.4, 31.2 25.6'); a.line(snout, 7, '#3c362a'); a.fill(snout, a.lin(230, 160, 310, 260, (0, '#d8d3c0'), (1, '#7c765f')))
    for d in ('29 29.8, 30.4 27.8, 32.6 29.4', '40.2 29.8, 38.8 27.8, 36.6 29.4'): a.line(smooth(d, False), 10, '#14100a')
    for d in ('32.2 23.4, 34.6 24.6, 37 23.4', '31.6 25.6, 34.6 26.8, 37.6 25.6', '25.6 28, 24.4 32, 25.4 35', '43.8 28, 45 32, 44 35'): a.line(smooth(d, False), 6, '#565040')
    a.fill(smooth('24 32!, 34.6 33.4, 45.6 31.6!, 42 38.4, 34.6 40, 27.6 38'), '#4c0a06'); a.fill(smooth('29 37, 34.6 35.6, 40.6 36.8, 35 39.4'), '#c0392b')
    for x, h in ((26.6, 3.6), (30.4, 2.2), (34.6, 2.2), (38.8, 2.2), (42.8, 3.6)): a.fill(straight(f'{x-1.3} 32.6, {x+1.3} 32.6, {x} {32.8+h}'), '#fffbe4')
    for d in ('42 12.4, 43.6 15, 46.6 16', '30 12.4, 32 15.6, 31.4 17.6', '38.6 11, 37.6 14.6', '25 13.6, 26.4 15.4'): a.line(smooth(d, False), 5, '#6a6450')
    limb(a, '46 40, 49 50, 45.6 60', [7, 9, 8], stone)


def gnome(a):
    skin = a.lin(120, 60, 360, 330, (0, '#ffeccb'), (.55, '#efc592'), (1, '#a86a3c'))
    ear = smooth('44 14, 50 9, 54 12, 53 17, 58 23.4!, 49 22, 44 23'); a.line(ear, 11); a.fill(ear, skin); a.fill(smooth('47 15, 51 13, 51.6 17.6, 47 19.6'), '#a86440')
    limb(a, '4 45, 18 42.6, 30 41, 36.6 46, 38 51', [6, 8, 7.4, 7, 7], skin)
    fist = smooth('31 48, 36 45, 43 45.6, 48 48, 47 53, 44.6 58, 38 58.6, 32 55'); a.line(fist, 10); a.fill(fist, skin)
    for d in ('36 47.4, 36.4 52, 35.6 56', '40 46.8, 40.6 52, 40 57.4', '44 47.4, 44.4 52, 43 57'): a.line(smooth(d, False), 7, '#7a4422')
    head = smooth('10 27, 11 18, 17 10.4, 27 6.6, 38 6.4, 46 10, 49 17, 47.6 26, 42 32.6, 32 37.4, 20 39.6, 11 37, 8 32'); a.line(head, 13); a.fill(head, skin)
    a.fill(smooth('34 36.4, 43 31.4, 48.6 22, 47 28, 41.6 34'), '#8a4c28', 'opacity=".6"')
    for d in ('14 14, 11.6 10.4, 13 8', '19 9.8, 18 6.4, 20 5', '27 7, 27 4.6'): a.line(smooth(d, False), 10, '#5a3216')
    for d in ('17 13.4, 23 10.6, 30 11', '30 8.4, 37 8.8, 43 12'): a.line(smooth(d, False), 6, '#c08a58')
    for x, y, r in ((33.6, 19.4, 5.6), (18.4, 19.6, 4)):
        a.disc(x * K, y * K, (r + 1.3) * K, '#9a5c38'); a.disc(x * K, y * K, r * K, '#fff6e2', 'stroke="#2a120a" stroke-width="6"'); a.disc((x - 1) * K, (y + .6) * K, r * 4.6, '#7a3c1a'); a.disc((x - 1) * K, (y + .6) * K, r * 2.7, '#0a0402'); a.disc((x - 2) * K, (y - 1) * K, r * 1.5, '#fff')
    a.fill(taper('12 17, 17 13.6, 23.4 17.4', [1, 2.6, 1.4]), '#5a3216'); a.fill(taper('27.6 15.8, 34 11.4, 41.4 15.8', [1.4, 3, 1]), '#5a3216')
    nose = smooth('23.6 20, 26 23.6, 24.6 30, 17 33, 9 32.6, 6.6 28.6, 9.6 24.8, 17 24'); a.line(nose, 9); a.fill(nose, a.rad(90, 215, 130, (0, '#ffe0c0'), (.5, '#f0ac80'), (1, '#c06c48')))
    a.line(smooth('12 26.6, 10 28.2, 10.6 30', False), 8, '#fff', 'opacity=".7"')
    a.fill(smooth('17 34.4!, 26 33.6, 36 29.4!, 32 34.8, 24 37'), '#4a100c'); 
    for x, y in ((22, 34.4), (26, 33.8), (30, 32.4)): a.fill(straight(f'{x-1.2} {y-.3}, {x+1.4} {y-.8}, {x+.4} {y+2}'), '#fff4cc')


def washer(a):
    metal = a.lin(80, 60, 400, 460, (0, '#ffffff'), (.45, '#d8d8d0'), (1, '#8a8a88'))
    limb(a, '9 13, 8 24, 14 30, 20 30', [4.6, 5, 5, 5], '#8a8e98')
    for y in range(12, 30, 3): a.line(f'M{44} {y*K+4}L{98} {y*K-2}', 5, '#3a3e48')
    box = smooth('17 17!, 47 15!, 49 54!, 17 57!'); a.line(box, 14); a.fill(box, metal); a.fill(straight('17 17, 22 18, 21.6 56.6, 17 57'), '#7c7c7a')
    lid = smooth('15 9, 24 6.4, 40 9.6, 55 13!, 54.6 16.4!, 38 15.6, 20 16!'); a.line(lid, 12); a.fill(lid, metal); a.fill(smooth('25 8.8, 34 10, 33 12.6, 24 11.4'), '#c8641c'); a.line(smooth('19 9, 34 10.8, 52 14.4', False), 5, '#fff')
    for d in ('46 18.6, 53.4 19.4, 55 22.4, 47 22.6', '46 23, 57.6 24.8, 57 30.2, 47 28.6'): a.line(straight(d), 10); a.fill(straight(d), a.lin(370, 150, 450, 240, (0, '#d6d6cc'), (.5, '#b08a58'), (1, '#7a5a38')))
    for x, y, w in ((23, 21, 5.6), (41, 20.4, 4.6)): a.fill(smooth(f'{x-w} {y+1}!, {x} {y-3}, {x+w} {y-.4}!, {x} {y+2.4}'), '#1a0a04'); a.disc(x * K, (y - .2) * K, 13, '#ffb01c'); a.disc(x * K, (y - .2) * K, 5, '#1a0a04')
    a.line(smooth('17 17.4, 23 17, 29 19.6', False), 11, '#5c5c5a'); a.line(smooth('36 19, 41 16.4, 47 16.8', False), 11, '#5c5c5a')
    cx, cy = 34.6 * K, 37 * K
    a.disc(cx, cy, 118, INK); a.disc(cx, cy, 111, a.lin(200, 210, 350, 390, (0, '#fbfbf4'), (.4, '#a8a89c'), (.7, '#e8e8dc'), (1, '#5e5e58'))); a.disc(cx, cy, 88, INK); a.disc(cx, cy, 82, a.rad(cx, cy + 20, 100, (0, '#7a5a14'), (.5, '#3c2a0a'), (1, '#0c0804')))
    a.line(f'M{cx-52} {cy+26}Q{cx} {cy-20} {cx+56} {cy+16}', 12, '#b88a2c', a.blur(3)); a.line(f'M{cx-40} {cy-22}Q{cx+10} {cy-60} {cx+52} {cy-18}', 9, '#6a6a86', a.blur(3))
    for k in range(9):
        t = math.radians(200 + k * 17.5); x, y = cx + 86 * math.cos(t), cy + 86 * math.sin(t)
        a.fill(poly([(x - 13 * math.sin(t), y + 13 * math.cos(t)), (x + 13 * math.sin(t), y - 13 * math.cos(t)), (cx + 56 * math.cos(t), cy + 56 * math.sin(t))]), '#f4f4ea')
    slop = smooth('27 44, 33 47.6, 42 44.6, 43 49, 39 51, 38.6 56, 36 52, 32 53, 31 57, 28.6 51'); a.line(slop, 9); a.fill(slop, a.lin(0, 350, 0, 460, (0, '#d8a82c'), (1, '#7a5208')))
    for x, y in ((21.6, 26), (46, 24.4), (22, 53)): a.disc(x * K, y * K, 7, '#55554f'); a.disc(x * K - 2, y * K - 2, 3, '#fff')


def basilisk(a):
    scale = a.lin(120, 60, 460, 300, (0, '#4c5a48'), (.5, '#8fa07e'), (1, '#5c6a50'))
    neck = smooth('4 30, 10 18, 22 12, 34 20, 30 34, 28 48, 4 50'); a.line(neck, 11); a.fill(neck, a.lin(40, 120, 240, 380, (0, '#54624c'), (1, '#26301f')))
    jaw = smooth('14 32, 22 38, 30 46, 40 51, 49 53.4, 55 50!, 54.6 56, 49 60.4, 40 58.6, 28 51, 14 42'); a.line(jaw, 12); a.fill(jaw, a.lin(150, 300, 420, 470, (0, '#dcd0a4'), (1, '#8c8458')))
    mouth = smooth('26 34!, 40 35, 57 37!, 54 44, 53.6 50, 46 51.6, 36 47, 28 41'); a.fill(mouth, a.rad(330, 330, 130, (0, '#c03848'), (.6, '#6c1020'), (1, '#24040a')))
    a.line(smooth('32 43, 40 46.6, 47 45.4, 51 41', False), 14, '#4a0812'); a.line(smooth('32 43, 40 46.6, 47 45.4, 51 41', False), 8, '#e87c8c')
    skull = smooth('10 26, 14 15, 24 9, 36 8.6, 46 12, 54 17.4, 59.6 24, 60 31, 58 36.4!, 50 35, 42 35.6, 32 36, 22 38, 13 35'); a.line(skull, 13); a.fill(skull, scale)
    for d, w in (('10 20, 5 14, 6 8', [5, 3, .4]), ('16 13, 12 7, 14 4', [5, 3, .4]), ('24 9.6, 23 5, 26 2', [5, 3, .4])): limb(a, d, w, '#6c7a5a', edge=8)
    for r in range(4):
        for c in range(6 - r // 2):
            x, y = 14 + c * 3.7 + r % 2 * 1.8, 17 + r * 4.6
            if (x - 38) ** 2 / 60 + (y - 21) ** 2 / 34 < 1 or y > 33: continue
            a.line(smooth(f'{x-1.6} {y}, {x} {y+2}, {x+1.6} {y}', False), 5, '#2e3a28')
    a.fill(smooth('28.6 20!, 35 14.6, 45 16.6, 47 21, 42 26, 33 26'), '#1c2416'); a.disc(38 * K, 21 * K, 38, '#241400'); a.disc(38 * K, 21 * K, 33, a.rad(37 * K, 20 * K, 34, (0, '#fff6a0'), (.5, '#f8b41c'), (1, '#b0480a'))); a.add(f'<ellipse cx="{38*K}" cy="{21*K}" rx="6" ry="27" fill="#0a0400"/>'); a.disc(35.8 * K, 18.6 * K, 7, '#fff')
    a.line(smooth('27.4 20, 34 14, 44 14.6, 50 19', False), 16, '#2a3422'); a.line(smooth('28 18.4, 34 12.8, 44 13.4, 50 17.8', False), 8, '#b4c49c')
    a.fill(smooth('53.6 24!, 57 25, 57.6 28.4, 54.6 27.4'), '#0c1008'); a.line(smooth('24 35, 34 33, 46 32.4, 57 34', False), 7, '#c4d0a4')
    for x, y, h in ((45.6, 35, 10), (56.4, 35.6, 8), (36.6, 35.6, 4.6), (41, 35.2, 4), (51.4, 35.4, 4)): a.fill(smooth(f'{x-1.7} {y}!, {x+1.7} {y}!, {x+.7} {y+h*.6}, {x-.9} {y+h}!, {x-1.2} {y+h*.5}'), '#fff8dc', 'stroke="#2a120a" stroke-width="4"')
    for x, y, h in ((49.6, 53.6, 6), (43.6, 52.6, 4), (38, 50.4, 4)): a.fill(straight(f'{x-1.4} {y}, {x+1.4} {y+.4}, {x+.4} {y-h}'), '#fff8dc', 'stroke="#2a120a" stroke-width="4"')


def bookcase(a):
    wood = a.lin(80, 60, 440, 440, (0, '#d89a58'), (.5, '#a4642c'), (1, '#5c3010'))
    a.fill(straight('9 29, 55 24, 51.4 60, 18 60'), '#1c0c04')
    colours = ('#a82a24', '#2c4c8c', '#3c7a3c', '#c8963c', '#6c3a7a', '#c86a3c', '#2c7478', '#8c1c34')
    for row, (y, l, r) in enumerate(((44, 16.4, 50.6), (57.4, 18.6, 49))):
        x, i = l, row * 3
        while x < r - 2.4:
            w, h = 2.3 + (i * 7 % 4) * .35, 9 + (i * 5 % 4) * .8
            t = (x - l) / (r - l); d = straight(f'{x} {y-h-t*1.4}, {x+w} {y-h-t*1.5}, {x+w} {y-t*1.8}, {x} {y-t*1.8}')
            a.fill(d, colours[i % 8], 'stroke="#140802" stroke-width="4"'); a.line(f'M{f((x+.6)*K)} {f((y-h+2-t*1.4)*K)}h{f((w-1.2)*K)}M{f((x+.6)*K)} {f((y-2.4-t*1.4)*K)}h{f((w-1.2)*K)}', 4, '#f2cc70')
            x += w + .25; i += 1
    for d, w in (('13 30, 15.6 44, 18 60', [4, 4, 4]), ('53.4 25, 52 42, 49.6 60', [4, 4, 4]), ('15 46, 32 45, 52 42.4', [2.6, 2.6, 2.6]), ('17 59.4, 34 59, 50 57', [2.6, 2.6, 2.6])): limb(a, d, w, wood)
    top = smooth('4.6 13!, 12 14, 14 9.4!, 22 13, 30 15.4, 38 14, 45 8.6, 51.6 5.4, 57.6 8, 58 14, 55 18, 57 21.6!, 48 24.6, 30 28, 11 30.4!, 8 22')
    a.line(top, 12); a.fill(top, wood)
    for d in ('8 16, 16 19, 26 21, 38 19, 50 13', '9 20, 20 23.4, 34 23, 52 18.6', '11 27.4, 30 25.2, 55 20.6', '46 10.6, 52 8.4, 55 11, 52 13.6, 49.6 12'): a.line(smooth(d, False), 7, '#5c3010'); a.line(smooth(d, False), 4, '#f4c48c', 'transform="translate(0 -7)"')
    for x, y in ((22, 19.6), (39, 17.6)): a.fill(smooth(f'{x-5} {y-1.8}!, {x} {y-.4}, {x+5} {y-1.8}!, {x+2} {y+2.8}, {x-2} {y+2.8}') if x < 30 else smooth(f'{x-5} {y+.4}!, {x} {y-1.6}, {x+5} {y-3.4}!, {x+2.4} {y+1.8}, {x-2} {y+2.6}'), '#180600'); a.disc(x * K, (y + .6) * K, 11, '#ffc83c'); a.disc(x * K, (y + .6) * K, 4, '#180600')


def gytrash(a):
    ghost = a.lin(60, 60, 420, 440, (0, '#ffffff'), (.5, '#c8c4e4'), (1, '#6c668e'))
    ruff = smooth('4 48, 4 26, 8 12!, 14 14, 18 6!, 24 10, 30 5!, 36 10, 43 7!, 45 14, 51 17!, 51 24, 55 31!, 52 36, 55 44!, 48 46, 44 50, 30 50'); a.line(ruff, 13); a.fill(ruff, ghost)
    hair(a, ('10 16, 8 30, 7 44', '15 14, 13 28, 11 42', '40 11, 47 22, 50 36', '36 11, 44 24, 47 40', '47 26, 51 36', '20 9, 17 16'), 7, '#7a74a0')
    for d in ('13 22, 10 11!, 21 14', '43 22, 45 10!, 34 14'): e = smooth(d + ', 28 20'); a.line(e, 9); a.fill(e, a.lin(80, 80, 360, 160, (0, '#e8e4fa'), (1, '#a49ec8')))
    head = smooth('14 22, 20 14.6, 28 13, 36 14.6, 42 22, 41.6 30, 37.4 34, 37 42, 33 46, 24 46, 20 42, 18.6 34, 14.6 30'); a.line(head, 11); a.fill(head, ghost)
    a.fill(smooth('24 24, 28 21, 32 24, 33 34, 28 37, 23 34'), '#fff', 'opacity=".75"')
    for x, s in ((21.4, 1), (35, -1)):
        a.disc(x * K, 25.4 * K, 26, '#ff2a1c', a.blur(8) + ' opacity=".7"'); a.fill(smooth(f'{x-4*s} 23!, {x+1.4*s} 24, {x+3.8*s} 27.4!, {x-1*s} 28.4'), '#1c0206'); a.disc(x * K, 25.9 * K, 11, '#ff4a2c'); a.disc(x * K, 25.9 * K, 5, '#fff0b0')
        a.line(smooth(f'{x-4.6*s} 21.4, {x+1*s} 22.4, {x+4.6*s} 26', False), 10, '#5a547c')
    nose = smooth('24 33.6, 28 32, 32 33.6, 30.6 36.6, 28 37.6, 25.4 36.6'); a.fill(nose, '#14101e'); a.line('M212 274Q222 268 232 272', 4, '#a8a4cc')
    jaw = smooth('19 38!, 28 40, 37 38!, 38.4 47, 35 56, 28 58.4, 21 56, 17.6 47'); a.line(jaw, 11); a.fill(jaw, ghost); m = smooth('20.6 39.4!, 28 41, 35.6 39.4!, 35.6 48, 32.4 53.4, 28 54.6, 23.6 53.4, 20.6 48'); a.fill(m, a.rad(224, 390, 80, (0, '#8c1828'), (1, '#1c0208')))
    tongue = smooth('25 48, 28 46.6, 31 48, 30.6 54, 28 55, 25.4 54'); a.fill(tongue, '#d85c6c')
    for x, h in ((21.8, 7), (34.4, 7), (25, 3), (28, 2.6), (31.2, 3)): a.fill(straight(f'{x-1.2} 40, {x+1.2} 40, {x} {40.4+h}'), '#fff')
    for x, h in ((23, 5.4), (33.2, 5.4)): a.fill(straight(f'{x-1.2} 53, {x+1.2} 53, {x} {53-h}'), '#fff')
    paw = smooth('12 58, 13 52, 19 49.6, 25 52, 26 59, 19 62'); a.line(paw, 10); a.fill(paw, ghost); hair(a, ('17 53, 16.6 58', '21 53, 21.4 58'), 6, '#5a547c')


def bowtruckle(a):
    bark = a.lin(140, 60, 420, 460, (0, '#e8c67a'), (.5, '#b07e34'), (1, '#5a3a10'))
    for d, w in (('28 14, 22 9, 19 5', [4, 3, .8]), ('22 9, 14 10, 11 13', [2.4, 2, .6]), ('36 12, 38 7, 44 4', [4, 3, .8]), ('38 7, 34 4', [2, .6]), ('8 47, 12 40, 20 36', [7, 7, 8]), ('10 40, 7 34, 9 28', [3, 2.4, .6])): limb(a, d, w, bark)
    for x, y, r in ((16, 9, -30), (10.6, 14.6, 40), (20, 6, 10), (43.4, 7.6, 50), (9.6, 28, -20), (33.6, 6, -60)):
        a.group(f'transform="translate({f(x*K)} {f(y*K)}) rotate({r})"'); a.fill('M0 26Q-22 0 0 -30Q22 0 0 26Z', a.lin(-14, -20, 14, 20, (0, '#c4e04c'), (1, '#4c7a14')), 'stroke="#1c2c04" stroke-width="5"'); a.line('M0 20V-18', 3, '#2c4c08'); a.end()
    limb(a, '46 46, 52 40, 54.6 31, 54 24', [6, 5, 4, 1.4], bark)
    head = smooth('20 24, 24 14, 32 9.6, 41 11, 47.4 17, 49.6 27, 49 38, 46 46, 38 51, 30 48, 24 41, 20.4 33'); a.line(head, 13); a.fill(head, bark)
    hair(a, ('27 14, 25 22, 25 34, 29 44', '33 11, 32 17', '38 12, 40 18, 45 21', '46 24, 47 34, 44 44', '35 33, 34 38', '30 40, 33 46', '43 38, 41 46'), 6, '#6a4412'); hair(a, ('29 13, 27 20', '42 14, 45 19', '27 34, 29 40'), 5, '#ffe6a4')
    for x, y, r in ((29.6, 26, 5), (42, 25, 4.3)):
        a.fill(smooth(f'{x-r-1} {y-1.6}!, {x} {y-r}, {x+r+.6} {y-.4}!, {x} {y+r*.9}'), '#241002'); a.disc(x * K, y * K, r * 6, a.rad(x * K - 6, y * K - 8, r * 7, (0, '#fff0a0'), (.45, '#ff8c1c'), (1, '#8c1c04'))); a.disc(x * K, y * K, r * 2.3, '#140400'); a.disc(x * K - 8, y * K - 9, 5, '#fff')
    a.line(smooth('23 22, 30 20, 35.6 24.6!', False), 13, '#4c2e08'); a.line(smooth('37.6 24.4, 42 19.6, 48 20.6', False), 13, '#4c2e08')
    limb(a, '36 26, 37 31, 40 35.4', [3, 4, 1], bark, edge=7)
    a.fill(smooth('27 38!, 35 40.4, 45 36.6!, 42.6 43.6, 36 46.4, 30 44'), '#2a0c04')
    for x, y in ((30.6, 39), (34.6, 39.8), (38.6, 39), (42.4, 37.6)): a.fill(straight(f'{x-1.4} {y-.4}, {x+1.4} {y-.8}, {x+.2} {y+3.2}'), '#f8e4a8')
    for d in ('38 48, 36 52, 31 56', '38 48, 36.6 54, 35 59', '39 48, 40 53, 39 57.6'): limb(a, d, [4, 2.6, .5], bark, edge=8)


def willow(a):
    a.fill(straight('4 12, 52 12, 52 50, 4 50'), a.lin(0, 100, 0, 400, (0, '#b8c4d4'), (1, '#6c7c94')))
    a.fill(smooth('4 36, 10 33, 18 36, 26 43, 26 52, 4 52'), '#50647c'); a.fill(smooth('52 34, 44 37, 38 44, 38 52, 52 52'), '#50647c')
    hill = smooth('4 54, 14 50, 30 48.4, 46 49.6, 56.6 54, 52 60, 30 62.6, 10 59'); a.line(hill, 10); a.fill(hill, a.lin(0, 390, 0, 490, (0, '#a8b83c'), (1, '#4c6414')))
    bark = a.lin(180, 100, 330, 420, (0, '#6c5c50'), (.5, '#46382e'), (1, '#1e1610'))
    for d, w in (('26 40, 18 32, 9 28, 7 19', [5, 4, 2.6, .6]), ('27 36, 20 26, 14 18, 9.6 6', [5, 4, 3, 1.4]), ('29 34, 25 24, 22.6 14, 21.6 4', [5, 4, 3, 1.4]), ('32 34, 33 22, 32.6 12, 33 3', [5, 4, 3, 1.4]),
                 ('34 36, 40 26, 42.6 16, 42 6', [5, 4, 3, 1.4]), ('36 40, 43 32, 48 26, 49 17', [5, 4, 2.6, .6])): limb(a, d, w, bark, edge=8)
    for d in ('18 25, 14 24, 11 20', '23.6 20, 27 15, 27 10', '33 20, 37 16, 37.6 11', '40 26, 46 22, 46.6 16', '14 30, 11 33, 7 33', '44 31, 47 33', '16 21, 17 16'): a.line(smooth(d, False), 10); a.line(smooth(d, False), 5, '#6c5c50')
    trunk = smooth('24 36, 30 32.6, 37 36, 38 44, 42 51, 48 55!, 38 53.6, 33 57!, 29 53.6, 18 56!, 23 50, 24.6 43'); a.line(trunk, 11); a.fill(trunk, bark)
    for d in ('27 38, 27.4 46, 24 53', '35 38, 35 46, 39 52', '31 48, 31.4 54'): a.line(smooth(d, False), 6, '#a08c78', 'opacity=".7"')
    for x, y in ((27.8, 40.4), (34, 40.4)): a.fill(smooth(f'{x-2} {y-1}!, {x} {y-1.6}, {x+2} {y-1 if x > 30 else y}!, {x} {y+1.6}'), '#0a0604')
    a.fill(smooth('27.4 45!, 31 43.8, 34.6 45!, 33 49, 31 50, 29 48.6'), '#0a0604')


FOES = {
    'aragog': ('3.5 3.5!, 46 3.5!, 46 22!, 51 20, 57 25, 60 32, 60 42, 58 51, 53 57.6, 48 54, 47 46.5!, 43 46.5!, 39 54, 33 61.6, 28 58, 23 53, 19 53, 17 46.5!, 3.5 46.5!', ('#4a2460', '#120818'), aragog),
    'gargoyle': ('3.5 3.5!, 45.5 3.5!, 45.5 12, 51 17, 53.5 24, 53 30, 49.5 35, 51 44, 51.5 54, 47 60, 42 60.5, 34 57, 25 50.5, 20 51.5, 16.5 46.5!, 3.5 46.5!', ('#1c5a60', '#0a1c20'), gargoyle),
    'gnome': ('4.5 4.5!, 47 4.5, 52 7.5, 54 14, 59 25!, 49 25, 46.5 30!, 47 44!, 50.5 49, 48 53, 45.6 60, 40 60.6, 32 57.6, 28.6 53, 28.4 47.5!, 4.5 47.5!', ('#9a1050', '#3c0420'), gnome),
    'washer': ('4.5 4.5!, 47 4.5!, 47 8, 56.5 12!, 56.5 18!, 54.5 19, 59 24!, 58.6 31.4!, 52 31.4, 50 40, 50 58.5!, 17 58.5!, 7 48!, 4.5 47!', ('#1c7a30', '#06300e'), washer),
    'basilisk': ('4.5 4.5!, 46.5 4.5!, 46.5 10, 54 13, 59 19, 61 27, 60 37, 57 44.5!, 55 46!, 56 53, 54 59, 48 61.6, 42 59.6, 33 54, 23 47.5!, 4.5 47.5!', ('#8a1040', '#30041a'), basilisk),
    'bookcase': ('2.5 10.4, 11.5 10!, 12.5 7, 17 7, 26 11.4, 39 9.4, 45 4.6, 52 2.6, 58 5, 61 10, 59.6 17, 60.6 22, 54.5 27.6!, 54.5 57.5!, 11.5 57.5!, 11.5 34!, 8 34, 6 24, 3 17', ('#1c48a0', '#0a2050'), bookcase),
    'gytrash': ('4.5 4.5!, 46.5 4.5!, 46.5 11, 52 17, 54 26, 56.6 36, 56.4 44, 53 51.4, 41 51.6!, 39.6 57, 34 60.4, 28 60.6, 14 61!, 11 52!, 13 47.5!, 4.5 47.5!', ('#a01c28', '#38060c'), gytrash),
    'bowtruckle': ('4.5 4.5!, 46.5 4.5!, 46.5 8, 49.6 12, 49.6 21.4!, 55 19.4, 57.6 22, 57.6 32, 55 42, 52 48!, 46 49, 43 56, 34 61, 28 57.6, 26.6 53, 28.6 47.5!, 4.5 47.5!', ('#1c2c90', '#080c38'), bowtruckle),
    'willow': ('4.5 12.5!, 9 12.5!, 7.6 4.6, 12 5, 16 12.5!, 20.6 12.5!, 19.6 3, 23.6 3, 25.4 12.5!, 29 12.5!, 31 1.6, 34.6 2, 37 12.5!, 40.4 12.5!, 39.6 5, 44 5, 45.6 12.5!, 50.6 16!, 50.4 26, 48.5 35!, 48.5 48!, 53 49, 57 54, 53 58.6, 44 61.5, 20 61.5, 10 58, 4.5 55!', ('#a8b4c8', '#7c8ca8'), willow),
}


ALL = {
    'remembrall': remembrall, 'bean': bean, 'sickle': sickle, 'house-points': house_points, 'two-houses': two_houses,
    'card-tray': pentagon_box, 'card-pieces': pentagon_pieces, 'card-glow': pentagon_glow, 'wizard': wizard, 'scar': scar,
    'tube': lambda: tube('mid'), 'tube-right': lambda: tube('right'), 'tube-left': lambda: tube('left'),
    'life': lambda: juice('', False), 'life-end': lambda: juice('right', False),
    'foe': lambda: juice('', True), 'foe-end': lambda: juice('left', True),
    'arrows': arrows, 'frame': frame, 'box': box, 'tick': tick, 'blank-card': blank_card, 'held-card': held_card,
    'card-border': card_border, 'star': star, 'little-harry': little_harry, 'snitch': snitch_mark,
    'disc-gryffindor': disc_gryffindor, 'disc-hufflepuff': disc_hufflepuff, 'disc-ravenclaw': disc_ravenclaw,
    'disc-slytherin': disc_slytherin, 'broom': broom, 'pitch': pitch,
    **{f'shield-{h}': (lambda h=h: shield(h)) for h in HOUSES},
    'go': lambda: gilded(256, 128, ('G', (48, 19, 140, 107)), ('o', (142, 40, 210, 107)), ink=4.6),
    'start-1': lambda: gilded(128, 128, ('1', (45, 19, 87, 108)), ink=4.6), 'start-2': lambda: gilded(128, 128, ('2', (30, 21, 99, 107)), ink=4.6),
    'start-3': lambda: gilded(128, 128, ('3', (31, 20, 99, 106)), ink=4.6), 'start-x': lambda: gilded(128, 128, ('x', (30, 32, 102, 100)), ink=4.6),
    'lap-1': lambda: gilded(128, 64, ('1', (38, 8, 58, 50)), ink=2.2, bevel=.8), 'lap-2': lambda: gilded(128, 64, ('2', (25, 11, 56, 51)), ink=2.2, bevel=.8),
    'of-2': lambda: gilded(64, 64, ('/', (5, 9, 25, 48)), ('2', (26, 11, 55, 49)), ink=2.2, bevel=.8),
    'first': lambda: gilded(128, 64, ('1', (38, 8, 58, 50)), ('st', (58, 13, 90, 37)), ink=2.2, bevel=.7),
    'second': lambda: gilded(128, 64, ('2', (25, 11, 56, 51)), ('nd', (61, 10, 105, 38)), ink=2.2, bevel=.7),
    'fred': lambda: name_sign('Fred', (26, 4, 39, 22), (40, 8, 80, 22)), 'fred-lit': lambda: name_sign('Fred', (28, 6, 41, 24), (42, 10, 82, 24), True),
    'harry': lambda: name_sign('Harry', (26, 4, 43, 22), (44, 8, 98, 22)), 'harry-lit': lambda: name_sign('Harry', (28, 6, 45, 24), (46, 10, 100, 24), True),
    'fred-glow': lambda: name_glow(25, 81), 'harry-glow': lambda: name_glow(25, 97),
    'numbers': lambda: counters(False), 'score': lambda: counters(True), 'ring': ring, 'ring-glow': ring_glow,
    'ring-missed': lambda: streaks('#c81400', '#ff4a24', '#ff9a70', '#ffe8d8'), 'ring-next': lambda: streaks('#0c9a10', '#4cf020', '#f4ff3c', '#fffff0'),
    'dumbledore': dumbledore, 'hooch': hooch, **{f'foe-{n}': (lambda v=v: foe(*v)) for n, v in FOES.items()},
    'clock': clock, 'clock-hand': clock_hand, 'cup': cup, 'hogwarts': hogwarts, 'racing-snitch': racing_snitch,
    'snitch-trail': lambda: snitch_trail(False), 'snitch-trail-fast': lambda: snitch_trail(True), 'pad-buttons': pad_buttons,
    **{f'league-{h}': (lambda h=h: shield(h, 'translate(24.7 19.6) scale(.913)')) for h in HOUSES},
    **{f'record-{h}': (lambda h=h: shield(h, 'translate(30 16) scale(.9)', True)) for h in HOUSES},
    **{f'track-{h}': (lambda h=h: track(h)) for h in HOUSES}, **{f'seeker-{h}': (lambda h=h: seeker(h)) for h in HOUSES},
}

if __name__ == '__main__':
    for name, draw in ALL.items():
        if len(sys.argv) < 3 or name in sys.argv[2:]:
            draw().save(sys.argv[1], name)
