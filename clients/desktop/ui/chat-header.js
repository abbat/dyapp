import { byId as domById } from './dom.js';
import { setAvatarPhoto } from './chat-photos.js';
import { chatState } from './chat-state.js';
import { identityCurrent, identityState } from './identity-state.js';
import { shortPeerId } from './peer-labels.js';
import { controller as peerNamesController } from './peer-names.js';
import { controller as peerPhotosController } from './peer-photos.js';

/** @param {string} peerId @param {number} request @param {() => number} currentRequest @param {import('./ipc.js').Invoke} call */
export const showHeaderAvatar = async (peerId, request, currentRequest, call) => {
  const avatar = domById('chat-peer-avatar', HTMLElement);
  avatar.textContent = shortPeerId(peerId).slice(1, 3);
  const candidate = document.createElement('span');
  candidate.className = 'avatar';
  const generation = identityState.generation;
  const hash = peerNamesController.peerPhoto(peerId);
  await peerPhotosController.showCardPhotos(
    [{ draft: { photos: hash ? [hash] : [] } }],
    [candidate],
    call,
  );
  if (
    identityCurrent(generation) &&
    request === currentRequest() &&
    chatState.activeChat?.peerId === peerId
  ) {
    setAvatarPhoto(avatar, candidate.querySelector('canvas'));
  }
};
