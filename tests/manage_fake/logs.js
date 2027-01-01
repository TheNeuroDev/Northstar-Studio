// The made-up computer's logs. G.m.logs: the answer, for a test to change. G.m.logsDown: it doesn't answer. G.m.window: false: no folder can be opened.
exports.start = G => {
  const at = Date.now();
  G.m.logs = { days: 7, left: 0, items: [
    { text: 'A song could not be made. The graphics card had too little memory.', at: at - 36e5, times: 2, lines: [{ at: at - 36e5, text: 'task t9 (music) failed: music generation failed: OutOfMemoryError' }, { at: at - 72e5, text: 'task t8 (music) failed: music generation failed: OutOfMemoryError' }] },
    { text: 'Northstar could not save or read something.', at: at - 864e5, times: 1, lines: [{ at: at - 864e5, text: 'gallery: <Northstar>\\x.png and D:\\Ann B\\trip.png of ann@example.test at 100.64.0.0 could not be read' }] }] };
  G.m.window = true; G.m.opened = 0; const no = [403, { error: 'Only the owner of this computer can read its logs.' }];
  return { logs: () => (G.m.asked = true) && !G.m.own ? no : G.m.logsDown ? [500, { error: 'The logs can\'t be read right now.' }] : { ...G.m.logs, folder: G.m.here ? 'C:\\Northstar\\Engine\\logs' : null },
    'logs/open': (b, post) => post === false ? [405, { error: 'method' }] : !G.m.here ? [403, { error: 'A folder can only be opened at the computer itself.' }] : G.m.window ? (G.m.opened++, { ok: true }) : [409, { error: 'The folder can\'t be opened from here.' }] };
};
