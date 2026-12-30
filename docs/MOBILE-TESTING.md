# Mobile testing checklist

Northstar is used on phones as well as computers (over tailnet). The automated e2e tests (`tests\*_e2e.js`) check layout at phone-sized viewports, but emulation is a stand-in — real iOS/Android quirks only show up on a real device. This checklist is the real-device version: run it on a real phone after changing the page (`desktop\web\`) or after a deploy. About 5 minutes.

**How:** open the page on your phone at the address you use, and tick each box. Any failure is a bug — fix it before shipping, or note it.

## Page health
- [ ] Loads with no broken layout and no sideways scroll.
- [ ] Every mode is reachable by thumb (bottom tab bar on phones).

## Studio
- [ ] Mode tabs (Image / Edit / Voice / Music / Clip) never run into the pills on the right (status, power) at phone width. *(topbar_fit)*
- [ ] Studio opens on its start page, not the newest creation. *(studio_landing)*
- [ ] The GPU notice (shown when switching models) is never cut off by the media window. *(gpu_notice_fit)*
- [ ] The progress pill stays on screen while a job runs. *(hud_fit)*
- [ ] Voice: the read-aloud script stays on screen with Stop while recording, and recording runs until you tap Stop — no time limit. *(voice_script)*

## Chat
- [ ] The message box caps at about 5 lines on phones. *(chat_typing)*
- [ ] "Latest" sits above the message box. *(chat_typing)*
- [ ] Typing stays fast in a long chat. *(chat_typing)*

## Code
- [ ] Code's start page shows its welcome on phones. *(code_welcome)*

## Models & files
- [ ] The sheet is usable on phones: groups visible, "In use" tags readable, buttons reachable. *(models)*

## Real device only — what emulation can't catch
- [ ] Notch / home indicator: no content hidden behind them.
- [ ] Rotating the phone doesn't break the layout.
- [ ] The keyboard doesn't cover the message box while typing.
- [ ] Touch targets are big enough to tap accurately.
- [ ] Scrolling is smooth — no stuck or janky scroll.
- [ ] Sign-in and the tailnet connection work on both mobile data and Wi-Fi.

*The italic names match the automated tests in `tests\` that cover the same ground.*