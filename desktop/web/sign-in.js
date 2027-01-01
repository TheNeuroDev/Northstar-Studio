// When the sign-in is on and this device is signed out (Manage > Sign-in, on another device, or after 30 days without a visit), every
// question is answered with "sign in first". Then this opens the sign-in page, which leads back here, and whoever asked hears nothing
// more: no page needs an error of its own for it. In the head of index.html, so today's page, the frame and what is inside it all have it.
'use strict';
(() => {
  const ask = window.fetch; let gone = false;
  window.fetch = async (...a) => {
    const r = await ask(...a); if (r.status !== 401 || !r.headers.get('x-northstar-login')) return r;
    if (!gone) { gone = true; const at = window.top.location; at.replace('/login?to=' + encodeURIComponent(at.pathname + at.search + at.hash)); }
    return new Promise(() => {});
  };
})();
