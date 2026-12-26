// MediaSource as a browser offers it, for the isolated tests whose page loads the forms it streams (lib/core/audioForms
// reads it as it loads): every form playable. Import it beside pageWindow, before any of the page's modules.
(globalThis as Record<string, unknown>).MediaSource = { isTypeSupported: () => true };
