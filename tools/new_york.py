#!/usr/bin/env python3
"""An old Manhattan side street looking towards the Empire State Building."""
from pathlib import Path
from random import Random
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[1] / 'target' / 'new-york'
SIZE = 256, 190
PALETTE = [
    '6086ae', '7fa4c7', 'a1bdd4', 'c6d3d7', 'f2d8b9', 'ffe5bd',
    '24273c', '34354b', '494b62', '666880', '9392a0', 'b8a9a6',
    '915950', 'c88864', 'ecaf70', 'ffe0a1', 'fff2d6',
    '703f40', 'a6503d', 'ce6b48', 'ec9760', '3b4948', '476656',
    '6b8958', 'a4b860', 'a47150', 'ed9b28', '816a69', '483744',
    '80777f', 'a49594', 'c6b4aa',
]
INK = [bytes.fromhex(c) for c in PALETTE]
CLEAR = 255


class Pen:
    def __init__(self):
        self.image = Image.new('L', SIZE, CLEAR)
        self.d = ImageDraw.Draw(self.image)

    def box(self, c, x, y, r, b):
        self.d.rectangle((x, y, r, b), c)

    def line(self, c, *pts):
        self.d.line(pts, c)

    def poly(self, c, *pts):
        self.d.polygon(pts, c)

    def oval(self, c, x, y, w, h):
        self.d.ellipse((x-w, y-h, x+w, y+h), c)


def sky(p):
    for i, y in enumerate([0, 20, 39, 59, 78, 99]):
        p.box(i, 0, y, 255, 189)
        if i:
            for x, w, dy in [(13*i, 41, 0), (68+9*i, 25, -1), (167-i*4, 27, 1), (209, 38, -1)]:
                p.line(i if dy < 0 else i-1, x, y+dy, x+w, y+dy)


def clouds(p):
    for x, y, c, strips in [
        (55, 49, 5, [(0, 41), (7, 39), (10, 29), (18, 26)]),
        (155, 44, 3, [(0, 46), (13, 48), (18, 33), (22, 31)]),
        (96, 65, 16, [(0, 23), (2, 19), (7, 15)]),
        (143, 63, 5, [(0, 33), (7, 38), (17, 27)]),
    ]:
        for j, (a, b) in enumerate(strips):
            p.line(c, x+a, y-j, x+b, y-j)
        p.line(c, x-9, y, x-4, y)
        p.line(c, x+5, y+2, x+14, y+2)


def empire(p):
    # Setback crown, observation decks, fluted limestone bays and broadcast mast.
    x = 134
    p.line(9, x, 22, x, 48)
    p.line(16, x, 24, x, 30)
    p.box(22, x, 21, x, 22)
    p.box(9, x-1, 32, x+1, 45)
    p.line(15, x, 32, x, 42)
    for y, w, b in [(40, 2, 48), (46, 3, 53), (51, 5, 57), (56, 7, 66),
                    (65, 9, 106), (98, 12, 115), (109, 16, 130)]:
        p.box(9, x-w, y, x+w, b)
        p.box(13, x-w+1, y+1, x+1, b)
        if w > 2:
            p.box(10, x+2, y+1, x+w-1, b)
        p.line(15, x-w, y, x+1, y)
        p.line(12, x+1, y+1, x+1, b)
        for col in range(x-w+1, x+2, 3):
            p.line(15, col, y+1, col, b)
            for row in range(y+2, b, 3):
                p.line(9 if row % 4 else 16, col+1, row, col+1, row+1)
        for col in range(x+3, x+w, 2):
            p.line(8, col, y+2, col, b)
            for row in range(y+4, b, 7):
                p.box(14, col, row, col, row)
    for y, w in [(45, 3), (53, 6), (60, 7), (64, 8)]:
        p.line(8, x-w, y, x+w, y)
        p.line(16, x-w, y-1, x+1, y-1)
    p.box(15, 131, 55, 135, 59)
    p.box(16, 132, 55, 133, 59)
    p.line(13, 134, 60, 134, 91)


def tower(p, rng, x, y, w, shade, side, step=4):
    end = x+w-1
    p.box(shade, x, y, end, 132)
    edge = x+w//3 if side else end-w//3
    a, b = (x, edge) if side else (edge, end)
    p.box(shade+1, a, y+1, b, 132)
    p.line(shade-1, x, y, end, y)
    p.box(shade, x+2, y-3, x+w//2, y-1)
    if w >= 13:
        p.line(shade, end-4, y-7, end-4, y-1)
    for col in range(x+1, end-1, step):
        if col == edge:
            continue
        for row in range(y+3, 131, step+1):
            lit = rng.randrange(11)
            color = (14 if shade >= 9 else 15) if lit == 0 else shade-int(not a <= col <= b)
            p.box(color, col, row, col+step-3, row+step-3)


def distance(p):
    rng = Random(1931)
    for x, y, w in [(85, 72, 19), (102, 83, 8), (114, 89, 9), (148, 77, 10),
                    (158, 70, 12), (170, 79, 18)]:
        tower(p, rng, x, y, w, 10, x < 130, 3)
    empire(p)
    for x, y, w, shade in [(76, 61, 15, 8), (90, 68, 14, 9), (103, 93, 13, 9),
                           (113, 103, 8, 9), (119, 116, 14, 10), (132, 112, 9, 9),
                           (141, 99, 14, 8), (152, 87, 12, 9), (164, 54, 18, 8),
                           (181, 76, 20, 7)]:
        tower(p, rng, x, y, w, shade, x > 130, 3 if w < 13 else 4)
    # Manhattan rooftop water tank and lattice legs.
    for x, y in [(106, 85), (147, 91)]:
        p.box(8, x, y, x+5, y+5)
        p.poly(8, x-1, y, x+2, y-3, x+6, y)
        p.line(8, x, y+5, x+5, y+8)
        p.line(8, x+5, y+5, x, y+8)
    # A narrow, hazy glimpse of the avenue continuing past the intersection.
    p.box(9, 116, 122, 146, 132)
    p.poly(11, 126, 133, 131, 126, 134, 126, 139, 133)
    for x in (116, 121, 125, 139, 144):
        p.oval(8, x, 126, 3, 4)
        p.oval(21, x, 125, 3, 3)
        p.line(8, x, 127, x, 132)
    p.line(10, 113, 133, 148, 133)
    for x in range(92, 165, 4):
        p.line(rng.choice([10, 14, 7, 22]), x, 130, x+1, 130)

def street(p):
    # Vanishing point at (132, 128). Cast shadows stretch across the avenue.
    p.box(29, 0, 133, 255, 189)
    p.poly(30, 126, 133, 139, 133, 210, 189, 57, 189)
    p.poly(29, 115, 139, 153, 139, 194, 168, 174, 168, 162, 158, 88, 158)
    p.poly(9, 0, 151, 51, 148, 70, 154, 106, 154, 155, 177, 0, 185)
    p.poly(8, 0, 158, 32, 163, 48, 172, 64, 172, 80, 182, 0, 185)
    p.poly(9, 255, 153, 207, 154, 174, 172, 255, 170)
    # Flagstone walks and the cut-stone curb.
    for side in [0, 1]:
        def x(u): return 255-u if side else u
        p.poly(7, x(0), 185, x(113), 133, x(0), 130)
        p.poly(11 if side else 30, x(0), 181, x(113), 133, x(0), 130)
        p.poly(29, x(0), 163, x(98), 138, x(0), 137)
        p.line(31, x(0), 181, x(113), 133)
        p.line(10, x(0), 182, x(113), 133)
        for a in [2, 27, 49, 65, 78, 88, 96, 103]:
            y = 181-round(a*48/113)
            p.line(9, x(a), y, x(max(0,a-(115-a)//3)), y-1)
            p.line(8, x(a), y+1, x(a), y+2)
    # Crosswalk: set back from the viewer, broken paint in the wheel tracks.
    for i in range(-5, 6):
        a, b = 127+i*14, 126+i*19
        p.poly(11 if i < 0 else 31, a, 158, a+7, 158, b+10, 168, b, 168)
        p.line(30 if i < 0 else 4, a, 158, a+7, 158)
    for x, y, w in [(107, 139, 7), (145, 138, 9), (126, 145, 8), (102, 162, 15),
                    (165, 151, 14), (184, 163, 20), (23, 170, 41), (209, 181, 23),
                    (80, 175, 7), (105, 185, 15), (175, 187, 21), (132, 166, 4)]:
        p.line(29, x, y, x+w, y)
    p.oval(8, 96, 177, 15, 3)
    p.oval(9, 96, 177, 12, 2)
    for x in range(87, 106, 3):
        p.line(8, x, 176, x+1, 178)
    p.line(11, 89, 180, 102, 180)
    for y, h in [(136, 2), (142, 4), (151, 5), (177, 12)]:
        p.line(14, 131, y, 130, y+h)
        p.line(25, 133, y, 133, y+h)


def tank(p, x, y):
    for u in [x-6, x+6]:
        p.line(7, u, y+13, u, y+27)
        p.line(7, u, y+15, 2*x-u, y+24)
    p.box(7, x-8, y+4, x+8, y+17)
    p.box(27, x-7, y+5, x+6, y+16)
    p.box(12, x-6, y+5, x-1, y+16)
    for dx in [-6,-4,-1,3,5]:
        p.line(28, x+dx, y+5, x+dx, y+16)
    p.line(13, x-5, y+5, x-5, y+15)
    for dy in [6, 12, 16]:
        p.line(7, x-8, y+dy, x+8, y+dy)
    p.poly(6, x-10, y+4, x, y-1, x+10, y+4)
    p.poly(9, x-8, y+3, x, y, x+2, y+3)
    p.line(7, x, y-3, x, y)


def facade(p, left, start, end, top, far_top, bottom, far_bottom, cols, rows, colors, escape=False):
    # Vertical edges stay vertical. Project floors, sills and cornices along the street.
    wall, dark, light, stone = colors
    rng = Random(start+100*left)
    def x(u): return u if left else 255-u
    def y(u, v):
        t = (u-start)/(end-start)
        return round((1-v)*(top+(far_top-top)*t) + v*(bottom+(far_bottom-bottom)*t))
    def band(c, a, b, v, h, off=0):
        l, r = y(a, v)+off, y(b, v)+off
        p.poly(c, x(a), l, x(b), r, x(b), r+h, x(a), l+h)
    def quad(c, a, b, v, w):
        p.poly(c, x(a), y(a,v), x(b), y(b,v), x(b), y(b,w), x(a), y(a,w))
    quad(wall, start, end, 0, 1)
    quad(dark, end-2, end, 0, 1)
    tall = bottom-top > 78
    for i in range((end-start)*2):
        u = rng.randrange(start,end-2)
        j = rng.uniform(.07,.71)
        p.line(rng.choice([dark,light]), x(u), y(u,j), x(u+1), y(u,j))
    # Carved parapet with corbels.
    for c, off, h in [(6, -1, 3), (stone, -1, 0), (dark, 3, 3), (light, 4, 0)]:
        band(c, start-1, end+1, 0, h, off)
    if tall:
        for a in range(start+1, end, 4):
            p.line(7, x(a), y(a,0)+3, x(a), y(a,0)+6)
    pitch = (end-start)/cols
    for row in range(rows):
        v = .09 + row*.65/rows
        w = v + .46/rows
        for col in range(cols):
            a = start+round((col+.21)*pitch)
            b = start+round((col+.77)*pitch)
            quad(dark, a-1, b+1, v, w)
            quad(6, a, b, v, w)
            if b-a >= 3:
                quad(rng.choice([8,8,9,7]), a+1, b-1, v+.018, w-.012)
                if rng.randrange(7) == 0:
                    quad(14, a+1, b-1, v+.02, (v+w)/2)
                if b-a >= 6:
                    quad(7, (a+b)//2, (a+b)//2, v, w)
                band(7, a, b, (v+w)/2, 0)
            band(light, a-1, b+1, w, 0)
            band(stone, a-1, b+1, v, 0, -1)
            if tall:
                band(stone, a, b, v, 0, -2)
                band(6, a-1, b+1, w, 0, 1)
    # Recessed doors, display windows and canvas awnings.
    quad(7, start, end, .75, 1)
    for col in range(cols):
        a = start+round((col+.10)*pitch)
        b = start+round((col+.89)*pitch)
        quad(6, a, b, .78, .99)
        quad(9, a+1, b-1, .81, .95)
        quad(13 if left else 25, a+1, b-1, .86, .93)
        band(15, a+1, b-1, .86, 0)
        band(8, a, b, .91, 0)
        band(6, a, b, .84, 0)
        quad(7, (a+b)//2, (a+b)//2, .8, .96)
        band(10, a, b, .97, 0)
    band(6, start-1, end, .735, 2)
    band(stone, start-1, end, .735, 0)
    awning = 18 if left else 21
    band(awning, start, end-1, .76, 4)
    band(6, start, end-1, .76, 1, 5)
    for u in range(start+1, end-2, 5 if tall else 4):
        band(4 if left else 22, u, u+1, .76, 3)
    if not escape:
        return
    # Fire escape: one long diagonal flight per storey and projecting grilles.
    a, b = start+round(pitch*.8), start+round(pitch*2.74)
    for row in range(rows):
        v = .09 + (row*.65+.46)/rows
        if row:
            prev = v-.65/rows
            for offset in (0, 3):
                p.line(6, x(a+offset), y(a,prev)+1, x(b-4+offset), y(b,v)-1)
            for i in range(1,7):
                u = round(a+(b-4-a)*i/7)
                h = round(y(a,prev)+(y(b,v)-y(a,prev))*i/7)
                p.line(7, x(u), h, x(u+3), h)
        band(6, a-2, b+1, v, 1, 1)
        band(6, a-2, b+1, v, 0, -4)
        for u in range(a-2, b+2, 3):
            p.line(6, x(u), y(u,v)-4, x(u), y(u,v)+1)
        for u in (a, b-4):
            p.line(6, x(u), y(u,v)+2, x(u+3), y(u,v)+5)


def buildings(p):
    red = (18,17,19,14)
    clay = (12,28,13,11)
    buff = (13,12,14,15)
    shade = (27,28,12,11)
    grey = (9,8,10,11)
    # Silhouettes of service walls, attic stacks, and a rooftop tank.
    p.box(8, 0, 46, 25, 95)
    p.box(17, 15, 41, 20, 60)
    p.line(7, 14, 41, 21, 41)
    p.box(7, 40, 56, 52, 84)
    p.box(28, 223, 52, 255, 81)
    p.box(28, 233, 43, 238, 63)
    p.line(6, 232, 43, 239, 43)
    p.box(28, 54, 69, 77, 97)
    tank(p, 65, 48)
    p.box(17, 34, 54, 40, 78)
    p.box(28, 164, 82, 188, 113)
    p.box(8, 191, 62, 218, 93)
    p.box(7, 204, 55, 207, 73)
    p.box(6, 203, 55, 208, 56)
    p.line(7, 197, 51, 197, 66)
    p.line(7, 193, 53, 200, 53)
    for left, blocks in [(True, [
        (96, 117, 95, 110, 136, 133, 3, 2, grey, False),
        (79, 98, 92, 101, 139, 136, 3, 2, clay, False),
        (56, 81, 69, 83, 144, 139, 3, 3, red, False),
        (36, 57, 54, 65, 149, 144, 3, 4, buff, False),
        (-5, 37, 45, 63, 161, 149, 4, 4, red, True)]),
        (False, [
        (86, 109, 90, 105, 138, 133, 4, 2, shade, False),
        (66, 88, 82, 95, 143, 138, 3, 2, buff, False),
        (38, 67, 58, 73, 151, 143, 3, 4, grey, False),
        (-6, 40, 47, 67, 166, 151, 4, 4, shade, True)])]:
        for block in blocks:
            facade(p, left, *block)


def tree(p, x, y, h):
    rng = Random(x)
    r = h//3
    p.line(6, x-1, y, x-1, y-h+4)
    p.line(28, x, y, x, y-h+4)
    p.line(7, x, y-h//3, x+r//2, y-h+4)
    p.line(6, x, y-h//2, x-r//2, y-h+5)
    for dx, dy, w in [(0, 0, r), (-r//2, 1, r*2//3), (r//2, 0, r*2//3), (0, -r//2, r*2//3)]:
        a, b = x+dx, y-h+dy
        p.oval(21, a, b, w, w)
        p.oval(22, a, b-1, w-1, w-1)
        p.oval(23, a-1, b-w//3, w*3//4, w//2)
        for i in range(w*2):
            u, v = rng.randint(-w,w), rng.randint(-w,w)
            if u*u+v*v < w*w:
                p.line(24 if v < -w//3 else 22, a+u-1, b+v, a+u+1, b+v)


def lamp(p, x, base, direction):
    # Cast-iron bishop's crook street light.
    y = base-55
    def u(dx): return x+dx*direction
    p.box(6, x-3, base-2, x+3, base)
    p.box(6, x-2, base-10, x+2, base-1)
    p.box(6, x-1, y+6, x+1, base-10)
    p.line(9, x, y+7, x, base-2)
    for j in [9, 40, 45]:
        p.line(6, x-2, y+j, x+2, y+j)
    for j in [0,1]:
        p.line(6, x, y+7+j, u(1), y+4+j, u(5), y+j, u(10), y+j,
               u(13), y+3+j, u(13), y+6)
    p.line(6, x, y+11, u(6), y+5, u(6), y+3, u(4), y+3)
    p.oval(6, u(13), y+9, 3, 4)
    p.oval(15, u(13), y+9, 2, 3)
    p.line(16, u(13), y+8, u(13), y+11)
    p.line(6, u(9), y+6, u(17), y+6)
    p.line(6, u(11), y+5, u(15), y+5)


def furniture(p):
    for x, y, h in [(114, 134, 9), (149, 134, 10), (106, 135, 14), (154, 135, 11), (98, 138, 17), (166, 138, 15),
                    (85, 142, 22), (182, 143, 23), (51, 153, 34), (217, 157, 37)]:
        tree(p, x, y, h)
    for x, y in [(75,145), (191,146)]:
        p.box(6, x-1, y-23, x, y)
        p.box(6, x-2, y-25, x+1, y-17)
        p.box(26, x-1, y-24, x, y-18)
        p.line(18, x-1, y-23, x, y-23)
    lamp(p, 30, 163, 1)
    lamp(p, 234, 169, -1)
    # Street blades without lettering.
    for x, y in [(30,129), (234,135)]:
        p.box(6, x-7, y, x+7, y+4)
        p.box(22, x-6, y+1, x+6, y+3)
        p.line(11, x-5, y+1, x+5, y+1)
    # Fire hydrant and a small pool of shade.
    p.oval(8, 15, 171, 8, 1)
    p.box(6, 11, 161, 17, 170)
    p.box(17, 12, 160, 16, 169)
    p.box(18, 12, 161, 14, 168)
    p.line(20, 12, 160, 15, 160)
    p.box(6, 9, 163, 19, 165)
    p.line(19, 10, 163, 17, 163)
    p.line(6, 10, 170, 18, 170)


def traffic(p):
    for x, y, w, c in [(122, 134, 5, 10), (108, 137, 8, 25), (143, 134, 6, 8), (91, 141, 12, 9)]:
        h = w//3
        p.box(7, x, y-h, x+w, y)
        p.box(8, x+2, y-h-2, x+w-2, y-h)
        p.line(c, x+2, y-h-2, x+w-2, y-h-2)
        p.box(c, x, y-h, x+w, y-1)
        for a in [x, x+w-1]:
            p.line(18 if x > 130 else 16, a, y-2, a+1, y-2)
    # A yellow cab turning into the avenue.
    p.oval(8, 168, 148, 20, 2)
    p.poly(6, 149, 146, 149, 141, 157, 139, 162, 134, 174, 134, 179, 139, 184, 140, 184, 147, 151, 147)
    p.poly(26, 150, 145, 150, 142, 158, 140, 163, 135, 173, 135, 178, 140, 183, 141, 183, 145)
    p.poly(7, 160, 139, 164, 136, 173, 136, 176, 139)
    p.line(10, 163, 138, 165, 136)
    p.line(26, 167, 136, 167, 139)
    p.line(15, 150, 142, 157, 141, 181, 141)
    p.line(25, 159, 145, 183, 145)
    p.box(6, 150, 143, 159, 145)
    for x in [150, 158]:
        p.line(16, x, 143, x+1, 143)
    p.box(6, 166, 132, 171, 134)
    p.line(15, 167, 133, 170, 133)
    for x in range(163, 178, 2):
        p.line(7, x, 142, x, 142)
    for x in [161, 178]:
        p.oval(6, x, 146, 3, 3)
        p.oval(9, x, 146, 1, 1)


def puddles():
    # Mask only the asphalt below the curb. Keep the manhole and paint exposed.
    p = Pen()
    p.box(0, 0, 0, 255, 189)
    for x, y, w, h in [(131, 152, 25, 5), (139, 155, 20, 3), (86, 153, 19, 3),
                       (178, 155, 16, 2), (118, 163, 17, 3), (157, 164, 26, 2),
                       (55, 171, 30, 5), (43, 176, 23, 3), (16, 186, 24, 3),
                       (77, 186, 24, 2), (124, 182, 23, 5), (150, 176, 34, 6),
                       (138, 172, 29, 3), (193, 183, 21, 3), (216, 178, 18, 6),
                       (238, 187, 28, 3)]:
        p.oval(1, x, y, w, h)
    rng = Random(20)
    mask = p.image.copy()
    for y in range(140, 190):
        for x in range(256):
            sx = max(0, min(255, x+rng.randrange(-1, 2)+(y*3 % 5)-2))
            curb = 184 - min(x, 255-x)*.43
            water = y > curb and mask.getpixel((sx,y)) and not (y in (158,168) and x % 5)
            p.image.putpixel((x,y), int(bool(water)))
    return p.image.crop((0, 140, 256, 190))


def export(layers):
    assets = Path(__file__).resolve().parents[1] / 'assets' / 'new_york'
    assets.mkdir(parents=True, exist_ok=True)
    (assets / 'palette.rgb').write_bytes(b''.join(INK))
    (assets / 'pools.idx').write_bytes(puddles().tobytes())
    for name, start, end, sources in [
        ('skyline', 0, 133, ['sky', 'distance', 'street']),
        ('clouds', 38, 68, ['clouds']),
        ('road', 133, 190, ['street']),
        ('block', 40, 173, ['buildings', 'furniture', 'traffic']),
    ]:
        image = Image.new('L', SIZE, CLEAR)
        for source in sources:
            image.paste(layers[source], mask=layers[source].point(lambda n: 0 if n == CLEAR else 255))
        (assets / (name+'.idx')).write_bytes(image.crop((0, start, 256, end)).tobytes())


def build():
    layers = {}
    out = Image.new('L', SIZE, CLEAR)
    OUT.mkdir(parents=True, exist_ok=True)
    for draw in [sky, clouds, distance, street, buildings, furniture, traffic]:
        p = Pen()
        draw(p)
        layers[draw.__name__] = p.image
        p.image.save(OUT / (draw.__name__ + '.png'))
        out.paste(p.image, mask=p.image.point(lambda n: 0 if n == CLEAR else 255))
    assert out.getextrema()[1] < len(PALETTE) <= 32
    export(layers)
    out.putpalette(b''.join(INK))
    native = out.convert('RGB')
    native.save(OUT / 'native.png')
    native.resize((512, 380), Image.Resampling.NEAREST).save(OUT / '2x.png')


if __name__ == '__main__':
    build()
