// Show the screen named by the hash in the language named by ?lang=; nothing else.
const screen = location.hash.slice(1) || 'profile';
const requestedLanguage = new URLSearchParams(location.search).get('lang');
const lang = ['ru', 'en-XA'].includes(requestedLanguage) ? requestedLanguage : 'en';
Object.assign(STRINGS.en, {
  'chat.forgetPacks': 'Forget shared packs',
  'chats.state.requestReceived': 'Message request',
  'chat.forgetPacksMessage':
    'This person will no longer be able to request sticker packs you shared before. Saved packs and messages stay.',
  'settings.reportProblem': 'Report a problem',
  'settings.collection.totalUnknown': 'total unknown',
  'linkReview.authority': 'These choices cannot approve a device or restore a revoked device.',
  'linkReview.intro': 'Choose a value for every differing field. Nothing is chosen for you.',
  'linkReview.noPublish':
    'Saving creates a local draft. Publishing edits and finishing device setup are separate actions.',
  'linkReview.preview': 'Preview chosen values',
  'linkReview.refresh': 'Load a fresh comparison',
  'linkReview.save': 'Save chosen fields',
  'linkReview.title': 'Review profile fields',
  'photos.keepErase': 'Erase',
  'photos.keepEraseTitle': 'Erase kept originals?',
  'photos.keepEraseWarning':
    'Originals that no longer fit will be erased from this computer, the longest unopened first. After 7 days the nodes no longer hold them, so they cannot be downloaded again.',
});
Object.assign(STRINGS.ru, {
  'chat.forgetPacks': 'Забыть общие наборы',
  'chats.state.requestReceived': 'Запрос на переписку',
  'chat.forgetPacksMessage':
    'Этот человек больше не сможет запросить наборы стикеров, которыми вы уже поделились. Сохранённые наборы и сообщения останутся.',
  'settings.reportProblem': 'Сообщить о проблеме',
  'settings.collection.totalUnknown': 'количество неизвестно',
  'linkReview.authority':
    'Этим выбором нельзя подтвердить устройство или вернуть доступ отозванному устройству.',
  'linkReview.intro':
    'Выберите значение для каждого различающегося поля. Ни один вариант не выбран заранее.',
  'linkReview.noPublish':
    'Сохранится местный черновик. Публикация правок и завершение настройки устройства выполняются отдельно.',
  'linkReview.preview': 'Показать выбранные значения',
  'linkReview.refresh': 'Загрузить новое сравнение',
  'linkReview.save': 'Сохранить выбранные поля',
  'linkReview.title': 'Проверьте поля анкеты',
  'photos.keepErase': 'Стереть',
  'photos.keepEraseTitle': 'Стереть сохранённые оригиналы?',
  'photos.keepEraseWarning':
    'Оригиналы, которые больше не помещаются, будут стёрты с этого компьютера, сначала те, что дольше не открывали. Через 7 дней узлы их уже не хранят, и скачать их снова не получится.',
});
const t =
  lang === 'en-XA'
    ? Object.fromEntries(
        Object.entries(STRINGS.en).map(([key, value]) => [key, window.expandPrototypeText(value)]),
      )
    : STRINGS[lang];
window.strings = t;
let shownScreen = screen;
if (
  ['chat-draft', 'chat-edit-dialog'].includes(screen) ||
  screen.startsWith('sticker-picker-') ||
  screen.startsWith('chat-sticker-') ||
  ['reaction-aggregates', 'reaction-picker', 'reaction-reactors', 'reaction-pending'].includes(
    screen,
  )
) {
  shownScreen = 'chat';
} else if (screen === 'link-review-dialog') {
  shownScreen = 'settings-account';
} else if (screen === 'photo-keep-dialog') {
  shownScreen = 'settings-photos';
} else if (screen.startsWith('profile-recovery-')) {
  shownScreen = 'profile-hidden';
} else if (screen === 'profile-goal-dialog') {
  shownScreen = 'profile';
}
const has = (el, name) =>
  el.dataset[name].split(' ').some((state) => state === shownScreen || state === screen);
document.documentElement.lang = lang;
document.documentElement.dataset.screen = screen;
document.documentElement.dataset.theme =
  screen === 'profile-dark' ? 'dark' : new URLSearchParams(location.search).get('theme') || 'light';
document.documentElement.dataset.textScale =
  new URLSearchParams(location.search).get('textScale') || '100';
for (const el of document.querySelectorAll('[data-on]')) {
  el.hidden = !has(el, 'on');
}
for (const el of document.querySelectorAll('[data-off]')) {
  el.hidden = has(el, 'off');
}
const shell = document.querySelector('.shell');
shell.toggleAttribute('data-chat-open', !document.getElementById('chat').hidden);
const chatMore = document.getElementById('chat-more');
chatMore.setAttribute('aria-expanded', String(screen === 'chat-menu'));
chatMore.addEventListener('click', () => {
  location.hash = screen === 'chat-menu' ? 'chat' : 'chat-menu';
});
for (const el of document.querySelectorAll('[data-current]')) {
  if (has(el, 'current')) {
    el.setAttribute('aria-current', 'page');
  }
}
for (const el of document.querySelectorAll('[data-disabled]')) {
  el.disabled = has(el, 'disabled');
}
for (const el of document.querySelectorAll('[data-checked]')) {
  el.checked = has(el, 'checked');
}
for (const el of document.querySelectorAll('[data-t]')) {
  el.textContent = t[el.dataset.t] ?? `?${el.dataset.t}`;
}
for (const el of document.querySelectorAll('[data-tv]')) {
  el.value = t[el.dataset.tv];
}
for (const el of document.querySelectorAll('[data-ta]')) {
  el.setAttribute('aria-label', t[el.dataset.ta]);
}
for (const el of document.querySelectorAll('[data-tp]')) {
  el.placeholder = t[el.dataset.tp];
}
for (const el of document.querySelectorAll('[data-tt]')) {
  el.title = t[el.dataset.tt];
}
for (const badge of document.querySelectorAll('.badge')) {
  badge.classList.toggle('single', /^\d$/u.test(badge.textContent.trim()));
}
for (const count of document.querySelectorAll('.settings-count')) {
  const opener = count.closest('[data-settings-open]');
  const label = opener.querySelector('[data-t]').textContent;
  opener.setAttribute('aria-label', `${label}: ${count.textContent}`);
}
const draft = document.getElementById('chat-input');
const send = document.getElementById('chat-send');
const updateSend = () => {
  send.hidden = !draft.value.trim();
  send.disabled = draft.disabled || send.hidden;
};
if (screen === 'chat-draft') {
  draft.value = t['chat.m1'];
}
draft.addEventListener('input', updateSend);
updateSend();
document.getElementById('chat-stickers').addEventListener('click', () => {
  location.hash = 'sticker-picker-ready';
});
for (const control of document.querySelectorAll('[role=switch]')) {
  control.addEventListener('change', () =>
    control.setAttribute('aria-checked', String(control.checked)),
  );
}
document
  .querySelectorAll(
    '[data-on="chat-edit-dialog"] [data-go], [data-on="photo-keep-dialog"] [data-go], [data-on="link-review-dialog"] [data-go]',
  )
  .forEach((button) => {
    button.addEventListener('click', () => {
      location.hash = button.dataset.go;
    });
  });
window.addEventListener('hashchange', () => location.reload());
document.title = `${t['app.name']} — ${screen}`;
if (screen === 'device-send-error') {
  document.getElementById('device-code').value = document.getElementById('link-code').textContent;
}
if (['stickers-remove-dialog', 'stickers-remove-unreadable'].includes(screen)) {
  document.getElementById('sticker-remove-cancel').focus();
}
if (screen.startsWith('profile-recovery-')) {
  // Publish readiness during setup so the native load observer can wait for the fixture.
  window.searchRecoveryReady = import('./search-recovery-fixture.js').then((module) =>
    module.showSearchRecoveryFixture(),
  );
}
