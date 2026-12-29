import { copy, outcomes, sampleNumber } from './safety-data.js';

export let safetyFixture = null;

const template = `
  <div class="backbar">
    <button type="button" class="icon-btn" id="contact-safety-back">
      <svg aria-hidden="true" class="icon"><use href="#i-back"/></svg>
    </button>
    <h1 class="title" id="contact-safety-title"></h1>
  </div>
  <p id="contact-safety-contact"></p>
  <p class="notice" id="contact-safety-status" role="status" tabindex="-1"></p>
  <p id="contact-safety-verification"></p>
  <div id="contact-safety-number" class="safety-number"></div>
  <div id="contact-safety-qr" class="safety-qr" role="img"></div>
  <div id="contact-safety-actions" class="actions"></div>
`;

export const installSafetyFixture = (strings, screen) => {
  const prefix = 'profile-safety-';
  const page = new URL(location.href);
  document.getElementById('view-safety').addEventListener('click', () => {
    page.searchParams.set('safety-from', screen);
    page.hash = 'profile-safety-ready';
    location.assign(page.href);
  });
  if (!screen.startsWith(prefix)) {
    return;
  }
  const panel = document.getElementById('profile-safety');
  panel.innerHTML = template;
  const find = (name) => panel.querySelector(`#contact-safety-${name}`);
  const back = find('back');
  const status = find('status');
  const verification = find('verification');
  const number = find('number');
  const qr = find('qr');
  const actions = find('actions');
  const text = copy[document.documentElement.lang];
  let stage = screen.slice(prefix.length);
  let verified = stage === 'verified';
  let confirmations = 0;

  back.setAttribute('aria-label', text.back);
  const from = page.searchParams.get('safety-from');
  page.searchParams.delete('safety-from');
  page.hash = from === 'profile-view-match' ? from : 'profile-view';
  back.addEventListener('click', () => location.assign(page.href));
  find('title').textContent = text.title;
  find('contact').textContent = strings['view.name'];
  number.textContent = sampleNumber;
  qr.setAttribute('aria-label', text.qr);

  const button = (id, label, action, style = '') => {
    const control = document.createElement('button');
    control.type = 'button';
    control.id = `contact-safety-${id}`;
    control.className = ['btn', style].filter(Boolean).join(' ');
    control.textContent = label;
    control.addEventListener('click', action);
    actions.append(control);
  };

  const update = (next) => {
    stage = next;
    render();
    (status.hidden ? verification : status).focus();
  };
  verification.tabIndex = -1;

  // Tests inject named native completions. A completion can only finish its current operation.
  const complete = (next) => {
    if (!outcomes[stage]?.includes(next)) {
      return;
    }
    if (next === 'verified') {
      verified = true;
    }
    update(next);
  };
  const changedDevices = () => {
    if (!verified) {
      return;
    }
    verified = false;
    update('device-changed');
  };
  const mark = () => {
    if (stage !== 'compare') {
      return;
    }
    confirmations++;
    update('verifying');
  };
  const removeMark = () => {
    if (!verified) {
      return;
    }
    verified = false;
    update('unverified');
  };
  const begin = (next) => {
    update(next);
    if (next === 'loading') {
      queueMicrotask(() => complete('ready'));
    }
    if (next === 'copying') {
      queueMicrotask(() => complete('copied'));
    }
  };

  const render = () => {
    const reading = ['loading', 'read-error'].includes(stage);
    const busy = stage in outcomes;
    const confirming = stage === 'compare';
    const newDevice = stage === 'device-changed';
    number.hidden = qr.hidden = reading || confirming || newDevice;
    verification.hidden = reading;
    verification.textContent =
      strings[verified ? 'view.safety.verified' : 'view.safety.unverified'];
    status.textContent =
      text[stage] ??
      {
        ready: strings['view.safety.compare'],
        compare: strings['verify.text'],
        verified: strings['view.safety.confirm.done'],
      }[stage] ??
      '';
    status.hidden = !status.textContent;
    status.classList.toggle('error', /error|invalid|foreign/u.test(stage));
    status.classList.toggle('warn', newDevice);
    panel.dataset.safetyStage = stage;
    actions.replaceChildren();
    if (busy) {
      return;
    }

    if (stage === 'read-error') {
      button('retry', strings['action.retry'], () => begin('loading'), 'filled');
    } else if (confirming) {
      button('cancel', strings['action.cancel'], () => update('ready'), 'text');
      button('confirm', strings['verify.action'], mark, 'filled');
    } else if (newDevice) {
      button('acknowledge', strings['chats.newDevice.ack'], () => update('acknowledged'));
    } else {
      button('copy', strings['view.safety.copy'], () => begin('copying'));
      button('scan', text.image, () => begin('scanning'));
      if (verified) {
        button('unverify', strings['view.safety.unverify'], removeMark, 'text');
      } else {
        button('compare', strings['view.safety.confirm.action'], () => update('compare'), 'filled');
      }
    }
  };

  safetyFixture = {
    complete,
    changedDevices,
    get stage() {
      return stage;
    },
    get verified() {
      return verified;
    },
    get confirmations() {
      return confirmations;
    },
  };
  render();
};
