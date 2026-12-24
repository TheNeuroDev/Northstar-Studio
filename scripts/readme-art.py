"""Draws the README's pictures (docs/assets/readme/*.svg + social-preview.png) from the app's own look.

Colors, fonts and the star come from the page itself (desktop/web/rail.css, fonts.css, the top-bar mark in index.html),
so after a redesign: change TOKENS below, then run
    python scripts/readme-art.py            (needs: pip install fonttools brotli cairosvg)
Text is drawn as outlines: GitHub shows SVGs as images, and an image can't load web fonts.
Animations are CSS inside each SVG and stop for anyone who turns motion off (prefers-reduced-motion).
"""
import base64, io, math, os, random, re
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.varLib import instancer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, 'docs', 'assets', 'readme')

# ---- the app's look (desktop/web/rail.css :root) ----
TOKENS = dict(bg='#07070a', panel='#0f0f15', panel2='#14141c', text='#f4f1ec', muted='#a19daa', faint='#8a8594',
              amber='#ffb46b', rose='#ff5d8f', violet='#8d6bff', line='rgba(255,255,255,.13)', line1='rgba(255,255,255,.075)')
# Diagrams also come in a light version for GitHub's light theme (transparent background, dark text).
LIGHT = dict(text='#1f1d24', muted='#5c5866', faint='#77727f', line='rgba(31,29,36,.22)', line1='rgba(31,29,36,.10)', panel='#f4f2f8', panel2='#ebe8f2')
DARK = dict(text=TOKENS['text'], muted=TOKENS['muted'], faint=TOKENS['faint'], line=TOKENS['line'], line1=TOKENS['line1'], panel=TOKENS['panel'], panel2=TOKENS['panel2'])
STAR = 'M12 1.5l2.1 7.4 7.4 2.1-7.4 2.1-2.1 7.4-2.1-7.4L2.5 11l7.4-2.1z'   # the top-bar mark (index.html), centre 12,11
ICON = {   # the rail's icons (index.html), 24x24, stroked
    'studio': ['M12 3l1.9 5.6L19.5 10l-5.6 1.9L12 17.5l-1.9-5.6L4.5 10l5.6-1.4z', 'M18.5 15.5l.7 2 2 .7-2 .7-.7 2-.7-2-2-.7 2-.7z'],
    'chat': ['M20 12a8 8 0 01-11.6 7.1L4 20l1-4.1A8 8 0 1120 12z'],
    'code': ['M8 7l-5 5 5 5M16 7l5 5-5 5'],
}

# ---- fonts, straight from the page's fonts.css ----
def _fonts():
    css = open(os.path.join(ROOT, 'desktop', 'web', 'fonts.css'), encoding='utf-8').read()
    found = {}
    for m in re.finditer(r"/\* latin \*/ @font-face \{[^}]*?font-family: '([^']+)';\s*font-style: (\w+);[^}]*?base64,([A-Za-z0-9+/=]+)", css):
        key = (m.group(1), m.group(2))
        if key not in found:
            found[key] = TTFont(io.BytesIO(base64.b64decode(m.group(3))))
    return found
_F = _fonts()
def _inst(font, w):
    return instancer.instantiateVariableFont(font, {'wght': w}) if 'fvar' in font else font
SANS = _F[('Inter Tight', 'normal')]
FONT = {'sans': _inst(SANS, 420), 'sans-b': _inst(_fonts()[('Inter Tight', 'normal')], 620),
        'serif-i': _F[('Instrument Serif', 'italic')], 'mono': _inst(_F[('JetBrains Mono', 'normal')], 460)}

def measure(face, text, size, track=0):
    f = FONT[face]; gs = f.getGlyphSet(); cmap = f.getBestCmap(); s = size / f['head'].unitsPerEm
    return sum(gs[cmap.get(ord(c), cmap[ord('?')])].width * s for c in text) + track * (len(text) - 1)

def text(face, s, size, x, y, fill, anchor='start', track=0, extra=''):
    """Outlined text as one <path>. anchor: start | middle | end."""
    f = FONT[face]; gs = f.getGlyphSet(); cmap = f.getBestCmap(); k = size / f['head'].unitsPerEm
    w = measure(face, s, size, track)
    x0 = x - (w / 2 if anchor == 'middle' else w if anchor == 'end' else 0)
    pen_x, parts = 0, []
    for c in s:
        g = cmap.get(ord(c), cmap[ord('?')])
        sp = SVGPathPen(gs, ntos=lambda v: ('%.1f' % v).rstrip('0').rstrip('.'))
        gs[g].draw(TransformPen(sp, (k, 0, 0, -k, x0 + pen_x, y)))
        parts.append(sp.getCommands()); pen_x += gs[g].width * k + track
    return f'<path d="{" ".join(p for p in parts if p)}" fill="{fill}"{extra}/>'

def star(cx, cy, size, fill, extra=''):
    k = size / 19.0   # the mark is about 19 units across
    return f'<path d="{STAR}" transform="translate({cx - 12 * k:.1f} {cy - 11 * k:.1f}) scale({k:.3f})" fill="{fill}"{extra}/>'

def grad(id_, x1=0, y1=0, x2=1, y2=1, units=''):
    u = f' gradientUnits="userSpaceOnUse"' if units else ''
    return (f'<linearGradient id="{id_}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"{u}><stop offset="0" stop-color="{TOKENS["amber"]}"/>'
            f'<stop offset=".48" stop-color="{TOKENS["rose"]}"/><stop offset="1" stop-color="{TOKENS["violet"]}"/></linearGradient>')

def glow(id_, color, op):
    return f'<radialGradient id="{id_}"><stop offset="0" stop-color="{color}" stop-opacity="{op}"/><stop offset="1" stop-color="{color}" stop-opacity="0"/></radialGradient>'

MOTION = ('@media (prefers-reduced-motion: reduce){*{animation:none!important}}'
          '.tw{animation:tw 4s ease-in-out infinite alternate}@keyframes tw{0%{opacity:.15}100%{opacity:1}}')

def svg(w, h, body, css='', title=''):
    t = f'<title>{title}</title>' if title else ''
    st = f'<style>{css}</style>' if css else ''
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img">{t}{st}{body}</svg>\n'

def save(name, data):
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, name), 'w', encoding='utf-8', newline='\n') as f:
        f.write(data)

def stars(rng, w, h, n, avoid=None, twinkle=True):
    out = []
    for _ in range(n):
        x, y = rng.uniform(8, w - 8), rng.uniform(8, h - 8)
        if avoid and avoid[0] < x < avoid[2] and avoid[1] < y < avoid[3] and rng.random() < .8:
            continue
        r = rng.choice([.6, .7, .8, .9, 1.1, 1.3, 1.6]); op = rng.uniform(.25, .85)
        if twinkle and rng.random() < .4:
            out.append(f'<circle class="tw" cx="{x:.0f}" cy="{y:.0f}" r="{r}" fill="#fff" style="animation-delay:-{rng.uniform(0, 4):.1f}s;animation-duration:{rng.uniform(2.5, 6):.1f}s"/>')
        else:
            out.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{r}" fill="#fff" opacity="{op:.2f}"/>')
    return ''.join(out)

def sky(w, h, rx, seed, blobs, n_stars, avoid=None, drift=True):
    """The page's background: night, drifting color blobs, dotted grid, stars, vignette."""
    rng = random.Random(seed)
    d = (f'<defs><clipPath id="c"><rect width="{w}" height="{h}" rx="{rx}"/></clipPath>'
         + glow('ga', TOKENS['amber'], .55) + glow('gv', TOKENS['violet'], .55) + glow('gr', TOKENS['rose'], .40)
         + f'<pattern id="dots" width="22" height="22" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="1" fill="#fff" fill-opacity=".06"/></pattern>'
         + f'<radialGradient id="vig" cx=".5" cy="0" r="1.15"><stop offset=".45" stop-color="{TOKENS["bg"]}" stop-opacity="0"/><stop offset="1" stop-color="{TOKENS["bg"]}" stop-opacity=".9"/></radialGradient></defs>')
    b = ''.join(f'<circle class="{"b%d" % i if drift else ""}" cx="{cx}" cy="{cy}" r="{r}" fill="url(#{g})"/>' for i, (g, cx, cy, r) in enumerate(blobs))
    body = (d + f'<g clip-path="url(#c)"><rect width="{w}" height="{h}" fill="{TOKENS["bg"]}"/>{b}'
            f'<rect width="{w}" height="{h}" fill="url(#dots)"/>{stars(rng, w, h, n_stars, avoid)}<rect width="{w}" height="{h}" fill="url(#vig)"/>')
    css = ('.b0{animation:d0 38s ease-in-out infinite alternate}.b1{animation:d1 44s ease-in-out infinite alternate}'
           '.b2{animation:d2 52s ease-in-out infinite alternate}@keyframes d0{to{transform:translate(90px,50px)}}'
           '@keyframes d1{to{transform:translate(-110px,40px)}}@keyframes d2{to{transform:translate(60px,-70px)}}')
    return body, css   # caller closes the </g>

def tile(x, y, size, gid):
    """The app icon: gradient tile with the white star."""
    r = size * .25
    return (f'<rect x="{x}" y="{y}" width="{size}" height="{size}" rx="{r:.1f}" fill="url(#{gid})"/>'
            f'<rect x="{x}" y="{y}" width="{size}" height="{size / 2:.1f}" rx="{r:.1f}" fill="#fff" fill-opacity=".08"/>'
            + star(x + size / 2, y + size / 2, size * .50, '#fff'))

def wordmark(cx, baseline, size, gid):
    wn, ws, gap = measure('sans-b', 'Northstar', size, -size * .02), measure('serif-i', 'Studio', size * 1.08), size * .2
    x = cx - (wn + gap + ws) / 2
    return (text('sans-b', 'Northstar', size, x, baseline, TOKENS['text'], track=-size * .02)
            + f'<defs>{grad(gid, x + wn + gap, baseline - size, x + wn + gap + ws, baseline, units=1)}</defs>'
            + text('serif-i', 'Studio', size * 1.08, x + wn + gap, baseline, f'url(#{gid})'))

# ---------------------------------------------------------------- pictures

def logo():
    save('logo.svg', svg(256, 256, f'<defs>{grad("lg")}</defs>' + tile(0, 0, 256, 'lg'), title='Northstar Studio'))

def hero(w=1280, h=440, name='hero.svg', tagline=None, animated=True, rx=28):
    body, css = sky(w, h, rx, 7, [('ga', 120, -40, 430), ('gv', w - 80, 150, 400), ('gr', w * .55, h + 80, 360)], 150 if h > 500 else 110,
                    avoid=(w * .18, h * .25, w * .82, h * .8), drift=animated)
    ts, cy = 116, h * (.40 if tagline else .44)
    wm_w = measure('sans-b', 'Northstar', 100, -2) + 20 + measure('serif-i', 'Studio', 108)
    total = ts + 44 + wm_w; x0 = (w - total) / 2
    gl = f'<circle class="br" cx="{x0 + ts / 2:.0f}" cy="{cy:.0f}" r="150" fill="url(#gr)"/>'
    shoot = ('<g class="sh"><line x1="0" y1="0" x2="120" y2="40" stroke="url(#shg)" stroke-width="2" stroke-linecap="round"/></g>'
             '<defs><linearGradient id="shg" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#fff" stop-opacity="0"/>'
             '<stop offset="1" stop-color="#fff" stop-opacity=".9"/></linearGradient></defs>') if animated else ''
    kick = 'CHAT · CODE · IMAGES · VIDEO · VOICE · MUSIC'
    body += (gl + shoot + f'<defs>{grad("tg")}</defs>' + tile(x0, cy - ts / 2, ts, 'tg')
             + wordmark(x0 + ts + 44 + wm_w / 2, cy + 36, 100, 'wg')
             + text('mono', kick, 17, w / 2, cy + ts / 2 + 70, TOKENS['muted'], 'middle', track=3.2))
    if tagline:
        body += text('sans', tagline, 34, w / 2, h - 140, TOKENS['text'], 'middle')
    body += '</g>'
    css += MOTION + ('.br{animation:br 6s ease-in-out infinite alternate}@keyframes br{from{opacity:.35}to{opacity:1}}'
                     '.sh{animation:sh 9s linear infinite;opacity:0}@keyframes sh{0%{transform:translate(140px,30px);opacity:0}'
                     '3%{opacity:1}12%{transform:translate(620px,190px);opacity:0}100%{transform:translate(620px,190px);opacity:0}}')
    save(name, svg(w, h, body, css if animated else '', 'Northstar Studio: chat, code, images, video, voice and music on your own PC'))

def footer():
    w, h = 1280, 250
    body, css = sky(w, h, 28, 11, [('gv', 220, 300, 380), ('ga', w - 200, 320, 380)], 70)
    body += (f'<defs>{grad("hz", 0, 0, 1, 0)}<radialGradient id="hg"><stop offset="0" stop-color="{TOKENS["rose"]}" stop-opacity=".55"/>'
             f'<stop offset=".6" stop-color="{TOKENS["violet"]}" stop-opacity=".18"/><stop offset="1" stop-color="{TOKENS["violet"]}" stop-opacity="0"/></radialGradient></defs>'
             f'<ellipse cx="{w / 2}" cy="{h + 40}" rx="720" ry="190" fill="url(#hg)"/>'
             f'<ellipse cx="{w / 2}" cy="{h + 300}" rx="820" ry="330" fill="none" stroke="url(#hz)" stroke-width="2" opacity=".85"/>'
             + f'<g class="br">{star(w / 2, 62, 34, "#fff")}</g>'
             + text('serif-i', 'Built for people who’d rather own their tools.', 40, w / 2, 140, TOKENS['text'], 'middle')
             + text('mono', 'FREE FOR NONCOMMERCIAL USE · YOUR MODELS · YOUR PC', 14, w / 2, 182, TOKENS['muted'], 'middle', track=3) + '</g>')
    css += MOTION + '.br{animation:br 5s ease-in-out infinite alternate}@keyframes br{from{opacity:.55}to{opacity:1}}'
    save('footer.svg', svg(w, h, body, css, 'Built for people who would rather own their tools.'))

def divider():
    w = 1200
    body = (f'<defs>{grad("dg", 0, 0, 1, 0)}<linearGradient id="dm" x1="0" x2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/>'
            f'<stop offset=".5" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>'
            f'<mask id="m"><rect width="{w}" height="28" fill="url(#dm)"/></mask></defs>'
            f'<rect x="0" y="13" width="{w}" height="2" fill="url(#dg)" mask="url(#m)"/>'
            + f'<circle cx="{w / 2}" cy="14" r="13" fill="#fff" fill-opacity="0"/>' + star(w / 2, 14, 20, 'url(#dg)'))
    save('divider.svg', svg(w, 28, body, title=''))

BADGES = [('local', '100% local AI'), ('no-cloud-ai', 'No cloud AI'), ('windows', 'Windows 10 / 11'),
          ('nvidia', 'NVIDIA GPU'), ('noncommercial', 'Free, noncommercial')]
def badges():
    for key, label in BADGES:
        size, pad, h = 13, 14, 30
        tw = measure('mono', label.upper(), size, 1.1); w = math.ceil(pad + 14 + 8 + tw + pad)
        body = (f'<defs>{grad("bg_", 0, 0, 1, 1)}</defs><rect x=".5" y=".5" width="{w - 1}" height="{h - 1}" rx="{h / 2 - .5}" fill="{TOKENS["panel2"]}" stroke="rgba(255,255,255,.16)"/>'
                + star(pad + 7, h / 2, 13, 'url(#bg_)') + text('mono', label.upper(), size, pad + 22, h / 2 + 4.6, TOKENS['text'], track=1.1))
        save(f'badge-{key}.svg', svg(w, h, body, title=label))

def _phone(x, y, c):
    return (f'<rect x="{x - 13}" y="{y - 22}" width="26" height="44" rx="6" fill="none" stroke="{c}" stroke-width="2"/>'
            f'<line x1="{x - 4}" y1="{y + 16}" x2="{x + 4}" y2="{y + 16}" stroke="{c}" stroke-width="2" stroke-linecap="round"/>')
def _laptop(x, y, c):
    return (f'<rect x="{x - 22}" y="{y - 18}" width="44" height="28" rx="4" fill="none" stroke="{c}" stroke-width="2"/>'
            f'<path d="M{x - 30} {y + 16}h60" stroke="{c}" stroke-width="2.4" stroke-linecap="round"/>')

def stays_home(theme, suffix):
    t = theme; w, h, cx, cy = 1200, 560, 600, 285
    body = f'<defs>{grad("sg")}{glow("sgl", TOKENS["rose"], .30)}{grad("sl", 0, 0, 1, 0)}</defs>'
    body += f'<circle cx="{cx}" cy="{cy}" r="248" fill="none" stroke="{t["line"]}" stroke-width="1.5" stroke-dasharray="3 7"/>'
    body += f'<circle cx="{cx}" cy="{cy}" r="178" fill="none" stroke="{t["line"]}" stroke-width="1.5"/>'
    body += f'<circle cx="{cx}" cy="{cy}" r="150" fill="url(#sgl)"/><circle cx="{cx}" cy="{cy}" r="104" fill="{t["panel"]}" stroke="url(#sg)" stroke-width="2"/>'
    body += star(cx, cy - 46, 30, 'url(#sg)')
    body += text('sans-b', 'Your PC', 26, cx, cy - 2, t['text'], 'middle')
    body += text('sans', 'chats · images · songs', 15, cx, cy + 28, t['muted'], 'middle')
    body += text('sans', 'code · memory · logins', 15, cx, cy + 50, t['muted'], 'middle')
    body += text('mono', 'YOUR DEVICES · PRIVATE NETWORK', 12.5, cx, cy - 178 - 14, t['muted'], 'middle', track=1.8)
    body += text('mono', 'THE INTERNET', 12.5, cx, cy - 248 - 12, t['faint'], 'middle', track=1.8)
    body += f'<circle cx="{cx - 178}" cy="{cy + 40}" r="30" fill="{t["panel2"]}"/>' + _phone(cx - 178, cy + 40, t['text'])
    body += f'<circle cx="{cx + 178}" cy="{cy + 40}" r="30" fill="{t["panel2"]}"/>' + _laptop(cx + 178, cy + 42, t['text'])
    # the only two things that cross the outer ring, and only when you start them
    for side, (title, sub) in ((-1, ('Phone pings', 'off unless you turn them on')), (1, ('Model downloads', 'only when you start one'))):
        y = cy - 95; x_in = cx + side * 150; x_out = cx + side * 300
        body += (f'<path d="M{x_in} {y + 30} Q{cx + side * 230} {y - 10} {x_out} {y}" fill="none" stroke="url(#sl)" stroke-width="2" stroke-dasharray="5 5"/>'
                 f'<circle cx="{x_out}" cy="{y}" r="4" fill="{TOKENS["rose"]}"/>')
        tx = x_out + side * 16; anchor = 'start' if side > 0 else 'end'
        body += text('sans-b', title, 19, tx, y + 2, t['text'], anchor) + text('sans', sub, 15, tx, y + 24, t['muted'], anchor)
    body += text('sans', 'Everything else stays home.', 17, cx, h - 8, t['muted'], 'middle')
    save(f'stays-home-{suffix}.svg', svg(w, h, body, title='Your data stays on your PC; only pings you turn on and downloads you start reach the internet'))

ENGINES = [('Images & video', 'stable-diffusion.cpp'), ('Chat & code model', 'llama.cpp'), ('Voice', 'Chatterbox-Turbo'),
           ('Music', 'ACE-Step 1.5'), ('Code workspace', 'OpenCode, behind a sign-in gate')]
def constellation(theme, suffix):
    t = theme; w, h = 1200, 560; gx, gy = 590, 280
    body = f'<defs>{grad("cg")}{grad("cl", gx, 0, 900, 0, units=1)}{glow("cgl", TOKENS["rose"], .35)}</defs>'
    body += f'<rect x="330" y="24" width="846" height="512" rx="26" fill="none" stroke="{t["line"]}" stroke-width="1.5" stroke-dasharray="4 6"/>'
    body += text('mono', 'YOUR PC', 13, 356, 56, t['muted'], track=2)
    pts = []
    for i, (name, sub) in enumerate(ENGINES):
        ey = 92 + i * 94; ex = 880 + (40 - abs(i - 2) * 22)
        pts.append((ex, ey, name, sub))
    for ex, ey, _, _ in pts:
        body += f'<line x1="{gx}" y1="{gy}" x2="{ex}" y2="{ey}" stroke="url(#cl)" stroke-width="1.6" opacity=".7"/>'
    for ex, ey, name, sub in pts:
        body += star(ex, ey, 26, 'url(#cg)') + text('sans-b', name, 19, ex + 24, ey - 1, t['text']) + text('sans', sub, 14.5, ex + 24, ey + 20, t['muted'])
    for dy, draw, label in ((-80, _phone, 'Your phone'), (80, _laptop, 'Your laptop')):
        px, py = 130, gy + dy
        body += f'<line x1="{px + 34}" y1="{py}" x2="{gx - 40}" y2="{gy}" stroke="{t["line"]}" stroke-width="1.6" stroke-dasharray="6 6"/>'
        body += f'<circle cx="{px}" cy="{py}" r="32" fill="{t["panel2"]}"/>' + draw(px, py + (2 if draw is _laptop else 0), t['text'])
        body += text('sans', label, 15, px, py + 54, t['muted'], 'middle')
    body += text('mono', 'TAILSCALE · PRIVATE, ENCRYPTED', 11.5, 250, gy + 5, t['muted'], 'middle', track=1.2)
    body += f'<circle cx="{gx}" cy="{gy}" r="110" fill="url(#cgl)"/>' + star(gx, gy, 74, 'url(#cg)')
    body += text('sans-b', 'Gateway', 22, gx, gy + 70, t['text'], 'middle')
    body += text('sans', 'serves the page, switches engines', 14.5, gx, gy + 92, t['muted'], 'middle')
    body += text('sans', 'One GPU engine runs at a time. The page switches them for you.', 14.5, 356, 516, t['faint'])
    save(f'how-it-works-{suffix}.svg', svg(w, h, body, title='How Northstar fits together: your phone and laptop reach the gateway on your PC over Tailscale; the gateway runs one engine at a time'))

def _card(name, title, illo):
    w, h = 480, 300
    body = (f'<defs>{grad("k", 0, 0, 1, 1)}<clipPath id="kc"><rect width="{w}" height="{h}" rx="22"/></clipPath>{glow("kg", TOKENS["violet"], .35)}{glow("ka", TOKENS["amber"], .28)}</defs>'
            f'<g clip-path="url(#kc)"><rect width="{w}" height="{h}" fill="{TOKENS["panel"]}"/><circle cx="{w}" cy="0" r="260" fill="url(#kg)"/><circle cx="0" cy="{h}" r="240" fill="url(#ka)"/>'
            f'<rect x=".75" y=".75" width="{w - 1.5}" height="{h - 1.5}" rx="21.5" fill="none" stroke="rgba(255,255,255,.12)" stroke-width="1.5"/>'
            + ''.join(f'<path d="{p}" transform="translate(26 24) scale(1.25)" fill="none" stroke="url(#k)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>' for p in ICON[name])
            + text('sans-b', title, 26, 66, 49, TOKENS['text']) + illo + '</g>')
    save(f'mode-{name}.svg', svg(w, h, body, title=f'Northstar {title}'))

def mode_cards():
    T = TOKENS
    # Studio: a fresh render, star over a horizon, with the kinds of things it makes underneath
    s = (f'<defs>{grad("sk", 0, 0, 1, 1)}<linearGradient id="sf" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".55"/></linearGradient></defs>'
         f'<rect x="26" y="80" width="428" height="150" rx="14" fill="url(#sk)"/><rect x="26" y="80" width="428" height="150" rx="14" fill="url(#sf)"/>'
         f'<path d="M26 200 L120 150 L190 185 L290 120 L380 175 L454 145 L454 216 Q454 230 440 230 L40 230 Q26 230 26 216 Z" fill="{T["bg"]}" fill-opacity=".55"/>'
         + star(330, 118, 34, '#fff') + text('mono', '1024 × 1024 · ON YOUR GPU', 11.5, 40, 101, '#fff', track=1))
    x = 26
    for chip in ['Image', 'Edit', 'Video', 'Voice', 'Music', 'Clip']:
        cw = measure('mono', chip, 13) + 22
        s += f'<rect x="{x}" y="246" width="{cw:.0f}" height="28" rx="9" fill="rgba(255,255,255,.05)" stroke="rgba(255,255,255,.1)"/>' + text('mono', chip, 13, x + 11, 265, T['muted'])
        x += cw + 8
    _card('studio', 'Studio', s)
    # Chat: your question, a local answer, and the model it runs on
    c = (f'<rect x="300" y="24" width="154" height="30" rx="15" fill="rgba(255,255,255,.05)" stroke="rgba(255,255,255,.12)"/>'
         f'<circle cx="317" cy="39" r="4" fill="{T["ok"] if "ok" in T else "#4ade80"}"/>' + text('mono', 'local model', 12.5, 329, 43.5, T['muted'])
         + f'<rect x="196" y="84" width="258" height="58" rx="18" fill="url(#k)"/>'
         + text('sans', 'Plan a weekend in the', 16, 214, 108, '#fff') + text('sans', 'mountains, no driving', 16, 214, 130, '#fff')
         + f'<rect x="26" y="158" width="300" height="104" rx="18" fill="{T["panel2"]}" stroke="rgba(255,255,255,.08)"/>'
         + text('sans', 'Here is a car-free plan:', 16, 44, 184, T['text'])
         + ''.join(f'<rect x="44" y="{198 + i * 20}" width="{[236, 200, 160][i]}" height="8" rx="4" fill="rgba(255,255,255,{[.22, .16, .12][i]})"/>' for i in range(3)))
    _card('chat', 'Chat', c)
    # Code: a project's code, and the agent asking before it runs a command
    lines = [(36, 120, .5), (36, 70, .3), (52, 160, .22), (52, 110, .22), (52, 190, .3), (36, 60, .3)]
    k = ''.join(f'<rect x="{x0 + 34}" y="{88 + i * 18}" width="{wd}" height="8" rx="4" fill="rgba(255,255,255,{op})"/>'
                + text('mono', str(i + 1), 11, 40, 96 + i * 18, T['faint']) for i, (x0, wd, op) in enumerate(lines))
    k += f'<rect x="58" y="{88 + 2 * 18}" width="60" height="8" rx="4" fill="{T["violet"]}" fill-opacity=".8"/><rect x="58" y="{88 + 4 * 18}" width="44" height="8" rx="4" fill="{T["amber"]}" fill-opacity=".8"/>'
    k += (f'<rect x="196" y="160" width="258" height="112" rx="16" fill="{T["panel2"]}" stroke="rgba(255,255,255,.14)"/>'
          + text('sans-b', 'Run a command?', 16, 214, 186, T['text']) + text('mono', 'npm test', 13, 214, 208, T['amber'])
          + text('sans', 'Runs the project’s tests.', 13.5, 214, 228, T['muted'])
          + f'<rect x="214" y="238" width="74" height="24" rx="8" fill="url(#k)"/>' + text('sans-b', 'Allow', 13, 251, 255, '#fff', 'middle')
          + f'<rect x="296" y="238" width="74" height="24" rx="8" fill="rgba(255,255,255,.06)" stroke="rgba(255,255,255,.12)"/>' + text('sans', 'Not now', 13, 333, 255, T['muted'], 'middle'))
    _card('code', 'Code', k)

def social():
    import cairosvg
    hero(1280, 640, '_social.svg', tagline='A whole AI studio that lives on your PC.', animated=False, rx=0)
    p = os.path.join(OUT, '_social.svg')
    cairosvg.svg2png(url=p, write_to=os.path.join(OUT, 'social-preview.png'), output_width=1280, output_height=640)
    os.remove(p)

if __name__ == '__main__':
    logo(); hero(); footer(); divider(); badges(); mode_cards()
    stays_home(DARK, 'dark'); stays_home(LIGHT, 'light'); constellation(DARK, 'dark'); constellation(LIGHT, 'light')
    social()
    print('wrote', sorted(os.listdir(OUT)))
