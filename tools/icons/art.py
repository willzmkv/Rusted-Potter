"""Draws our own art in place of the game's flat pictures: python3 tools/icons/art.py rust/crates/hp2-ui/assets/art

Each file is as large as the picture it stands for, times eight (four for the large ones), and what is in it has the
same place and outline, for the game lays them out. Shapes and materials are from photos of the film props."""
import math, sys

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


ALL = {'remembrall': remembrall}

if __name__ == '__main__':
    for name, draw in ALL.items():
        if len(sys.argv) < 3 or name in sys.argv[2:]:
            draw().save(sys.argv[1], name)
