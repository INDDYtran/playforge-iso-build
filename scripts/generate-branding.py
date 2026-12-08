#!/usr/bin/env python3
"""Erzeugt die Playforge-Bildmarken im Design «Yozakura» (Nachtkirschblüte).

Klassische Anime-Szenerie: Nachthimmel im Verlauf von Indigo über Violett zu
Rosé, ein großer Mond mit weichem Hof, Schichtberge im Nebel, ein Torii auf
einem Hügel, treibende Kirschblütenblätter. Keine Raster, keine Scanlines,
keine harten Kanten – alles weich gezeichnet.

Alle Dateien werden deterministisch aus diesem Skript erzeugt:

    python3 scripts/generate-branding.py

Benötigt Pillow. Die Schrift ist die im Control Center gebündelte Geist Mono,
damit die Assets unabhängig vom Host reproduzierbar bleiben.
"""

from __future__ import annotations

import math
import random
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
FONT_PATH = ROOT / "control-center/assets/fonts/GeistMono-Variable.ttf"

SEED = 20260707

# ---------------------------------------------------------------- Farbpalette
NIGHT_TOP = (16, 13, 38)        # tiefes Nachtindigo
NIGHT_MID = (42, 32, 80)        # Violett
DUSK = (104, 62, 116)          # Dämmerung
HORIZON_ROSE = (206, 122, 132)  # Rosé am Horizont
HORIZON_WARM = (246, 196, 158)  # warmes Licht direkt über der Linie

SAKURA = (242, 166, 184)
SAKURA_DEEP = (226, 122, 150)
MOONLIGHT = (255, 244, 224)
MOON_GOLD = (248, 222, 172)
CREAM = (255, 246, 238)
MUTED = (198, 180, 196)
FAINT = (130, 118, 148)

RIDGE_FAR = (74, 62, 112)
RIDGE_MID = (48, 40, 82)
RIDGE_NEAR = (28, 23, 52)
GROUND = (18, 15, 36)


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    face = ImageFont.truetype(str(FONT_PATH), size)
    if bold:
        for name in ("Bold", "SemiBold", "Medium"):
            try:
                face.set_variation_by_name(name)
                break
            except Exception:
                continue
    return face


def track(draw: ImageDraw.ImageDraw, xy: tuple[float, float], text: str,
          face: ImageFont.FreeTypeFont, fill, spacing: float = 0.0) -> float:
    """Zeichnet Text mit zusätzlichem Buchstabenabstand, gibt die Breite zurück."""
    x, y = xy
    for char in text:
        draw.text((x, y), char, font=face, fill=fill)
        x += face.getlength(char) + spacing
    return x - xy[0]


def tracked_width(text: str, face: ImageFont.FreeTypeFont, spacing: float) -> float:
    width = sum(face.getlength(char) for char in text)
    return width + spacing * max(0, len(text) - 1)


def lerp(a: int, b: int, t: float) -> int:
    return int(round(a + (b - a) * t))


def mix(c1, c2, t: float):
    return tuple(lerp(c1[i], c2[i], t) for i in range(len(c1)))


def vertical_gradient(size, stops: list[tuple[float, tuple]]) -> Image.Image:
    """Himmel aus Farbstopps (Position 0..1, Farbe); weich interpoliert."""
    w, h = size
    img = Image.new("RGB", (1, h))
    for y in range(h):
        t = y / max(1, h - 1)
        color = stops[0][1]
        for index in range(len(stops) - 1):
            here, here_color = stops[index]
            there, there_color = stops[index + 1]
            if here <= t <= there:
                span = max(1e-6, there - here)
                color = mix(here_color, there_color, (t - here) / span)
                break
            if t > there:
                color = there_color
        img.putpixel((0, y), color)
    return img.resize((w, h))


def glow(size, center, radius, color, power: float = 2.2) -> Image.Image:
    """Weicher Lichtschein als Alpha-Ebene – die Grundlage der Anime-Stimmung."""
    w, h = size
    layer = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(layer)
    steps = 26
    for step in range(steps, 0, -1):
        r = radius * step / steps
        t = 1.0 - (step / steps)
        alpha = int(255 * (t ** power) * 0.5)
        d.ellipse([center[0] - r, center[1] - r, center[0] + r, center[1] + r], fill=alpha)
    layer = layer.filter(ImageFilter.GaussianBlur(radius / 6))
    solid = Image.new("RGBA", (w, h), (*color, 0))
    solid.putalpha(layer)
    return solid


def stars(size, horizon_y: float, count: int, seed: int) -> Image.Image:
    w, h = size
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    rng = random.Random(seed)
    for _ in range(count):
        x = rng.uniform(0, w)
        y = rng.uniform(0, horizon_y * 0.92)
        depth = y / max(1.0, horizon_y)          # oben hell, unten fadend
        size_px = rng.uniform(0.4, 1.9) * (1.0 - depth * 0.4)
        alpha = int(rng.randint(90, 235) * (1.0 - depth * 0.55))
        tint = rng.choice([(255, 255, 255), MOONLIGHT, (206, 218, 255), SAKURA])
        d.ellipse([x - size_px, y - size_px, x + size_px, y + size_px],
                  fill=(*tint, alpha))
        if size_px > 1.5 and rng.random() < 0.18:
            # Spiralnebel-Glühen: zwei kurze Strahlen wie im Anime-Himmelsbild
            reach = size_px * rng.uniform(3.0, 6.5)
            d.line([(x - reach, y), (x + reach, y)], fill=(*tint, alpha // 3), width=1)
            d.line([(x, y - reach), (x, y + reach)], fill=(*tint, alpha // 3), width=1)
    return layer.filter(ImageFilter.GaussianBlur(0.4))


def clouds(size, horizon_y: float, seed: int, lit=(255, 232, 228)) -> Image.Image:
    """Lange weiche Wolkenbänder, von unten warm beschienen, oben violett."""
    w, h = size
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    rng = random.Random(seed + 7)
    for _ in range(15):
        y = rng.uniform(horizon_y * 0.30, horizon_y * 0.98)
        band_h = rng.uniform(h * 0.010, h * 0.036)
        x = rng.uniform(-w * 0.15, w * 0.95)
        length = rng.uniform(w * 0.18, w * 0.62)
        near = y > horizon_y * 0.66
        color = mix(lit, DUSK, 0.55 if not near else 0.15)
        alpha = rng.randint(16, 34) + (14 if near else 0)
        for _ in range(9):
            px = x + rng.uniform(0, length)
            py = y + rng.uniform(-band_h, band_h) * 0.5
            rx = rng.uniform(length * 0.12, length * 0.34)
            ry = band_h * rng.uniform(0.5, 1.1)
            d.ellipse([px - rx, py - ry, px + rx, py + ry], fill=(*color, alpha))
    return layer.filter(ImageFilter.GaussianBlur(max(2.0, h * 0.006)))


def ridge(size, base_y: float, amp: float, seed: int, color, roughness: float) -> Image.Image:
    """Bergkamm als Silhouette: überlagerte Sinuszüge, vorn kantiger."""
    w, h = size
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    rng = random.Random(seed)
    phase = [rng.uniform(0, math.tau) for _ in range(4)]
    freq = [rng.uniform(0.6, 1.5) * (2 + k * 3.2) for k in range(4)]
    points = []
    for x in range(0, w + 1, 3):
        t = x / max(1, w - 1)
        y = base_y
        for k in range(4):
            weight = amp * (roughness ** k) / (k + 1.4)
            y -= math.sin(t * math.tau * freq[k] + phase[k]) * weight
        points.append((x, y))
    d.polygon(points + [(w, h), (0, h)], fill=(*color, 255))
    return layer


def mist(size, y: float, height: float, color, alpha: int) -> Image.Image:
    w, h = size
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    for step in range(24):
        t = step / 23
        band = height * (0.35 + t * 0.9)
        d.rectangle([0, y - band / 2, w, y + band / 2],
                    fill=(*color, int(alpha * (1 - t) ** 1.6)))
    return layer.filter(ImageFilter.GaussianBlur(height / 2.2))


def petal(draw: ImageDraw.ImageDraw, cx: float, cy: float, size: float,
          angle: float, color, alpha: int) -> None:
    """Ein Kirschblütenblatt: weich gespitzt, leicht gekerbt."""
    pts = []
    steps = 26
    for step in range(steps + 1):
        t = step / steps
        # Kirschblatt-Form: breite Runde, zur Stielseite hin eingeschnürt
        r = size * (0.52 + 0.48 * math.sin(math.pi * t ** 0.85))
        if t < 0.18:
            r *= 0.45 + t * 2.6
        a = t * math.tau
        x = math.cos(a) * r
        y = math.sin(a) * r * 1.18 - size * 0.1
        rot = angle
        pts.append((cx + x * math.cos(rot) - y * math.sin(rot),
                    cy + x * math.sin(rot) + y * math.cos(rot)))
    draw.polygon(pts, fill=(*color, alpha))


def petals(size, seed: int, count: int, blur: float) -> Image.Image:
    """Treibende Blütenblätter in zwei Schärfe-Ebenen – das eigentliche Motiv."""
    w, h = size
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    rng = random.Random(seed + 21)
    for _ in range(count):
        depth = rng.random() ** 1.6              # mehr ferne als nahe Blätter
        x = rng.uniform(-0.04 * w, 1.04 * w)
        y = rng.uniform(h * 0.08, h * 0.99)
        s = (h * 0.004) + depth * (h * 0.010)
        alpha = int(80 + depth * 150)
        color = mix(SAKURA, SAKURA_DEEP, rng.random() * 0.6)
        petal(d, x, y, s, rng.uniform(0, math.tau), color, alpha)
    return layer.filter(ImageFilter.GaussianBlur(blur))


def torii(size, base: tuple[float, float], scale: float, color=(38, 22, 40)) -> Image.Image:
    """Torii-Silhouette: zwei Säulen, zwei Balken, Ausleger mit Schwung."""
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    x, y = base
    h = scale
    w = h * 1.16
    col_w = h * 0.075
    left = x - w / 2
    right = x + w / 2
    # Säulen, leicht nach innen geneigt
    d.polygon([(left + col_w * 0.2, y), (left + col_w * 1.2, y),
               (left + col_w * 1.05, y - h * 0.78), (left + col_w * 0.42, y - h * 0.78)],
              fill=(*color, 255))
    d.polygon([(right - col_w * 1.2, y), (right - col_w * 0.2, y),
               (right - col_w * 0.42, y - h * 0.78), (right - col_w * 1.05, y - h * 0.78)],
              fill=(*color, 255))
    top = y - h * 0.78
    # Nuki (unterer Balken) und Kamoi (oberer Balken mit Schwung)
    d.rectangle([left - w * 0.04, top + h * 0.10, right + w * 0.04, top + h * 0.165],
                fill=(*color, 255))
    d.polygon([(left - w * 0.16, top), (right + w * 0.16, top),
               (right + w * 0.13, top - h * 0.045), (left - w * 0.13, top - h * 0.045)],
              fill=(*color, 255))
    d.polygon([(left - w * 0.20, top - h * 0.045), (right + w * 0.20, top - h * 0.045),
               (right + w * 0.17, top - h * 0.085), (left - w * 0.17, top - h * 0.085)],
              fill=(*color, 255))
    # Mittelstrebe
    d.rectangle([x - w * 0.02, top + h * 0.165, x + w * 0.02, top + h * 0.30],
                 fill=(*color, 255))
    return layer


def branch(size, origin: tuple[float, float], scale: float, seed: int) -> Image.Image:
    """Kirschzweig oben links mit Blütentrauben – klassischer Bildrand."""
    w, h = size
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    rng = random.Random(seed + 91)
    x0, y0 = origin

    def curve(p0, p1, p2, steps=24):
        return [( (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t ** 2 * p2[0],
                   (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t ** 2 * p2[1])
                for t in [k / steps for k in range(steps + 1)]]

    main_end = (x0 + scale * 0.52, y0 + scale * 0.30)
    pts = curve((x0, y0), (x0 + scale * 0.22, y0 + scale * 0.02), main_end)
    for i in range(len(pts) - 1):
        taper = max(1, int(scale * 0.020 * (1 - i / len(pts))))
        d.line([pts[i], pts[i + 1]], fill=(30, 20, 34, 215), width=taper, joint="curve")
    for _ in range(11):
        t = rng.uniform(0.2, 1.0)
        bx, by = pts[min(len(pts) - 1, int(t * (len(pts) - 1)))]
        reach = scale * rng.uniform(0.05, 0.13)
        ang = rng.uniform(math.pi * 0.15, math.pi * 0.72)
        tip = (bx + math.cos(ang) * reach, by + math.sin(ang) * reach)
        twig = curve((bx, by), ((bx + tip[0]) / 2, (by + tip[1]) / 2 - reach * 0.25), tip, 10)
        for i in range(len(twig) - 1):
            d.line([twig[i], twig[i + 1]], fill=(34, 24, 40, 190),
                   width=max(1, int(scale * 0.007)), joint="curve")
        for _ in range(rng.randint(4, 7)):
            px = tip[0] + rng.uniform(-reach * 0.35, reach * 0.35)
            py = tip[1] + rng.uniform(-reach * 0.3, reach * 0.3)
            r = scale * rng.uniform(0.006, 0.012)
            color = mix(SAKURA, (255, 232, 238), rng.random() * 0.7)
            for k in range(5):
                a = k * math.tau / 5 + rng.uniform(-0.25, 0.25)
                d.ellipse([px + math.cos(a) * r - r * 0.75, py + math.sin(a) * r - r * 0.75,
                           px + math.cos(a) * r + r * 0.75, py + math.sin(a) * r + r * 0.75],
                          fill=(*color, rng.randint(120, 200)))
            d.ellipse([px - r * 0.28, py - r * 0.28, px + r * 0.28, py + r * 0.28],
                      fill=(*mix(SAKURA_DEEP, (255, 255, 255), 0.35), 215))
    return layer


def wordmark(img: Image.Image, scale: float, align: str = "left") -> None:
    """Wortmarke: zurückhaltend, mit Lichtkante statt Kasten."""
    d = ImageDraw.Draw(img, "RGBA")
    w, h = img.size
    margin = int(w * 0.055)
    label = font(max(11, int(19 * scale)), bold=True)
    small = font(max(9, int(13 * scale)))
    text = "PLAYFORGE"
    if align == "center":
        x = (w - label.getlength(text)) / 2
    else:
        x = margin
    y = int(h * 0.855)
    d.text((x, y), text, font=label, fill=(*CREAM, 235))
    sub = "YOZAKURA · ARCH LINUX · GAMING"
    if align == "center":
        sx = (w - tracked_width(sub, small, 1.6 * scale)) / 2
    else:
        sx = x
    d.text((sx, y + int(26 * scale)), "// ", font=small, fill=(*SAKURA, 220))
    track(d, (sx + small.getlength("// "), y + int(26 * scale)), sub, small,
          (*MUTED, 205), 1.6 * scale)


def wallpaper(w: int, h: int, hero: bool = True, mark: bool = True) -> Image.Image:
    """Das Hauptmotiv: Nacht über den Schichtbergen, Mond, treibende Blüten."""
    horizon = h * 0.70
    img = vertical_gradient((w, h), [
        (0.0, NIGHT_TOP),
        (0.34, NIGHT_MID),
        (0.58, DUSK),
        (0.70, HORIZON_ROSE),
        (0.74, HORIZON_WARM),
        (1.0, GROUND),
    ]).convert("RGBA")

    moon = (w * 0.72, h * 0.26)
    moon_r = h * 0.115
    img.alpha_composite(glow(img.size, moon, moon_r * 6.0, (255, 226, 210), 2.6))
    img.alpha_composite(glow(img.size, moon, moon_r * 2.4, MOON_GOLD, 1.8))
    d = ImageDraw.Draw(img, "RGBA")
    d.ellipse([moon[0] - moon_r, moon[1] - moon_r, moon[0] + moon_r, moon[1] + moon_r],
              fill=(*MOONLIGHT, 255))
    # Kratzer: kaum mehr als angedeutet, damit der Mond kein Lochmuster hat
    for (dx, dy, rr, a) in ((-0.28, -0.16, 0.20, 6), (0.22, 0.24, 0.14, 5),
                            (0.10, -0.34, 0.10, 4)):
        d.ellipse([moon[0] + dx * moon_r - rr * moon_r, moon[1] + dy * moon_r - rr * moon_r,
                   moon[0] + dx * moon_r + rr * moon_r, moon[1] + dy * moon_r + rr * moon_r],
                  fill=(*mix(MOONLIGHT, (198, 176, 196), 0.35), a))
    # Warmer Saum an der Unterseite: der Mond steigt aus der Dämmerung auf
    d.arc([moon[0] - moon_r, moon[1] - moon_r, moon[0] + moon_r, moon[1] + moon_r],
          start=20, end=160, fill=(*HORIZON_WARM, 70), width=max(2, int(moon_r * 0.06)))

    img.alpha_composite(stars(img.size, horizon, int(w * h / 9000), SEED))
    img.alpha_composite(clouds(img.size, horizon, SEED))
    img.alpha_composite(mist(img.size, horizon * 0.99, h * 0.05, (255, 214, 210), 26))

    img.alpha_composite(ridge(img.size, horizon - h * 0.10, h * 0.10, SEED + 1,
                              RIDGE_FAR, 0.55))
    img.alpha_composite(mist(img.size, horizon - h * 0.055, h * 0.045, (250, 220, 226), 30))
    img.alpha_composite(ridge(img.size, horizon - h * 0.035, h * 0.085, SEED + 2,
                              RIDGE_MID, 0.62))
    img.alpha_composite(mist(img.size, horizon + h * 0.005, h * 0.040, (244, 208, 216), 34))
    img.alpha_composite(ridge(img.size, horizon + h * 0.035, h * 0.062, SEED + 3,
                              RIDGE_NEAR, 0.70))

    # Wasser unter der Horizontlinie: Mondstraße und sanfte Wellen
    water = Image.new("RGBA", img.size, (0, 0, 0, 0))
    wd = ImageDraw.Draw(water, "RGBA")
    wd.rectangle([0, horizon + h * 0.02, w, h], fill=(*mix(NIGHT_MID, NIGHT_TOP, 0.35), 150))
    streak = w * 0.030
    glow_color = mix(MOON_GOLD, HORIZON_WARM, 0.4)
    for step in range(120):
        t = step / 119
        y = horizon + h * 0.02 + t * (h - horizon)
        alpha = int(74 * (1 - t) ** 1.9)
        wob = math.sin(t * 30) * streak * 0.5 * t
        half = streak * (1.0 + t * 1.8)
        wd.line([(moon[0] - half + wob, y), (moon[0] + half + wob, y)],
                fill=(*glow_color, alpha), width=max(1, int(h * 0.0018)))
    for _ in range(150):
        rng = random.Random(SEED + _)
        y = rng.uniform(horizon + h * 0.03, h * 0.99)
        x = rng.uniform(0, w)
        ln = rng.uniform(w * 0.005, w * 0.05)
        wd.line([(x, y), (x + ln, y)], fill=(*SAKURA, int(26 * (1 - y / h))), width=1)
    img.alpha_composite(water.filter(ImageFilter.GaussianBlur(max(1.0, h * 0.0022))))

    # Uferbank im Vordergrund: gibt dem Bild eine schwarze Kante und Tiefe
    img.alpha_composite(ridge(img.size, h * 1.045, h * 0.055, SEED + 4,
                              (13, 11, 27), 0.5))

    img.alpha_composite(torii(img.size, (w * 0.20, horizon + h * 0.012), h * 0.20,
                              color=(26, 18, 38)))
    img.alpha_composite(petals(img.size, SEED, int(w * h / 52000), max(1.0, h * 0.0020)))
    img.alpha_composite(branch(img.size, (-w * 0.02, h * 0.01), h * 1.0, SEED))
    img.alpha_composite(petals(img.size, SEED + 5, int(w * h / 150000), 0.0))

    # Lichtstimmung: oben kalt, unten warm; dazu eine sanfte Vignette
    shade = Image.new("RGBA", img.size, (0, 0, 0, 0))
    sd = ImageDraw.Draw(shade, "RGBA")
    for y in range(h):
        t = y / max(1, h - 1)
        if t < 0.5:
            sd.line([(0, y), (w, y)], fill=(20, 16, 48, int(46 * (1 - t * 2))))
    vig = Image.new("L", img.size, 0)
    vd = ImageDraw.Draw(vig)
    vd.ellipse([-w * 0.25, -h * 0.35, w * 1.25, h * 1.35], fill=255)
    vig = vig.filter(ImageFilter.GaussianBlur(min(w, h) / 5))
    black = Image.new("RGBA", img.size, (8, 6, 22, 255))
    img.paste(black, (0, 0), Image.eval(vig, lambda v: 255 - v))
    img.alpha_composite(shade)

    if mark:
        wordmark(img, h / 1080, "left" if hero else "center")
    return img.convert("RGB")


def boot_frame(w: int, h: int, glow_frame: bool, compact: bool = False) -> Image.Image:
    """Boot-Hintergrund: dieselbe Szene, weiter weg, mit freier Mitte."""
    img = wallpaper(w, h, hero=False, mark=False).convert("RGBA")
    scale = h / 1080

    # Mondlicht über der Mitte: die Wortmarke sitzt im Licht, nicht auf Nacht
    cx, cy = w / 2, h * (0.40 if compact else 0.36)
    img.alpha_composite(glow(img.size, (cx, cy), min(w, h) * 0.30, (255, 220, 214), 2.4))
    veil = Image.new("RGBA", img.size, (10, 8, 26, 110))
    img.alpha_composite(veil)
    d = ImageDraw.Draw(img, "RGBA")

    mark = font(int(h * (0.098 if compact else 0.062)), bold=True)
    text = "PLAYFORGE"
    mark_w = d.textlength(text, font=mark)
    d.text(((w - mark_w) / 2, cy - mark.size * 0.55), text, font=mark, fill=(*CREAM, 255))

    small = font(max(8, int(h * (0.024 if compact else 0.0139))))
    sub = "YOZAKURA   ·   ARCH LINUX   ·   GAMING"
    sub_w = tracked_width(sub, small, 1.4 * scale)
    track(d, ((w - sub_w) / 2, cy + mark.size * 0.62), sub, small, (*MUTED, 235), 1.4 * scale)

    bar_y = int(h * 0.86)
    line_w = int(w * 0.34)
    d.line([((w - line_w) / 2, bar_y), ((w + line_w) / 2, bar_y)],
           fill=(*mix(SAKURA, CREAM, 0.4), 130), width=max(1, int(2 * scale)))

    if glow_frame:
        # Weicher Rahmen aus Blütenlicht statt Eckmarken
        pad = int(w * 0.035)
        d.rounded_rectangle([pad, int(h * 0.16), w - pad, int(h * 0.84)],
                            radius=int(min(w, h) * 0.03),
                            outline=(*SAKURA, 120), width=max(2, int(3 * scale)))
        cursor = int(20 * scale)
        cx2 = int((w - cursor) / 2)
        cy2 = bar_y + int(30 * scale)
        d.ellipse([cx2, cy2, cx2 + cursor, cy2 + cursor], fill=(*SAKURA, 235))

    return img.convert("RGB")


def logo(size: int = 512) -> Image.Image:
    """Bildmarke: Mondaufgang über zwei Bergzügen, eingefasst in ein rundes Emblem."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img, "RGBA")
    pad = size * 0.05
    d.rounded_rectangle([pad, pad, size - pad, size - pad], radius=size * 0.22,
                        fill=(*mix(NIGHT_TOP, NIGHT_MID, 0.35), 255))
    ring = size * 0.012

    moon = size * 0.30
    cx, cy = size * 0.5, size * 0.40
    d.ellipse([cx - moon, cy - moon, cx + moon, cy + moon], fill=(*MOONLIGHT, 255))
    # Abschattung: links oben aus dem Kreis genommen → Sichel-Look
    shade = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    sd = ImageDraw.Draw(shade)
    off = moon * 0.42
    sd.ellipse([cx - moon + off, cy - moon - off * 0.5, cx + moon + off, cy + moon - off * 0.5],
               fill=(*mix(NIGHT_TOP, NIGHT_MID, 0.35), 255))
    img.alpha_composite(shade)

    # Zwei Bergzüge vor dem Mond: klare Dreiecksgipfel wie im Anime-Schnitt
    def peaks(base: float, amp: float, xs: list[float]) -> list[tuple[float, float]]:
        pts = [(0.0, base)]
        for gx in xs:
            pts.append((gx, base - amp))
            pts.append((gx + size * 0.06, base - amp * 0.35))
        pts.append((size, base))
        pts.append((size, size))
        pts.append((0.0, size))
        return pts

    d.polygon(peaks(size * 0.78, size * 0.20, [size * 0.16, size * 0.46, size * 0.74]),
              fill=(*RIDGE_MID, 255))
    d.polygon(peaks(size * 0.88, size * 0.15, [size * 0.06, size * 0.30, size * 0.60, size * 0.86]),
              fill=(*RIDGE_NEAR, 255))

    # Drei Blütenblätter als Signatur unten rechts
    for (px, py, s, a) in ((0.72, 0.30, 0.042, 0.5), (0.80, 0.40, 0.032, 1.9),
                           (0.66, 0.22, 0.024, 3.4)):
        petal(d, size * px, size * py, size * s, a, SAKURA, 235)

    # Ring zuletzt: Berge und Blätter dürfen die Kante nicht überdecken
    d.rounded_rectangle([pad, pad, size - pad, size - pad], radius=size * 0.22,
                        outline=(*SAKURA, 215), width=max(2, int(ring)))

    # Alles auf die abgerundete Plakette schneiden – Berge dürfen nicht auslaufen
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle([pad, pad, size - pad, size - pad],
                                          radius=size * 0.22, fill=255)
    img.putalpha(ImageChops.multiply(img.split()[3], mask))
    return img


def plasma_preview(w: int, h: int) -> Image.Image:
    """Vorschau des globalen Designs: Wallpaper, Fensterleiste, Dock, Uhr."""
    img = wallpaper(w, h, hero=False, mark=False).convert("RGBA")
    d = ImageDraw.Draw(img, "RGBA")
    scale = h / 1080

    def px(value: float) -> int:
        return int(value * scale)

    # Fenster
    left, top, right, bottom = px(250), px(190), px(1670), px(880)
    radius = px(14)
    d.rounded_rectangle([left + px(6), top + px(10), right + px(6), bottom + px(10)],
                        radius=radius, fill=(8, 6, 20, 130))
    d.rounded_rectangle([left, top, right, bottom], radius=radius,
                        fill=(24, 19, 44, 240), outline=(*SAKURA, 90), width=px(1))
    d.rounded_rectangle([left, top, right, top + px(46)], radius=radius,
                        fill=(34, 27, 60, 250))
    d.rectangle([left, top + px(34), right, top + px(46)], fill=(34, 27, 60, 250))
    d.text((left + px(18), top + px(14)), "Playforge Control Center",
           font=font(px(17)), fill=(*CREAM, 240))
    for index, color in enumerate((SAKURA, (240, 208, 150), (150, 214, 176))):
        bx = right - px(30) - index * px(26)
        d.ellipse([bx, top + px(17), bx + px(13), top + px(30)], fill=(*color, 220))

    # Seitenleiste
    rail = px(300)
    d.rectangle([left + 1, top + px(46), left + rail, bottom - radius], fill=(20, 16, 38, 250))
    d.line([(left + rail, top + px(46)), (left + rail, bottom)], fill=(SAKURA[0], SAKURA[1], SAKURA[2], 40), width=px(1))
    rows = [("Übersicht", True), ("Leistung", False), ("Gaming", False),
            ("Grafik", False), ("Dienste", False)]
    y = top + px(70)
    for label, active in rows:
        if active:
            d.rounded_rectangle([left + px(12), y, left + rail - px(12), y + px(36)],
                                radius=px(10), fill=(*SAKURA, 60), outline=(*SAKURA, 150))
        d.text((left + px(26), y + px(9)), label, font=font(px(16)),
               fill=(*CREAM, 245) if active else (*MUTED, 235))
        y += px(44)

    # Inhalt
    cx = left + rail + px(30)
    cy = top + px(76)
    d.text((cx, cy), "Systemlage", font=font(px(34), bold=True), fill=(*CREAM, 250))
    cy += px(52)
    d.text((cx, cy), "Playforge 2026.11 · Wayland · KDE Plasma", font=font(px(14)),
           fill=(*MUTED, 235))
    cy += px(40)
    cards = [("Prozessor", "4.1 GHz", "52 °C · schedutil"),
             ("Speicher", "11.2 GB", "von 31.9 GB"),
             ("Grafik", "RX 7800 XT", "RADV · Mesa 26.1"),
             ("Profil", "Balanced", "Preset aktiv")]
    card_w = (right - px(24) - cx - px(3 * 14)) / 4
    for index, (label, value, note) in enumerate(cards):
        x0 = cx + index * (card_w + px(14))
        x1 = x0 + card_w
        d.rounded_rectangle([x0, cy, x1, cy + px(104)], radius=px(12),
                            fill=(30, 24, 54, 235), outline=(*SAKURA, 40))
        d.text((x0 + px(14), cy + px(12)), label, font=font(px(13)), fill=(*MUTED, 235))
        d.text((x0 + px(14), cy + px(38)), value, font=font(px(23), bold=True),
               fill=(*CREAM, 250))
        d.text((x0 + px(14), cy + px(74)), note, font=font(px(12)), fill=(*FAINT, 235))
    cy += px(130)
    frac = 0.42
    d.rounded_rectangle([cx, cy, right - px(24), cy + px(10)], radius=px(5),
                        fill=(46, 38, 74, 255))
    d.rounded_rectangle([cx, cy, cx + (right - px(24) - cx) * frac, cy + px(10)],
                        radius=px(5), fill=(*SAKURA, 235))

    # Dock unten
    dock_h = px(64)
    d.rectangle([0, h - dock_h, w, h], fill=(14, 11, 30, 210))
    d.line([(0, h - dock_h), (w, h - dock_h)], fill=(*SAKURA, 70), width=px(1))
    for index in range(5):
        x0 = px(60) + index * px(58)
        d.rounded_rectangle([x0, h - dock_h + px(14), x0 + px(36), h - px(14)],
                            radius=px(9),
                            fill=(*mix(SAKURA, NIGHT_MID, 0.35 + index * 0.12), 220))
    d.text((w - px(150), h - dock_h + px(18)), "23:41", font=font(px(17)),
           fill=(*CREAM, 240))
    return img.convert("RGB")


def splash_preview(w: int, h: int) -> Image.Image:
    """Splash: Emblem, Wortmarke, weicher Fortschrittsbalken."""
    img = Image.new("RGB", (w, h), mix(NIGHT_TOP, NIGHT_MID, 0.25))
    img = img.convert("RGBA")
    cx, cy = w / 2, h * 0.34
    img.alpha_composite(glow(img.size, (cx, cy), min(w, h) * 0.34, (255, 214, 208), 2.5))
    d = ImageDraw.Draw(img, "RGBA")
    scale = h / 1080

    emblem = Image.open(ROOT / "overlay/usr/share/pixmaps/playforge-logo.png") \
        if (ROOT / "overlay/usr/share/pixmaps/playforge-logo.png").exists() else None
    side = int(h * 0.19)
    if emblem is not None:
        emblem = emblem.convert("RGBA").resize((side, side), Image.LANCZOS)
        img.alpha_composite(emblem, (int(cx - side / 2), int(cy - side / 2)))

    mark = font(int(h * 0.052), bold=True)
    text = "PLAYFORGE"
    mark_w = d.textlength(text, font=mark)
    d.text(((w - mark_w) / 2, cy + side * 0.72), text, font=mark, fill=(*CREAM, 250))

    small = font(int(13 * scale))
    sub = "YOZAKURA   ·   ARCH LINUX   ·   GAMING"
    sub_w = tracked_width(sub, small, 1.2 * scale)
    track(d, ((w - sub_w) / 2, cy + side * 0.72 + h * 0.078), sub, small, (*MUTED, 235),
          1.2 * scale)

    # Fortschritt als weicher Balken mit Lichtkante
    total_w = int(w * 0.30)
    x = (w - total_w) / 2
    y = int(h * 0.78)
    bar_h = max(6, int(7 * scale))
    d.rounded_rectangle([x, y, x + total_w, y + bar_h], radius=bar_h // 2,
                        fill=(60, 50, 92, 255))
    lit = total_w * 0.42
    d.rounded_rectangle([x, y, x + lit, y + bar_h], radius=bar_h // 2, fill=(*SAKURA, 245))
    d.ellipse([x + lit - bar_h, y - bar_h * 0.4, x + lit + bar_h, y + bar_h * 1.4],
              fill=(*MOONLIGHT, 200))
    return img.convert("RGB")


def main() -> None:
    sizes = [(1920, 1080), (2560, 1440), (3840, 2160)]
    for w, h in sizes:
        target = ROOT / "overlay/usr/share/wallpapers/Playforge/contents/images" / f"{w}x{h}.png"
        wallpaper(w, h).save(target, optimize=True)
        print(target.relative_to(ROOT))

    preview_dir = ROOT / "overlay/usr/share/plasma/look-and-feel/org.playforge.desktop/contents/previews"
    plasma_preview(1920, 1080).save(preview_dir / "preview.png")
    plasma_preview(1920, 1080).save(preview_dir / "fullscreenpreview.jpg", quality=90)
    logo(512).save(ROOT / "overlay/usr/share/pixmaps/playforge-logo.png", optimize=True)
    splash_preview(1920, 1080).save(preview_dir / "splash.png")
    print("previews + logo")

    plymouth = ROOT / "overlay/usr/share/plymouth/themes/playforge"
    boot_frame(1920, 1080, glow_frame=False).save(plymouth / "background.png", optimize=True)
    boot_frame(1920, 1080, glow_frame=True).save(plymouth / "background-glow.png", optimize=True)
    print("plymouth")

    # syslinux zeigt das Bild bei 640x480
    boot_frame(640, 480, glow_frame=False, compact=True).save(
        ROOT / "overlay/usr/local/share/playforge/branding/syslinux-splash.png", optimize=True)
    print("syslinux")


if __name__ == "__main__":
    main()
