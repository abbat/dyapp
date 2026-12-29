import { byId as domById } from './dom.js';
import { identityState, identityCurrent } from './identity-state.js';
import { invoke } from './ipc.js';
import { locale } from './locale.js';
export const controller = {};
/** @type {Promise<void> | undefined} */
controller.privacySaved = undefined;
/** @type {Promise<string | null> | undefined} */
controller.privacyManualOpened = undefined;

const manualStatus = domById('settings-privacy-manual-status', HTMLParagraphElement);
domById('settings-privacy-manual', HTMLButtonElement).addEventListener('click', () => {
  manualStatus.hidden = true;
  const request = invoke('open_privacy_manual', { language: locale === 'ru' ? 'ru' : 'en' });
  controller.privacyManualOpened = request;
  void request.catch(() => {
    manualStatus.hidden = false;
  });
});

// Settings → Privacy: stored per identity on this device, saved on every change.
const privacyInputs = {
  sendViews: 'send-views',
  sendReadReceipts: 'send-read-receipts',
  sendTyping: 'send-typing',
  presenceMatches: 'presence-matches',
  notifications: 'message-notifications',
};
const privacyKeys = /** @type {(keyof typeof privacyInputs)[]} */ (Object.keys(privacyInputs));
const privacyError = domById('privacy-error', HTMLParagraphElement);
const noticeContent = domById('notice-content', HTMLFieldSetElement);
const noticeChoices = ['fixed', 'name', 'text'].map((value) =>
  domById(`notice-content-${value}`, HTMLInputElement),
);
/** @param {boolean} failed */
const privacyFailure = (failed) => {
  privacyError.hidden = !failed;
  domById('notifications-error', HTMLParagraphElement).hidden = !failed;
};
const showNoticeChoice = () => {
  noticeContent.disabled = !domById('message-notifications', HTMLInputElement).checked;
};
controller.showPrivacy = async (call = invoke) => {
  const generation = identityState.generation;
  try {
    const privacy = await call('privacy_settings');
    if (!identityCurrent(generation)) {
      return;
    }
    for (const key of privacyKeys) {
      domById(privacyInputs[key], HTMLInputElement).checked = privacy[key];
    }
    domById('presence-nobody', HTMLInputElement).checked = !privacy.presenceMatches;
    for (const choice of noticeChoices) {
      choice.checked = choice.value === privacy.noticeContent;
    }
    showNoticeChoice();
    privacyFailure(false);
  } catch {
    if (identityCurrent(generation)) {
      privacyFailure(true);
    }
  }
};
const savePrivacy = (call = invoke) => {
  const generation = identityState.generation;
  const content = noticeChoices.find((choice) => choice.checked)?.value;
  if (content !== 'fixed' && content !== 'name' && content !== 'text') {
    privacyFailure(true);
    return Promise.resolve();
  }
  /** @type {import('./ipc.js').Privacy} */
  const privacy = {
    sendViews: domById(privacyInputs.sendViews, HTMLInputElement).checked,
    sendReadReceipts: domById(privacyInputs.sendReadReceipts, HTMLInputElement).checked,
    sendTyping: domById(privacyInputs.sendTyping, HTMLInputElement).checked,
    presenceMatches: domById(privacyInputs.presenceMatches, HTMLInputElement).checked,
    notifications: domById(privacyInputs.notifications, HTMLInputElement).checked,
    noticeContent: content,
  };
  return call('set_privacy', { privacy }).then(
    () => {
      if (identityCurrent(generation)) {
        privacyFailure(false);
      }
    },
    () => {
      if (identityCurrent(generation)) {
        privacyFailure(true);
      }
    },
  );
};
for (const id of ['privacy', 'notifications']) {
  domById(id, HTMLElement).addEventListener('change', () => {
    showNoticeChoice();
    controller.privacySaved = savePrivacy();
  });
}

export { privacyError, savePrivacy };
