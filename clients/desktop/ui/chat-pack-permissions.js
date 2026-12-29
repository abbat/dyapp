import { chatState } from './chat-state.js';
import { byId } from './dom.js';
import { identityCurrent, identityState } from './identity-state.js';
import { invoke } from './ipc.js';

const dialog = byId('chat-forget-packs-dialog', HTMLDialogElement);
const contact = byId('chat-forget-packs-title', HTMLHeadingElement);
const error = byId('chat-forget-packs-error', HTMLParagraphElement);
const confirm = byId('chat-forget-packs-confirm', HTMLButtonElement);
const cancel = byId('chat-forget-packs-cancel', HTMLButtonElement);
const launch = byId('chat-forget-packs', HTMLButtonElement);

/** @type {{ peerId: string, generation: number } | null} */
let target = null;

export const closePackPermissions = () => {
  target = null;
  dialog.close();
};

launch.addEventListener('click', () => {
  const peerId = chatState.activeChat?.peerId;
  if (!peerId || dialog.open) {
    return;
  }
  target = { peerId, generation: identityState.generation };
  contact.textContent = byId('chat-peer', HTMLHeadingElement).textContent;
  error.hidden = true;
  confirm.disabled = false;
  cancel.disabled = false;
  dialog.showModal();
  cancel.focus();
});

cancel.addEventListener('click', closePackPermissions);
dialog.addEventListener('cancel', (event) => {
  event.preventDefault();
  if (!confirm.disabled) {
    closePackPermissions();
  }
});
confirm.addEventListener('click', async () => {
  const opening = target;
  if (!opening || confirm.disabled || !identityCurrent(opening.generation)) {
    return;
  }
  if (chatState.activeChat?.peerId !== opening.peerId) {
    return;
  }
  confirm.disabled = true;
  cancel.disabled = true;
  error.hidden = true;
  try {
    await invoke('forget_shared_sticker_packs', { peerId: opening.peerId });
    if (target === opening) {
      closePackPermissions();
    }
  } catch {
    if (target !== opening) {
      return;
    }
    confirm.disabled = false;
    cancel.disabled = false;
    error.hidden = false;
    cancel.focus();
  }
});
