import { byId as domById } from './dom.js';
import { chatState } from './chat-state.js';
import { renderChatRows, visibleChatRows, openChat } from './chats-ui.js';
import { identityState, identityCurrent } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings } from './locale.js';
import { shortPeerId } from './peer-labels.js';
export const controller = {};
/** @type {Promise<void> | undefined} */
controller.chatRenamed = undefined;

// Contact names: the page's copy of each peer's local or public name, and the dialog that sets the
// local one. A public name is the peer's own claim, so it always shows its mark and short Peer ID.
/** @type {Map<string, import('./ipc.js').PeerName>} */
const peerNames = new Map();
/** @param {string} id @param {boolean} [withId] */
controller.peerName = (id, withId = true) => {
  const short = shortPeerId(id);
  const entry = peerNames.get(id);
  if (!entry?.name) {
    return short;
  }
  if (entry.verified === null || !withId) {
    return entry.name;
  }
  const mark = strings[entry.verified ? 'peer.verified' : 'peer.unverified'];
  return `${entry.name} · ${mark} · ${short}`;
};
/** @param {boolean} verified */
const verificationMark = (verified) => {
  const meaning = strings[verified ? 'peer.verified' : 'peer.unverified'];
  const mark = document.createElement('span');
  mark.className = 'verification-mark';
  mark.dataset.verified = String(verified);
  mark.tabIndex = 0;
  mark.setAttribute('role', 'img');
  mark.setAttribute('aria-label', meaning);
  mark.title = `${meaning}. ${strings['view.safety.compare']}`;
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', verified ? '#i-shield-check' : '#i-shield-question');
  svg.append(use);
  mark.append(svg);
  return mark;
};
/** @param {string} id @param {boolean} [withId] */
controller.peerLabelContent = (id, withId = true) => {
  const fragment = document.createDocumentFragment();
  const entry = peerNames.get(id);
  if (!entry?.name) {
    fragment.append(document.createTextNode(shortPeerId(id)));
    return fragment;
  }
  if (entry.verified === null || !withId) {
    fragment.append(document.createTextNode(entry.name));
    return fragment;
  }
  fragment.append(
    document.createTextNode(`${entry.name} · `),
    verificationMark(entry.verified),
    document.createTextNode(` · ${shortPeerId(id)}`),
  );
  return fragment;
};
/** @param {HTMLElement} element @param {string} id */
controller.renderPeerLabel = (element, id) => {
  Object.assign(element.dataset, { peerId: id });
  element.title = id;
  element.replaceChildren(controller.peerLabelContent(id));
};
/** @param {string} id */
controller.peerPhoto = (id) => peerNames.get(id)?.photo;
// Match the native contact_names limit in chats/names.rs.
const CONTACT_NAME_BATCH = 256;
// A failed read keeps the last names: every peer still shows at least its short Peer ID.
/** @param {import('./ipc.js').Invoke} call @param {string[]} peerIds */
const loadPeerNames = async (peerIds, call) => {
  const generation = identityState.generation;
  try {
    for (let start = 0; start < peerIds.length; start += CONTACT_NAME_BATCH) {
      const names = await call('contact_names', {
        peerIds: peerIds.slice(start, start + CONTACT_NAME_BATCH),
      });
      if (!identityCurrent(generation) || !Array.isArray(names)) {
        return;
      }
      for (const entry of names) {
        peerNames.set(entry.peerId, entry);
      }
    }
  } catch {
    /* the page falls back to the short Peer ID */
  }
};
document.addEventListener('dyapp:identity-change', () => peerNames.clear());

const renameDialog = domById('chat-rename-dialog', HTMLDialogElement);
const renameInput = domById('chat-rename-input', HTMLInputElement);
const renameError = domById('chat-rename-error', HTMLParagraphElement);
const renameSave = domById('chat-rename-save', HTMLButtonElement);
/** @type {{ peerId: string, generation: number } | null} */
let renameTarget = null;
const closeRename = () => {
  if (renameDialog.open) {
    renameDialog.close();
  }
  renameDialog.hidden = true;
  renameTarget = null;
  renameSave.disabled = false;
};
renameDialog.addEventListener('close', () => {
  if (!renameDialog.open) {
    closeRename();
  }
});
domById('chat-rename-cancel', HTMLButtonElement).addEventListener('click', closeRename);
domById('chat-rename', HTMLButtonElement).addEventListener('click', () => {
  if (!chatState.activeChat) {
    return;
  }
  const { peerId } = chatState.activeChat;
  const entry = peerNames.get(peerId);
  renameTarget = { peerId, generation: identityState.generation };
  renameInput.value = entry?.verified === null ? entry.name : '';
  renameError.hidden = true;
  renameDialog.hidden = false;
  renameDialog.showModal();
  renameInput.focus();
});
const saveRename = async (call = invoke) => {
  const target = renameTarget;
  if (!target) {
    return;
  }
  const { peerId, generation } = target;
  renameSave.disabled = true;
  renameError.hidden = true;
  try {
    await call('set_contact_name', { peerId, name: renameInput.value });
  } catch (error) {
    if (renameTarget !== target) {
      return;
    }
    renameSave.disabled = false;
    renameError.textContent =
      String(error) === 'invalidName'
        ? strings['chats.renameInvalid']
        : strings['chats.renameFailed'];
    renameError.hidden = false;
    return;
  }
  if (renameTarget === target) {
    closeRename();
  }
  await loadPeerNames([peerId], call);
  if (!identityCurrent(generation)) {
    return;
  }
  renderChatRows(visibleChatRows);
  if (chatState.activeChat?.peerId === peerId) {
    await openChat(peerId, call);
  }
};
domById('chat-rename-form', HTMLFormElement).addEventListener('submit', (event) => {
  event.preventDefault();
  controller.chatRenamed = saveRename();
});
controller.uiSmokeRename = Object.freeze({ saveRename });

export { closeRename, loadPeerNames, peerNames };
