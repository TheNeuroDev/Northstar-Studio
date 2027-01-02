// Manage's list of models without a page (desktop/web/manage-group.js): which files are one model, what it is for, what goes with it when it
// is deleted, and what somebody pasted.   node tests\manage_group_test.js
'use strict';
const fs = require('fs'), path = require('path');
const src = fs.readFileSync(path.join(__dirname, '..', 'desktop', 'web', 'manage-group.js'), 'utf8');
let fails = 0; const ok = (yes, what, got) => { if (!yes) fails++; console.log(`${yes ? 'ok  ' : 'FAIL'} ${what}${yes || got === undefined ? '' : ' -> ' + JSON.stringify(got)}`); };
const f = (path, bytes = 1, used = [], o) => ({ path, bytes, used, complete: true, parts: 1, vision: false, ...o }), eye = { vision: true };
(async () => {
  const { family, uses, models, groups, held, pasted } = await import('data:text/javascript;base64,' + Buffer.from(src).toString('base64'));
  const list = (llm = [], image = [], engines = []) => ({ llm: { files: llm }, image: { files: image }, engines }), of = (d, n) => models(d).find(m => m.name === n), same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

  for (const [p, n] of [['Test-Model-35B-UD-Q4_K_M-00001-of-00003.gguf', 'Test-Model-35B'], ['a/Test-Model-35B-IQ4_XS.gguf', 'Test-Model-35B'], ['mmproj-Test-Model-35B-F16.gguf', 'Test-Model-35B'], ['video_high_noise-fp8.safetensors', 'video'], ['video_low_noise-fp8.safetensors', 'video'], ['video-highnoise-Q8_0.gguf', 'video'], ['mmproj-F16.gguf', 'mmproj-F16.gguf'], ['Qwen3-8B.gguf', 'Qwen3-8B']]) ok(family(p) === n, `${p} is ${n}`, family(p));

  const both = f('Test-35B-Q4_K_M-00001-of-00003.gguf', 21, ['Chat', 'Code'], { parts: 3 }), eyes = f('renamed-eyes-mmproj.gguf', 2, ['Chat (vision)', 'Code (vision)'], eye), idle = f('Small-4B-Q4_K_M.gguf', 3);
  let d = list([both, eyes, idle]), g = groups(d);
  ok(same(g.map(x => x.title), ['Chat and Code', 'Unused']), 'by use, each once, what nothing uses last', g.map(x => x.title));
  ok(models(d).length === 2 && of(d, 'Test-35B').sees && of(d, 'Test-35B').bytes === 23, 'the file for images goes with the model that uses it, whatever it is called');
  ok(same(of(d, 'Test-35B').goes, [both, eyes]) && of(d, 'Test-35B').stays === 0, 'and is deleted with it');
  const q4 = f('Two-8B-Q4_K_M.gguf', 5, ['Chat']), q8 = f('Two-8B-Q8_0.gguf', 9), see = f('mmproj-Two-8B-F16.gguf', 1, ['Chat (vision)'], eye); d = list([q4, q8, see]); g = groups(d);
  ok(g.length === 2 && of(d, 'Two-8B Q8_0') && of(d, 'Two-8B Q4_K_M'), 'the same model in two sizes is two rows, each with its size in the name', models(d).map(m => m.name));
  ok(same(of(d, 'Two-8B Q4_K_M').goes, [q4]) && of(d, 'Two-8B Q4_K_M').stays === 1 && of(d, 'Two-8B Q8_0').sees, 'what both need stays when one of them is deleted');
  ok(same(of(list([q8, see]), 'Two-8B').goes, [q8, see]), 'and goes with the last one');
  ok(of(list([f('alone-mmproj.gguf', 1, [], eye)]), 'alone').lone, 'a file for images without a model says so');

  const ears = f('Ears-3B-mmproj.gguf', 1, [], { vision: true, label: null, takes: [] }), hears = f('Ears-3B-Q4_K_M.gguf', 2, [], { label: 'censored', takes: ['audio'], context: { text: '32K' } }), E = of(list([hears, ears]), 'Ears-3B');
  ok(same([E.takes, E.label, E.own, E.context], [['audio'], 'censored', [], { text: '32K' }]), 'what it takes, its label and its context are the model\'s own', E); ok(same(of(d, 'Two-8B Q8_0').takes, []) && of(d, 'Two-8B Q8_0').label === null, 'an older program that says nothing of it: nothing is there');
  // A label of your own: for the file that answers or draws, and only where the page of its maker doesn't say it.
  const one = (o, more = {}) => of(list([f('Mine-7B.gguf', 4, [], { label: '', ...o })], [f('text_encoders/enc.safetensors', 4, ['Image: P (Fast)'], { label: null }), f('diffusion_models/p.gguf', 9, ['Image: P (Fast)'], { label: '', ...more })]), more.set || 'Mine-7B'), own = m => [m.label, m.own.map(f => f.path)];
  ok(same([one({}), one({ label: 'uncensored', own_word: true }), one({ label: 'censored' })].map(own), [['', ['Mine-7B.gguf']], ['uncensored', ['Mine-7B.gguf']], ['censored', []]]), 'where nothing is known you can say it, and change it');
  ok(same([one({}, { set: 'P' }), one({}, { set: 'P', label: 'uncensored' })].map(own), [['', ['diffusion_models/p.gguf']], ['uncensored', []]]), 'of a picture model the file that draws');
  const pic = (...l) => of(list([], [f('text_encoders/enc.safetensors', 4, ['Image: P (Fast)'], { label: null }), ...l.map((label, i) => f(`diffusion_models/${i}.gguf`, 9, ['Image: P (Fast)'], { label, takes: i ? ['pictures'] : [] }))]), 'P');
  ok(same([pic(''), pic('censored', ''), pic('censored', 'uncensored')].map(p => p.label), ['', 'censored', 'uncensored']) && same(pic('', '').takes, ['pictures']), 'an image model is censored or not by the files that draw; not known stays not known');

  const enc = f('text_encoders/enc.safetensors', 4, ['Image: Quick (new) (Fast, Backup)', 'Image: Change (Edit)']), a = f('diffusion_models/a.gguf', 7, ['Image: Quick (new) (Fast, Backup)']), b = f('diffusion_models/b.gguf', 9, ['Image: Change (Edit)']); d = list([], [enc, a, b, f('upscale_models/x4.pth', 1, ['Upscale']), f('vae/old.safetensors')]); g = groups(d);
  ok(same(g.map(x => x.title), ['Image', 'Edit', 'Upscale', 'Unused']) && of(d, 'Quick (new)') && of(d, 'Change'), 'a picture model is a setting with all its files, called as the setting is', models(d).map(m => m.name));
  ok(same(of(d, 'Change').goes, [b]), 'its text encoder stays while another one needs it');
  ok(models(list([], [enc, a])).length === 1, 'a setting whose own file is gone is no model: deleting it would take from the other');
  const two = f('diffusion_models/t.gguf', 9, ['Image: Fast one (Fast)', 'Image: Slow one (Slow, Edit)']); d = list([], [two]);
  ok(models(d).length === 1 && models(d)[0].name === 'Fast one and Slow one' && same(models(d)[0].uses, ['Image', 'Edit']), 'two settings with the same file are one model', models(d).map(m => [m.name, m.uses]));
  ok(groups(list([], [], [{ key: 'voice', used: 'Voice', parts: [{ dir: 'models--maker--reader', name: 'maker/reader', bytes: 3, in_use: true }] }]))[0].items[0].name === 'reader', 'Voice\'s own models are listed by name');
  ok(groups({}).length === 0 && groups(list()).length === 0, 'no models is an empty list');

  ok(same(uses(['Image (preloaded)']), ['Image']) && same(uses(['Image: V (Video)', 'Chat (vision)']), ['Chat', 'Video']), 'uses in words, in the order of the page');
  ok(held([{ used: ['Chat', 'Code'] }]) === 'Chat and Code use it. Press again to delete' && held([{ used: ['Image: X (Edit)'] }]) === 'Edit uses it. Press again to delete', 'who uses it, on the button');
  for (const [t, w] of [['https://huggingface.co/maker/Thing-GGUF/tree/main', { repo: 'maker/Thing-GGUF' }], [' maker/Thing ', { repo: 'maker/Thing' }], ['https://huggingface.co/m/t/resolve/main/a.gguf?download=true', { file: 'https://huggingface.co/m/t/resolve/main/a.gguf?download=true' }], ['https://example.test/x', { page: 'https://example.test/x' }], ['http://example.test/a.gguf', null], ['nothing', null], ['', null]]) ok(same(pasted(t), w), `pasted: ${t || '(nothing)'}`, pasted(t));
  if (fails) { console.log(`${fails} failed`); process.exit(1); }
})();
