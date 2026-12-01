"""
Готовит скриншоты для README: прозрачные снимки виджета кладутся на «обои» (градиент Material You
с мягкими пятнами света), чтобы было видно стекло и прозрачность. Непрозрачные окна (настройки,
календарь) получают скруглённые углы и тень.

Использование: python scripts/compose-shots.py <папка со снимками debug-capture> <docs>
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

SRC = Path(sys.argv[1])
DST = Path(sys.argv[2])
DST.mkdir(parents=True, exist_ok=True)

DARK = [(20, 26, 51), (59, 35, 80), (15, 59, 58)]
LIGHT = [(207, 227, 255), (246, 214, 236), (212, 242, 228)]


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def wallpaper(w: int, h: int, light: bool) -> Image.Image:
    c0, c1, c2 = LIGHT if light else DARK
    # Диагональный градиент на маленьком холсте + растяжение — быстро и без полос
    sw, sh = 64, max(2, int(64 * h / max(w, 1)))
    small = Image.new('RGB', (sw, sh))
    px = small.load()
    for y in range(sh):
        for x in range(sw):
            t = (x / sw + y / sh) / 2
            px[x, y] = lerp(c0, c1, t * 2) if t < 0.5 else lerp(c1, c2, (t - 0.5) * 2)
    bg = small.resize((w, h), Image.BICUBIC).convert('RGBA')
    # Мягкие световые пятна
    glow = Image.new('RGBA', (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(glow)
    spots = [(0.18, 0.2, (92, 107, 192)), (0.85, 0.75, (0, 137, 123)), (0.7, 0.15, (233, 30, 99))]
    for fx, fy, col in spots:
        r = int(max(w, h) * 0.35)
        cx, cy = int(w * fx), int(h * fy)
        d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=col + ((70,) if not light else (50,)))
    glow = glow.filter(ImageFilter.GaussianBlur(max(w, h) * 0.12))
    return Image.alpha_composite(bg, glow)


def rounded(im: Image.Image, radius: int) -> Image.Image:
    mask = Image.new('L', im.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, im.size[0] - 1, im.size[1] - 1], radius, fill=255)
    out = im.convert('RGBA')
    out.putalpha(mask)
    return out


def shadow(size, radius, blur=18, alpha=110):
    sh = Image.new('RGBA', size, (0, 0, 0, 0))
    ImageDraw.Draw(sh).rounded_rectangle([0, 0, size[0] - 1, size[1] - 1], radius, fill=(0, 0, 0, alpha))
    return sh.filter(ImageFilter.GaussianBlur(blur))


def compose(name: str, out: str, light=False, pad=36, opaque=False):
    src = SRC / name
    if not src.exists():
        print('skip', name)
        return
    im = Image.open(src).convert('RGBA')
    w, h = im.size
    W, H = w + pad * 2, h + pad * 2
    bg = wallpaper(W, H, light)
    if opaque:
        im = rounded(im, 18)
        sh = shadow((w, h), 18)
        bg.alpha_composite(sh, (pad, pad + 8))
    bg.alpha_composite(im, (pad, pad))
    # Скругляем и саму картинку — аккуратнее смотрится в README
    final = rounded(bg, 22)
    final.save(DST / out, optimize=True)
    print('saved', out, final.size)


# Прозрачные окна виджета — на обои
for n in [
    'mode1-pill.png', 'mode2-agenda.png', 'mode3-month.png', 'mode3-month-side.png', 'mode3-month-tabs.png',
    'mode4-split.png', 'combined-split.png', 'combined-agenda.png', 'pill-rich.png', 'flyout.png', 'notification.png',
    'pomo-hub-split.png', 'pomo-hub-agenda.png', 'pomo-pill-badge.png', 'pomo-window-card.png', 'pomo-window-pill.png',
    'mode5-cards.png', 'mode5-cards-agenda.png', 'pomo-cards.png'
]:
    compose(n, n, pad=24 if 'pill' in n or 'window' in n or 'notification' in n else 36)
compose('mode4-split-light.png', 'mode4-split-light.png', light=True)
# Карточка «Доступно обновление» (снимок notification.png из прогона с WCW_FAKE_VERSION, положенный как update-notice.png)
compose('update-notice.png', 'update-notice.png', pad=24)
# Непрозрачные окна — со скруглением и тенью
for n, out in [('calendar.png', 'calendar.png'), ('task-editor.png', 'task-editor.png'), ('quick-add.png', 'quick-add.png'), ('settings-6.png', 'settings-calendar.png'),
               ('settings-8.png', 'settings-pomodoro.png'), ('settings-8-stats.png', 'settings-stats.png'), ('settings-5.png', 'settings-badge.png'),
               ('settings-2.png', 'settings-theme.png'), ('settings-home.png', 'settings-home.png'), ('settings-9.png', 'settings-look.png'),
               ('settings-6-yandex.png', 'settings-calendar-connect.png'), ('settings-home-styles.png', 'settings-clock-styles.png'),
               ('settings-4.png', 'settings-system.png')]:
    compose(n, out, opaque=True)


def free_cards(out: str = 'mode6-free.png', gap: int = 28, pad: int = 40):
    """Режим «Отдельные карточки»: четыре окна карточек, расставленные на одних «обоях» вразброс."""
    names = ['free-clocks.png', 'free-calendar.png', 'free-pomodoro.png', 'free-checklist.png']
    ims = {n: Image.open(SRC / n).convert('RGBA') for n in names if (SRC / n).exists()}
    if len(ims) < 2:
        print('skip', out)
        return
    clocks, cal, pomo, check = (ims.get(n) for n in names)
    # Слева часы во всю высоту, правее календарь, в третьей колонке Pomodoro и под ним чек-лист — со сдвигами по вертикали
    cols = [[(clocks, 0)], [(cal, 60)], [(pomo, 20), (check, 0)]]
    x, places, height = pad, [], 0
    for col in cols:
        col = [(im, dy) for im, dy in col if im is not None]
        if not col:
            continue
        y = pad
        for im, dy in col:
            y += dy
            places.append((im, x, y))
            y += im.size[1] + gap
        height = max(height, y - gap)
        x += max(im.size[0] for im, _ in col) + gap
    bg = wallpaper(x - gap + pad, height + pad, False)
    for im, px, py in places:
        bg.alpha_composite(im, (px, py))
    final = rounded(bg, 22)
    final.save(DST / out, optimize=True)
    print('saved', out, final.size)


free_cards()
