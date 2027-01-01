// How the made-up computer is. G.m.health: the answer, for a test to change. G.m.healthDown: it doesn't answer.
exports.start = G => {
  const good = text => ({ is: 'good', text, more: '' });
  G.m.health = { good: true, lines: [good('There is enough room on every disk.'), good('Your chats, memory and the gallery\'s list are safe.'), good('The AI engines are in order.'), good('All parts of Northstar answer.')], since: Date.now() - 864e5, version: '1.0.0-test', commit: 'abc1234', updated: Date.now() - 1728e5 };
  G.m.programs = [['llm', 'Chat', 'llama.cpp', 'ggml-org/llama.cpp', 'b12939', 'llama.cpp'], ['image', 'Image and video', 'stable-diffusion.cpp', 'leejet/stable-diffusion.cpp', '', 'sd'], ['cad', '3D models', 'CadQuery', 'CadQuery/cadquery', '2.8.0', 'cad']].map(([key, name, by, repo, version, dir]) => ({ key, name, by: { name: by, url: 'https://github.com/' + repo }, version, path: 'C:\\Northstar\\Engine\\' + dir }));
  return { health: () => G.m.healthDown ? [500, { error: 'Northstar could not look after itself just now. Try again.' }] : G.m.health, 'health/engines': () => ({ engines: G.m.programs }) };
};
