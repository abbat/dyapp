import { byId as domById, query as domQuery } from './dom.js';
import { strings } from './locale.js';
import { shortPeerId } from './peer-labels.js';

const header = domById('sidebar-identity', HTMLDivElement);
const avatar = domQuery(header, '.avatar', HTMLButtonElement);
const profileName = domById('sidebar-profile-name', HTMLDivElement);

/** @param {string} name */
export const showSidebarProfile = (name) => {
  profileName.textContent = name || strings['profile.unnamed'];
};

/** @param {string} peerId */
export const showSidebarAvatar = (peerId) => {
  showSidebarProfile('');
  const letters = domQuery(avatar, '[data-avatar-letters]', HTMLSpanElement);
  letters.textContent = shortPeerId(peerId).slice(1, 3);
  avatar.setAttribute('aria-label', [letters.textContent, avatar.title].filter(Boolean).join(': '));
};
