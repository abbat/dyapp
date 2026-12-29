import { all as domAll, byId as domById } from './dom.js';
import { sizeText } from './formatting.js';
import { identityState, identityCurrent } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings as localeModule_strings, stringsShown } from './locale.js';
import { progress } from './ui-progress.js';

// The status bar: client traffic every 2 s, unavailable until a client swarm starts.
/** @type {number | undefined} */
let statusTimer;
const showStatus = async (call = invoke) => {
  clearTimeout(statusTimer);
  const generation = identityState.generation;
  const traffic = domById('status-traffic', HTMLSpanElement);
  const messages = domById('status-messages', HTMLSpanElement);
  try {
    const status = await call('status');
    if (!identityCurrent(generation)) {
      return;
    }
    traffic.textContent =
      status.traffic === null
        ? localeModule_strings['statusbar.noTraffic']
        : localeModule_strings['statusbar.traffic']
            .replace('{in}', sizeText(status.traffic[0]))
            .replace('{out}', sizeText(status.traffic[1]));
    messages.textContent =
      status.messages === null
        ? localeModule_strings['statusbar.noMessages']
        : localeModule_strings['statusbar.messages'].replace('{size}', sizeText(status.messages));
  } catch {
    if (!identityCurrent(generation)) {
      return;
    }
    traffic.textContent = localeModule_strings['statusbar.noTraffic'];
    messages.textContent = localeModule_strings['statusbar.noMessages'];
  }
  traffic.title = localeModule_strings['statusbar.trafficNote'];
  if (identityCurrent(generation)) {
    statusTimer = setTimeout(showStatus, 2000);
  }
};
// Settings → Window: the tray icon and close-to-tray, usable only while a tray host is running.
const trayShow = domById('tray-show', HTMLInputElement);
const trayClose = domById('tray-close', HTMLInputElement);
/** @param {{ show: boolean; closeToTray: boolean; } | null} prefs */
const setTray = async (prefs, call = invoke) => {
  const generation = identityState.generation;
  /** @type {[string, string, string, string]} */
  const labels = [
    localeModule_strings['tray.open'],
    localeModule_strings['tray.quit'],
    localeModule_strings['notice.newMessage'],
    localeModule_strings['stickers.notice'],
  ];
  const tray = await call('set_tray', { prefs, labels });
  if (!identityCurrent(generation)) {
    return tray;
  }
  trayShow.checked = tray.show;
  trayShow.disabled = !tray.available;
  trayClose.checked = tray.closeToTray;
  trayClose.disabled = !tray.available || !tray.show;
  domById('tray-note', HTMLParagraphElement).hidden = tray.available;
  return tray;
};
const changeTray = () =>
  (progress.trayShown = setTray({ show: trayShow.checked, closeToTray: trayClose.checked }));
trayShow.addEventListener('change', changeTray);
trayClose.addEventListener('change', changeTray);
progress.trayShown = stringsShown.then(() => setTray(null));
// About names the version so people can quote it in an issue; on failure the caption stays empty.
progress.versionShown = stringsShown
  .then(() => invoke('app_version'))
  .then((version) => {
    domById('settings-version', HTMLParagraphElement).textContent = localeModule_strings[
      'settings.version'
    ].replace('{version}', version);
  })
  .catch(() => {
    // Keep the current version when the update check is unavailable.
  });

// Settings → Appearance: kept by this app for every identity; a language change reloads the page.
/** @param {string | null} theme */
const applyTheme = (theme) => {
  if (theme === 'light' || theme === 'dark') {
    document.documentElement.dataset.theme = theme;
  } else {
    delete document.documentElement.dataset.theme;
  }
};
applyTheme(localStorage.getItem('theme'));
for (const radio of domAll(document, 'input[name="theme"]', HTMLInputElement)) {
  radio.checked = radio.value === (localStorage.getItem('theme') || 'system');
  radio.addEventListener('change', () => {
    localStorage.setItem('theme', radio.value);
    applyTheme(radio.value);
  });
}
const languageChoice = domById('language', HTMLSelectElement);
languageChoice.value = localStorage.getItem('language') || 'system';
languageChoice.addEventListener('change', () => {
  localStorage.setItem('language', languageChoice.value);
  window.location.reload();
});

// The shell: one area at a time; below 640 px the sidebar slides in over a scrim.
const menuOpen = domById('menu-open', HTMLButtonElement);
/** @param {boolean} open */
const setMenu = (open) => {
  if (open) {
    document.documentElement.dataset.screen = 'menu';
  } else {
    delete document.documentElement.dataset.screen;
  }
  menuOpen.setAttribute('aria-expanded', String(open));
};
menuOpen.addEventListener('click', () =>
  setMenu(document.documentElement.dataset.screen !== 'menu'),
);
domById('scrim', HTMLDivElement).addEventListener('click', () => setMenu(false));
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') {
    setMenu(false);
  }
  if (event.ctrlKey && event.key.toLowerCase() === 'q') {
    invoke('quit');
  }
});

export { setMenu, setTray, showStatus, statusTimer };
