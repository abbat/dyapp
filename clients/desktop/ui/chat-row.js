import { who, peerContent, peerLabel } from './app.js';
import { profileCardText } from './chats-share.js';
import { chatTime } from './formatting.js';
import { strings } from './locale.js';
import { controller as stickersController } from './stickers.js';

/** @param {import('./chat-state.js').ChatPreviewBody} body */
const chatContentPreview = (body) => {
  switch (body.kind) {
    case 'empty':
      return strings['chats.noMessages'];
    case 'deleted':
      return strings['chats.deleted'];
    case 'photo':
      return strings['chats.photo'];
    case 'sticker':
      return stickersController.stickerMessageText(body);
    case 'reaction':
      return `${body.emoji} ${strings['reaction.picker']}`;
    case 'profile':
      return profileCardText(body.peerId);
    case 'text':
      return body.text;
  }
};
/** @param {import('./chat-state.js').ChatListPreview} preview */
const chatPreview = (preview) => {
  const prefix = preview.forwarded ? `${strings['chats.forwarded']} · ` : '';
  return `${prefix}${chatContentPreview(preview.body)}`;
};
/** @param {HTMLSpanElement} badge @param {number} count */
export const setBadgeCount = (badge, count) => {
  badge.textContent = String(count);
  badge.classList.toggle('single', badge.textContent.length === 1);
};
/** @param {import('./chat-state.js').ChatRow} row @param {() => void} onOpen */
export const chatRow = (row, onOpen) => {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'list-button';
  button.dataset.peerId = row.peerId;
  const [avatar] = who(button, row.peerId, '', '');
  const content = document.createElement('span');
  content.className = 'grow';
  const primary = document.createElement('span');
  primary.className = 'chat-primary';
  const name = document.createElement('b');
  peerLabel(name, row.peerId, false);
  name.append(peerContent(row.peerId));
  primary.append(name);
  if (row.state === 'requestReceived') {
    const marker = document.createElement('span');
    marker.className = 'status-lozenge';
    marker.textContent = strings['chats.state.requestReceived'];
    primary.append(marker);
  }
  content.append(primary);
  const secondaryText = [
    row.activeRecently ? strings['chats.active'] : '',
    row.muted ? strings['chats.muted'] : '',
  ]
    .filter(Boolean)
    .join(' · ');
  if (secondaryText) {
    const secondary = document.createElement('span');
    secondary.className = 'caption chat-secondary';
    secondary.textContent = secondaryText;
    content.append(secondary);
  }
  const preview = document.createElement('span');
  preview.className = 'caption chat-preview';
  preview.textContent = chatPreview(row.preview);
  content.append(preview);
  const meta = document.createElement('span');
  meta.className = 'meta';
  const time = document.createElement('span');
  time.className = 'caption';
  time.textContent = chatTime(row.preview);
  meta.append(time);
  if (row.unreadCount) {
    const unread = document.createElement('span');
    unread.className = 'badge';
    setBadgeCount(unread, row.unreadCount);
    unread.setAttribute('aria-label', `${strings['chats.unread']}: ${row.unreadCount}`);
    meta.append(document.createElement('br'), unread);
  }
  button.append(avatar, content, meta);
  button.addEventListener('click', onOpen);
  return button;
};
