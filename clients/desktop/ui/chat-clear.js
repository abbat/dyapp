import { byId as domById } from './dom.js';
import {
  clearDialog,
  clearCancel,
  clearConfirm,
  clearError,
  chatInput,
  chatMessages,
} from './elements.js';
import { createIdentifierFormatter } from './identifiers.js';
import { identityState, identityCurrent } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings } from './locale.js';
import { controller as peerNamesController } from './peer-names.js';
import { chatState } from './chat-state.js';

/** @typedef {{ peerId: string, generation: number, request: number }} ClearTarget */
const clearState = {
  /** @type {ClearTarget | null} */
  target: null,
  busy: false,
  /** @type {string | null} */
  clearedPeer: null,
};
const closeClearDialog = () => {
  if (clearDialog.open) {
    clearDialog.close();
  }
  clearDialog.hidden = true;
  clearState.target = null;
  domById('chat-clear-name', HTMLParagraphElement).textContent = '';
  domById('chat-clear-peer', HTMLElement).textContent = '';
  clearState.busy = false;
  clearCancel.disabled = false;
  clearConfirm.disabled = false;
};
/** @param {() => number} currentRequest @param {Record<string, unknown>} controller
 * @param {(call?: import('./ipc.js').Invoke) => Promise<void>} clearChat
 * @param {() => void} closeClear */
const bindClearDialog = (currentRequest, controller, clearChat, closeClear) => {
  clearDialog.addEventListener('close', () => {
    if (!clearDialog.open) {
      closeClear();
    }
  });
  clearDialog.addEventListener('cancel', (event) => {
    if (clearState.busy) {
      event.preventDefault();
    }
  });
  clearCancel.addEventListener('click', closeClear);
  domById('chat-clear', HTMLButtonElement).addEventListener('click', () => {
    if (!chatState.activeChat) {
      return;
    }
    clearState.target = {
      peerId: chatState.activeChat.peerId,
      generation: identityState.generation,
      request: currentRequest(),
    };
    domById('chat-clear-name', HTMLParagraphElement).textContent = peerNamesController.peerName(
      chatState.activeChat.peerId,
    );
    domById('chat-clear-peer', HTMLElement).textContent = chatState.activeChat.peerId;
    createIdentifierFormatter(strings)(domById('chat-clear-peer', HTMLElement));
    Object.assign(clearError, { hidden: true, textContent: '' });
    clearDialog.hidden = false;
    clearDialog.showModal();
    clearCancel.focus();
  });
  clearConfirm.addEventListener('click', () => {
    controller.chatCleared = clearChat();
  });
};
/** @param {import('./ipc.js').Invoke} call
 * @param {(peerId: string, call: import('./ipc.js').Invoke) => Promise<void>} openChat
 * @param {() => number} currentRequest @param {() => void} closeClear */
const clearConversation = async (call, openChat, currentRequest, closeClear) => {
  const target = clearState.target;
  if (!target || clearState.busy) {
    return;
  }
  const currentClear = () =>
    clearState.target === target &&
    identityCurrent(target.generation) &&
    target.request === currentRequest() &&
    chatState.activeChat?.peerId === target.peerId;
  clearState.busy = true;
  clearCancel.disabled = true;
  clearConfirm.disabled = true;
  try {
    await call('clear_chat', { peerId: target.peerId });
  } catch {
    if (!currentClear()) {
      return;
    }
    clearState.busy = false;
    clearCancel.disabled = false;
    clearConfirm.disabled = false;
    clearError.textContent = strings['chats.clearFailed'];
    clearError.hidden = false;
    return;
  }
  if (!currentClear()) {
    return;
  }
  clearState.clearedPeer = target.peerId;
  chatInput.value = '';
  chatMessages.replaceChildren();
  domById('chat-cleared', HTMLParagraphElement).hidden = false;
  closeClear();
  await openChat(target.peerId, call);
};
/** @param {(peerId: string, call: import('./ipc.js').Invoke) => Promise<void>} openChat
 * @param {() => number} currentRequest @param {Record<string, unknown>} controller */
export const chatClearOperations = (openChat, currentRequest, controller) => {
  const closeClear = () => closeClearDialog();
  const clearChat = (call = invoke) =>
    clearConversation(call, openChat, currentRequest, closeClear);
  bindClearDialog(currentRequest, controller, clearChat, closeClear);
  return { clearChat, closeClear, clearState };
};
