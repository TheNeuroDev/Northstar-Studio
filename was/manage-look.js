// Settings > Appearance: how Northstar looks and moves on this device. The controls are the frame's own (frame-look.js, controls()), which
// keeps them in this browser; a new one there is here too. Map: AGENTS.md "Code map".
import { el } from 'kit';
import { controls } from 'look';

export default { id: 'look', title: 'Appearance', make(body) { const card = el('div', 'card pad'); card.append(...controls()); body.append(card); } };
