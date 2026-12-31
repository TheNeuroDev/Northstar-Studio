import sys, pathlib
from PIL import Image
src, name = pathlib.Path(sys.argv[1]), sys.argv[2]
for kind, w, cols in (('desktop', 620, 3), ('phone', 230, 8)):
    f = sorted([p for p in src.glob('*.png') if kind in p.name], key=lambda p: (p.name.rsplit('-', 1)[0], int(p.stem.rsplit('-', 1)[1]) if p.stem.rsplit('-', 1)[1].isdigit() else 0))
    if not f: continue
    n = 12 if kind == 'desktop' else 24
    for k in range(0, len(f), n):
        ims = [Image.open(p).convert('RGB') for p in f[k:k + n]]; ims = [i.resize((w, int(i.height * w / i.width))) if i.height < i.width * 3 else i.resize((w, int(i.height * w / i.width))).crop((0, 0, w, 3 * w)) for i in ims]
        h = max(i.height for i in ims); s = Image.new('RGB', (cols * (w + 6), -(-len(ims) // cols) * (h + 6)), (70, 70, 70))
        for j, i in enumerate(ims): s.paste(i, (j % cols * (w + 6), j // cols * (h + 6)))
        out = f'{name}-{kind}-{k // n}'; s.save(out + '.jpg', quality=88); pathlib.Path(out + '.txt').write_text('\n'.join(p.name for p in f[k:k + n]))
