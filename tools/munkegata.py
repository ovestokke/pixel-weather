#!/usr/bin/env python3
"""Draw Torvet looking south along Munkegata. Run with Python and Pillow."""
from math import cos, sin, tau
from pathlib import Path
from random import Random

from PIL import Image, ImageDraw

SIZE = (256, 190)
ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'target' / 'munkegata'

# Sky, granite and slate, verdigris, trees, plaster and brick, paving.
PALETTE = [
    '5486b4', '74a4cc', '97bed9', 'bcd5df', 'f2dfc1', 'fff2d5',
    '252a40', '393f57', '535973', '707691', '9399af', 'afb7c4',
    '1e3940', '285354', '3a7971', '6ba896',
    '284947', '416453', '6e9057', 'a2b864',
    '773e44', 'b55845', 'e27c54', 'ac703f', 'df9f53', 'ffd486',
    'e7c49e', 'bd9981', '756c78', '958793', 'b8a7a2', 'd5bfb0',
]
INK = [bytes.fromhex(c) for c in PALETTE]
CLEAR = 255


def layer():
    return Image.new('L', SIZE, CLEAR)


class Pen:
    def __init__(self, image):
        self.d = ImageDraw.Draw(image)

    def box(self, c, x, y, r, b):
        self.d.rectangle((x, y, r, b), c)

    def line(self, c, *points):
        self.d.line(points, c)

    def poly(self, c, *points):
        self.d.polygon(points, c)

    def oval(self, c, x, y, w, h):
        self.d.ellipse((x-w, y-h, x+w, y+h), c)

    def sprite(self, x, y, inks, rows):
        for j, row in enumerate(rows):
            for i, key in enumerate(row):
                if key != '.':
                    self.d.point((x+i, y+j), inks[key])


def sky(p):
    for y, c in [(0, 0), (24, 1), (46, 2), (65, 3), (86, 4)]:
        p.box(c, 0, y, 255, 189)
    for x, y, w, c in [(10, 23, 52, 1), (40, 22, 12, 1), (129, 24, 52, 0),
                       (183, 25, 22, 0), (10, 46, 37, 1), (112, 45, 23, 2),
                       (158, 46, 47, 1), (176, 47, 13, 1), (95, 65, 37, 2),
                       (0, 64, 33, 3), (190, 85, 28, 4), (100, 86, 17, 3)]:
        p.line(c, x, y, x+w, y)


def clouds(p):
    # Each row is an independent bank, with a low, flat underside.
    for x, y, widths in [(15, 60, [(-18, 28), (-9, 23), (-6, 20), (-4, 10), (1, 8)]),
                         (205, 55, [(-26, 26), (-18, 23), (-13, 18), (-11, 7),
                                    (-6, 6), (-3, 4)]),
                         (117, 76, [(-17, 13), (-11, 7), (-4, 4)]),
                         (245, 72, [(-21, 16), (-13, 14), (-8, 9), (-4, 6)])]:
        for j, (l, r) in enumerate(widths):
            p.line(3 if j == 0 and y < 65 else 5, x+l, y-j, x+r, y-j)
        p.line(5, x+widths[0][1]+3, y-1, x+widths[0][1]+8, y-1)


def distance(p):
    p.poly(11, 0, 83, 34, 87, 56, 94, 80, 92, 112, 99, 137, 96,
           166, 97, 198, 88, 224, 90, 255, 83, 255, 125, 0, 125)
    p.poly(10, 0, 104, 40, 98, 67, 96, 99, 103, 131, 102, 162, 104,
           198, 97, 230, 102, 255, 97, 255, 123, 0, 123)
    # North transept, crossing tower and long nave. The west front is right.
    p.box(9, 122, 98, 173, 114)
    p.box(8, 124, 97, 173, 102)
    p.box(14, 124, 95, 173, 100)
    p.line(15, 124, 95, 173, 95)
    for x in range(124, 174, 4):
        p.line(8, x, 104, x, 110)
        p.line(10, x-1, 102, x-1, 111)
    for x in (164, 171):
        p.box(8, x-2, 91, x+2, 108)
        p.box(9, x-2, 92, x, 104)
        p.line(7, x, 94, x, 98)
        p.poly(14, x-2, 91, x, 85, x+2, 91)
        p.line(15, x-2, 91, x, 85)
    p.box(8, 139, 87, 151, 102)
    p.box(9, 139, 88, 147, 99)
    p.line(10, 139, 88, 151, 88)
    for x in (141, 144, 147, 150):
        p.line(7, x, 90, x, 94)
    p.poly(13, 139, 87, 145, 61, 151, 87)
    p.poly(14, 139, 86, 145, 61, 146, 86)
    p.line(15, 140, 85, 145, 64)
    p.line(8, 145, 58, 145, 63)
    p.line(8, 144, 60, 146, 60)
    for x in (139, 151):
        p.line(8, x, 80, x, 87)
        p.line(13, x-1, 86, x+1, 86)
    p.poly(8, 136, 103, 145, 93, 154, 103, 154, 113, 136, 113)
    p.poly(10, 138, 103, 145, 95, 152, 103, 152, 112, 138, 112)
    p.line(9, 145, 96, 145, 112, 152, 112, 152, 103, 145, 96)
    p.oval(8, 145, 101, 2, 2)
    p.line(10, 144, 101, 146, 101)
    p.line(10, 145, 100, 145, 102)
    for x in (142, 145, 148):
        p.line(8, x, 104, x, 109)
        p.line(7, x, 105, x, 108)
    p.box(7, 143, 111, 147, 114)


def pavement(p):
    p.poly(30, 141, 114, 149, 114, 255, 127, 255, 189, 0, 189, 0, 127)
    p.poly(31, 144, 114, 146, 114, 157, 130, 128, 130)
    p.box(30, 0, 130, 255, 189)
    p.poly(29, 0, 129, 107, 123, 74, 136, 0, 142)
    p.poly(29, 166, 123, 255, 120, 255, 150, 216, 146)
    p.poly(28, 191, 129, 255, 126, 255, 140, 210, 136)
    # Broken slab joints in perspective, leaving clear areas for future rain.
    rng = Random(622)
    for y, h in [(131, 3), (135, 4), (140, 5), (146, 6), (153, 7),
                 (161, 8), (170, 9), (180, 10), (191, 11)]:
        span = 3*h+5
        for a in range(-span+(y % 3)*h, 256, span):
            dx = round((a-145)*h/(y-88))
            if rng.randrange(3) == 0:
                p.line(29, a, y, a-dx, y-h+1)
            if rng.randrange(4):
                p.line(29, a, y, a+rng.randrange(h+2, span+1), y)
            if rng.randrange(3):
                p.line(31, a+1, y+1, a+rng.randrange(2, h+4), y+1)
    # The inlaid sundial is circular in plan but very shallow at street level.
    x, y = 83, 146
    for w, h, c in [(110, 24, 28), (108, 23, 29), (103, 21, 31),
                    (100, 20, 28), (97, 19, 30)]:
        p.oval(c, x, y, w, h)
    p.d.ellipse((x-56, y-11, x+56, y+11), outline=29)
    for i in range(48):
        a = tau*i/48
        r = 88 if i % 4 == 0 else 98
        p.line(28, x+round(108*cos(a)), y+round(23*sin(a)),
               x+round(r*cos(a)), y+round((r-2)*.21*sin(a)))
    for i in range(0, 24, 3):
        a = tau*i/24
        p.line(27, x, y, x+round(98*cos(a)), y+round(20*sin(a)))
    p.poly(29, 77, 146, 111, 143, 164, 150, 176, 153, 151, 154, 112, 150, 80, 150)
    p.poly(28, 72, 144, 111, 144, 137, 148, 112, 148, 92, 147)
    for x, y, w in [(0, 139, 23), (47, 142, 11), (13, 154, 16), (126, 139, 19),
                    (121, 156, 12), (8, 178, 23), (0, 180, 26), (170, 175, 26),
                    (211, 155, 14), (89, 186, 34), (225, 166, 11), (202, 168, 25)]:
        p.line(31, x, y, x+w, y)
    p.poly(29, 0, 137, 56, 136, 66, 139, 48, 140, 25, 140, 12, 143, 0, 143)
    p.poly(29, 255, 141, 223, 145, 232, 147, 255, 149)


def window(p, x, y, w, h, trim, reflection):
    p.box(trim, x-1, y-1, x+w, y+h)
    p.box(7, x, y, x+w-1, y+h-1)
    p.box(reflection, x, y+1, x+w-2, y+h-1)
    p.line(8, x, y+2, x+w-1, y+2)
    if w > 3:
        p.line(trim, x+w//2, y, x+w//2, y+h-1)
    p.line(6, x-1, y+h+1, x+w, y+h+1)


def houses(p):
    # Receding facades either side of the avenue.
    for x, y, w, wall, roof in [(116, 103, 17, 26, 8), (159, 102, 15, 27, 8),
                                (103, 98, 19, 21, 7), (91, 95, 18, 26, 8),
                                (171, 96, 21, 24, 7), (67, 93, 28, 23, 7)]:
        p.box(wall, x, y, x+w, 126)
        p.poly(roof, x-1, y, x+3, y-6, x+w-3, y-6, x+w+1, y)
        p.line(6, x-1, y, x+w+1, y)
        for i in range(x+2, x+w-1, 5):
            for j in range(y+3, 123, 7):
                p.box(8, i, j, i+1, j+3)
                p.line(7, i, j, i+1, j)
    # Red corner house along Munkegata, with the east wall in shade.
    p.poly(20, 48, 91, 76, 100, 76, 127, 48, 131)
    p.poly(7, 46, 90, 42, 80, 69, 92, 77, 100)
    for i in range(4):
        x = 52+i*6
        p.line(8, x, 92+i*2, x, 89+i*2)
        for j in (96+i*2, 108+i, 120):
            p.box(7, x, j, x+2, j+5)
            p.line(9, x, j+1, x+1, j+1)
    p.box(21, -1, 88, 49, 131)
    p.box(22, -1, 90, 47, 128)
    p.box(8, -1, 73, 42, 88)
    p.poly(8, 41, 73, 50, 88, 41, 88)
    p.line(7, 0, 72, 42, 72, 51, 88)
    p.box(7, 0, 86, 50, 88)
    p.line(26, 0, 89, 49, 89)
    for x in (5, 30):
        p.box(20, x, 66, x+4, 74)
        p.box(21, x, 67, x+2, 73)
        p.line(7, x-1, 66, x+5, 66)
    for x in (1, 17, 33):
        p.poly(7, x-2, 85, x+3, 76, x+8, 85)
        p.poly(26, x, 85, x, 81, x+3, 78, x+6, 81, x+6, 85)
        p.box(7, x+1, 81, x+5, 85)
        p.line(10, x+2, 82, x+2, 84)
        p.line(10, x+4, 82, x+4, 84)
    p.box(21, 0, 103, 49, 106)
    p.line(26, 0, 104, 49, 104)
    for x in (2, 12, 22, 32, 42):
        window(p, x, 93, 5, 7, 26, 9)
        p.box(20, x-1, 110, x+6, 129)
        p.box(6, x, 111, x+5, 127)
        p.box(8, x, 112, x+4, 118)
        p.box(24, x, 121, x+3, 125)
        p.line(25, x, 121, x+2, 121)
    p.box(7, 0, 129, 48, 131)
    p.box(20, 0, 108, 38, 111)
    for x in range(-2, 37, 4):
        p.poly(5 if x % 8 == 2 else 21, x, 108, x+3, 108, x+1, 113, x-2, 113)
        p.line(26 if x % 8 == 2 else 20, x-2, 114, x+1, 114)
    # Warm pale facade across the west side of Torvet.
    p.box(27, 184, 90, 255, 129)
    p.box(26, 186, 92, 255, 128)
    p.poly(8, 182, 90, 191, 77, 255, 77, 255, 90)
    p.line(7, 182, 90, 191, 77, 255, 77)
    p.box(7, 182, 89, 255, 91)
    p.line(5, 184, 92, 255, 92)
    for x in (196, 229, 251):
        p.box(7, x, 71, x+4, 79)
        p.box(8, x, 72, x+2, 78)
        p.line(6, x-1, 71, x+5, 71)
    for x in range(190, 256, 11):
        p.box(7, x, 83, x+5, 88)
        p.line(10, x+1, 84, x+4, 84)
        p.box(9, x+1, 85, x+3, 87)
    for y in (96, 107, 118):
        p.line(27, 185, y+8, 255, y+8)
        for x in range(188, 256, 9):
            window(p, x, y, 4, 5, 31, 9 if y != 118 else 24)
    p.box(7, 184, 128, 255, 130)


def tree(p, x, y, size, seed):
    rng = Random(seed)
    r = size//2
    p.line(7, x, y, x, y-size)
    p.line(7, x, y-size//3, x-r//2, y-size)
    p.line(7, x, y-size//3, x+r//2, y-size)
    if r >= 6:
        p.line(20, x-1, y, x-1, y-size)
    p.oval(16, x, y-size, r, r)
    for j in range(10):
        a = tau*j/10
        xx = x+round(r*.75*cos(a))
        yy = y-size+round(r*.81*sin(a))
        s = max(1, round(r*rng.uniform(.26, .56)))
        p.oval(16, xx, yy, s, s)
    p.oval(17, x-1, y-size-1, r-1, r-1)
    for dx, dy in [(4, 1), (-3, 3), (3, -4), (-4, -3), (0, -6)]:
        xx, yy = x+round(dx*r/7), y-size+round(dy*r/7)
        s = max(1, round(r*rng.uniform(.32, .53)))
        p.oval(17, xx, yy, s, s)
        if dx < 4:
            p.oval(18, xx-1, yy-1, s, s-1)
            if r >= 5:
                p.line(19, xx-s, yy-2, xx, yy-2)
                p.line(18, xx-s-1, yy, xx-s, yy)
                p.line(17, xx, yy+s-2, xx+1, yy+s-2)


def avenue(p):
    for i, (offset, y, s) in enumerate([(6, 117, 5), (9, 118, 7), (13, 120, 9),
                                         (17, 122, 11), (23, 124, 15), (30, 127, 18)]):
        for side in (-1, 1):
            x = 145+side*offset
            p.line(28, x-1, y, x+s//2, y)
            tree(p, x, y, s, 83+side*(i+1))
    tree(p, 62, 131, 22, 5)
    tree(p, 99, 126, 17, 13)
    tree(p, 246, 135, 25, 745)
    for x, y in [(62, 109), (246, 110), (99, 109), (175, 109), (115, 109)]:
        p.line(17, x-3, y+4, x-1, y+2, x, y+3, x+3, y+3)
        p.line(18, x-3, y+1, x-2, y+1)
        p.line(16, x+1, y+5, x+2, y+4, x+4, y+4)
        p.line(16, x+4, y, x+6, y)


def lamp(p, x, y, height):
    top = y-height
    p.line(6, x, top-2, x, y)
    p.box(6, x-1, y-6, x+1, y)
    p.line(6, x-2, y, x+2, y)
    p.line(8, x-1, y-5, x-1, y-2)
    p.line(6, x-2, top+6, x+2, top+6)
    p.poly(6, x-3, top, x+3, top, x+2, top+5, x-2, top+5)
    p.box(26, x-1, top+1, x+1, top+4)
    p.line(5, x-1, top+1, x-1, top+3)
    p.line(6, x-3, top, x+3, top)
    p.line(6, x-1, top-1, x+1, top-1)


def furniture(p):
    # Round glass pavilion and its rolled copper fascia.
    p.oval(28, 212, 135, 25, 3)
    p.box(6, 193, 119, 231, 133)
    for x in range(194, 231, 5):
        p.box(13, x, 120, x+3, 132)
        p.box(8, x, 123, x+2, 130)
        p.line(10, x, 123, x, 128)
        p.line(15, x, 122, x+3, 122)
    p.box(7, 206, 122, 215, 133)
    p.box(6, 207, 123, 214, 133)
    p.line(24, 210, 124, 210, 128)
    p.oval(6, 212, 119, 22, 3)
    p.box(12, 190, 113, 234, 119)
    p.box(13, 191, 113, 229, 118)
    p.box(14, 193, 113, 219, 118)
    for x in range(194, 228, 3):
        p.line(15 if x < 215 else 13, x, 113, x, 117)
    p.oval(12, 212, 113, 22, 2)
    p.oval(15, 212, 112, 21, 1)
    p.line(6, 191, 134, 232, 134)
    p.line(13, 208, 129, 209, 129)
    p.line(25, 212, 124, 213, 124)
    p.line(23, 212, 125, 213, 126)
    p.line(24, 217, 128, 219, 128)
    p.line(26, 217, 127, 218, 127)
    p.line(23, 202, 128, 204, 128)
    # Terrace, wooden benches and planters.
    for x, y in [(15, 136), (45, 135), (237, 142)]:
        p.line(28, x-8, y, x+12, y)
        p.box(7, x-7, y-6, x+7, y-2)
        p.line(23, x-6, y-5, x+6, y-5)
        p.line(24, x-6, y-3, x+6, y-3)
        for i in (-5, 5):
            p.line(6, x+i, y-5, x+i, y)
    for x, y in [(3, 140), (29, 138), (56, 137), (252, 144)]:
        p.box(7, x-5, y-4, x+5, y)
        p.box(8, x-5, y-4, x+2, y-1)
        p.oval(16, x, y-5, 6, 2)
        for i in (-4, -1, 2, 4):
            p.oval(18, x+i, y-6+i%2, 2, 1)
            p.line(22 if i%2 else 25, x+i, y-7, x+i+1, y-7)
    for x, y, h in [(104, 132, 24), (184, 132, 24), (36, 144, 42), (227, 146, 42)]:
        p.line(28, x-1, y+1, x+12, y+2)
        lamp(p, x, y, h)


def statue(p):
    # Low concentric granite steps and octagonal plinth.
    for w, y, h in [(30, 145, 5), (24, 142, 4), (18, 139, 3), (13, 136, 2)]:
        p.oval(7, 83, y+2, w, h)
        p.oval(8, 83, y+1, w, h)
        p.oval(11, 83, y, w, h)
        p.oval(10, 84, y, w-2, h-1)
    p.box(7, 73, 130, 93, 137)
    p.box(8, 75, 130, 91, 137)
    p.box(9, 75, 130, 80, 137)
    p.line(10, 75, 130, 75, 136)
    p.box(7, 72, 129, 94, 130)
    p.line(10, 72, 128, 94, 128)
    # Slightly tapered column. Narrow front-left sunward facet.
    p.poly(7, 77, 82, 89, 82, 91, 127, 75, 127)
    p.poly(8, 78, 82, 87, 82, 89, 127, 76, 127)
    p.poly(9, 78, 82, 83, 82, 82, 127, 76, 127)
    p.poly(10, 78, 82, 79, 82, 78, 127, 76, 127)
    for y in (96, 111, 125):
        p.line(8, 78, y, 82, y)
        p.line(7, 83, y, 88, y)
    p.box(7, 76, 83, 90, 84)
    p.poly(7, 71, 76, 95, 76, 89, 83, 77, 83)
    p.poly(8, 73, 77, 91, 77, 87, 82, 77, 82)
    p.poly(9, 74, 77, 80, 77, 79, 82, 77, 82)
    p.box(6, 70, 74, 96, 76)
    p.line(8, 70, 74, 96, 74)
    p.line(10, 71, 73, 95, 73)
    p.box(8, 77, 71, 89, 72)
    p.line(12, 78, 70, 88, 70)
    # Olav: conical helmet, armoured tunic, orb and cross in his left hand,
    # sword lowered across the legs from his right. Coordinates are native pixels.
    p.sprite(75, 41, {'#': 12, 's': 13, 'm': 14, '+': 15}, [
        '........#..........',
        '.......+m#.........',
        '......+mm##........',
        '......msss#........',
        '......#m###......#.',
        '......#sm##.....###',
        '......#ss#.......#.',
        '....+ms##s#.....+m#',
        '..+mmmmssss##..+ms#',
        '..mmsssssss##..mss#',
        '..ms#sssss#ms#.###.',
        '..ms#sssss##mssm#..',
        '..ms#ssss#.#sss#...',
        '..ms#ssss#..###....',
        '.ms##sssss#........',
        '.ms#+mmsss#........',
        '.ss#mmssss#........',
        '.##mmsmsss##.......',
        '.##+msssss##.......',
        '#.##+sssss##.......',
        '...##+######.......',
        '...ms#+#.ss#.......',
        '...ms##+#ms#.......',
        '...ms#.#+#s#.......',
        '...ms#..##s#.......',
        '...ss#...ms#.......',
        '...ss#...ss#.......',
        '...ss#...ss##......',
        '..####...####......',
    ])


def pools(p):
    # Broken shorelines follow the low spots between paving slabs. Leave dry
    # channels through the sundial and between the column and the avenue.
    p.poly(1, 5, 158, 17, 155, 14, 153, 32, 152, 38, 150, 51, 151,
           49, 154, 57, 155, 54, 157, 39, 158, 33, 161, 14, 160)
    p.poly(1, 119, 146, 127, 144, 125, 143, 144, 142, 150, 144, 169, 145,
           165, 148, 179, 150, 188, 149, 198, 152, 196, 155, 204, 157,
           192, 159, 175, 158, 172, 155, 157, 156, 155, 160, 165, 162,
           162, 165, 149, 166, 145, 164, 134, 165, 128, 162, 133, 159,
           126, 157, 132, 154, 124, 152, 110, 153, 116, 150, 130, 148)
    p.poly(1, 0, 175, 13, 173, 17, 170, 30, 171, 40, 168, 50, 170,
           46, 172, 60, 173, 57, 177, 47, 178, 48, 181, 35, 183,
           27, 181, 22, 182, 6, 180, 0, 181)
    p.poly(1, 61, 163, 70, 160, 67, 158, 87, 156, 100, 158, 106, 157,
           115, 159, 113, 162, 98, 164, 102, 166, 95, 170, 115, 171,
           120, 174, 134, 175, 130, 179, 111, 180, 106, 185, 92, 187,
           73, 186, 63, 184, 66, 181, 78, 178, 71, 175, 74, 172,
           68, 169, 74, 166)
    p.poly(1, 193, 168, 215, 165, 210, 162, 212, 158, 223, 156, 229, 153,
           246, 155, 244, 158, 254, 160, 247, 163, 231, 163, 237, 167,
           244, 168, 241, 172, 248, 176, 231, 180, 234, 182, 219, 183,
           208, 181, 214, 177, 204, 174, 188, 174, 181, 171)
    p.poly(1, 144, 182, 152, 179, 168, 180, 172, 178, 191, 180, 197, 185,
           184, 186, 173, 185, 164, 188, 151, 186, 154, 184)
    for x, y, w in [(3, 162, 9), (46, 164, 13), (106, 167, 10), (162, 141, 14),
                    (197, 147, 10), (228, 150, 8), (177, 162, 9), (121, 184, 15),
                    (25, 187, 9), (191, 176, 10), (168, 169, 8), (244, 185, 11)]:
        p.line(1, x, y, x+w, y)
        p.line(1, x+3, y-1, x+w-2, y-1)


def export(layers):
    assets = ROOT / 'assets' / 'munkegata'
    assets.mkdir(parents=True, exist_ok=True)
    (assets / 'palette.rgb').write_bytes(b''.join(INK))

    def save(name, image, first, end):
        (assets / f'{name}.idx').write_bytes(image.crop((0, first, image.width, end)).tobytes())

    def merge(*names):
        image = layer()
        for name in names:
            src = Image.frombytes('L', SIZE, layers[name].tobytes())
            image.paste(src, mask=src.point(lambda i: 0 if i == CLEAR else 255))
        return image

    save('skyline', merge('sky', 'distance'), 0, 127)
    save('clouds', layers['clouds'], 50, 77)
    save('square', merge('pavement', 'houses', 'avenue', 'furniture'), 66, 190)
    (assets / 'monument.idx').write_bytes(layers['statue'].crop((53, 41, 114, 153)).tobytes())
    mask = Image.new('L', SIZE)
    pools(Pen(mask))
    save('pools', mask, 140, 190)


def build():
    result = layer()
    layers = {}
    for draw in (sky, clouds, distance, pavement, houses, avenue, furniture, statue):
        image = layer()
        draw(Pen(image))
        if draw is not sky:
            assert image.crop((0, 0, 256, 40)).getextrema() == (CLEAR, CLEAR)
        result.paste(image, mask=image.point(lambda i: 0 if i == CLEAR else 255))
        image.putpalette(b''.join(INK) + bytes(3*(256-len(INK))))
        layers[draw.__name__] = image
    assert result.getextrema()[1] < len(INK) <= 32
    result.putpalette(b''.join(INK))
    return result.convert('RGB'), layers


if __name__ == '__main__':
    native, layers = build()
    export(layers)
    (OUT / 'layers').mkdir(parents=True, exist_ok=True)
    for name, image in layers.items():
        image.save(OUT / 'layers' / f'{name}.png', transparency=CLEAR)
    native.save(OUT / 'native.png')
    native.resize((512, 380), Image.Resampling.NEAREST).save(OUT / '2x.png')
    print(f'{len(native.getcolors())} colours, {len(layers)} layers → {OUT}')
