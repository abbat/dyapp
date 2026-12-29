import { previewAndPublish, showArea } from './app.js';
import { chatInput, chatComposeRecovery } from './elements.js';
import { chatState } from './chat-state.js';
import { identityCurrent, identityState } from './identity-state.js';
import { progress } from './ui-progress.js';

/** @type {{ peerId: string, text: string, generation: number } | null} */
let pending = null;
export const clearPublicationRecovery = () => {
  pending = null;
};

/** @param {() => Promise<void>} [preview] */
export const beginPublicationRecovery = async (preview = previewAndPublish) => {
  const chat = chatState.activeChat;
  if (chatComposeRecovery.hidden || !chat || chat.state !== 'none' || !chatInput.value) {
    return;
  }
  pending = {
    peerId: chat.peerId,
    text: chatInput.value,
    generation: identityState.generation,
  };
  chatComposeRecovery.hidden = true;
  showArea('profile-area');
  await preview();
};

/** @param {(peerId: string) => Promise<void>} open @param {(text: string) => void} status */
export const finishPublicationRecovery = async (open, status) => {
  const recovery = pending;
  pending = null;
  if (!recovery) {
    return;
  }
  const { peerId, text, generation } = recovery;
  if (
    !identityCurrent(generation) ||
    chatState.activeChat?.peerId !== peerId ||
    chatState.activeChat.state !== 'none' ||
    chatInput.value !== text
  ) {
    return;
  }
  showArea('chats-area');
  await open(peerId);
  if (
    !identityCurrent(generation) ||
    chatState.activeChat?.peerId !== peerId ||
    chatState.activeChat.state !== 'none' ||
    (chatInput.value && chatInput.value !== text)
  ) {
    return;
  }
  chatInput.value = text;
  chatInput.dispatchEvent(new Event('input', { bubbles: true }));
  await progress.composerShown;
  if (!identityCurrent(generation) || chatState.activeChat?.peerId !== peerId) {
    return;
  }
  status('');
  chatInput.focus();
};

export const publicationRecoveryPending = () => Boolean(pending);
