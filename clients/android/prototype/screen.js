// Show the screen named by the hash in the language and theme named by the query; nothing else.
const query = new URLSearchParams(location.search);
const screen = location.hash.slice(1) || 'profile';
const lang = query.get('lang') === 'ru' ? 'ru' : 'en';
const t = STRINGS[lang];
const shown = [
  'chat-photo-draft',
  'chat-block-dialog',
  'sticker-picker-ready',
  'stickers-ready',
  'stickers-remove-dialog',
].includes(screen)
  ? 'chat'
  : screen === 'media-cache-confirm'
    ? 'settings-photos'
    : screen.startsWith('search-recovery-')
      ? 'profile-hidden'
      : screen.startsWith('update-notice-permission-')
        ? 'settings-about'
        : screen.startsWith('update-notice-')
          ? 'profile'
          : /^(devices|owner)-/.test(screen)
            ? 'settings-devices'
            : ['identity-durability-dialog', 'photo-remove-dialog'].includes(screen)
              ? 'profile'
              : screen;
const base = screen.startsWith('profile-safety-')
  ? 'profile-safety'
  : screen.startsWith('profile-share-')
    ? 'profile-view'
    : shown;
const has = (el, name) =>
  el.dataset[name].split(' ').some((state) => state === screen || state === base);
document.documentElement.lang = lang;
document.documentElement.dataset.screen = screen;
document.documentElement.dataset.theme = query.get('theme') === 'dark' ? 'dark' : 'light';
for (const el of document.querySelectorAll('[data-on]')) el.hidden = !has(el, 'on');
for (const el of document.querySelectorAll('[data-off]')) el.hidden = has(el, 'off');
for (const el of document.querySelectorAll('[data-current]'))
  if (has(el, 'current')) el.setAttribute('aria-current', 'page');
for (const el of document.querySelectorAll('[data-disabled]')) el.disabled = has(el, 'disabled');
for (const el of document.querySelectorAll('[data-checked]')) el.checked = has(el, 'checked');
for (const el of document.querySelectorAll('[data-t]'))
  el.textContent = t[el.dataset.t] ?? `?${el.dataset.t}`;
for (const el of document.querySelectorAll('[data-tv]')) el.value = t[el.dataset.tv];
for (const el of document.querySelectorAll('[data-ta]'))
  el.setAttribute('aria-label', t[el.dataset.ta]);
for (const el of document.querySelectorAll('[data-tp]')) el.placeholder = t[el.dataset.tp];
for (const control of document.querySelectorAll('[role="switch"]'))
  control.addEventListener('change', () =>
    control.setAttribute('aria-checked', String(control.checked)),
  );
if (screen === 'receive-network')
  document.getElementById('check-connection').dataset.go = 'receive-network-ready';
if (screen === 'link-receive-wizard-intro')
  document.getElementById('link-receive-back').dataset.go = 'profile';
for (const control of document.querySelectorAll('[data-go]'))
  control.addEventListener('click', () => {
    location.hash = control.dataset.go;
  });
window.addEventListener('hashchange', () => location.reload());
document.title = `${t['app.name']} — ${screen}`;
