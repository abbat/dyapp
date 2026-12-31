import { controller as chatsShareController } from './chats-share.js';
import { controller as chatsUiController } from './chats-ui.js';
import { deliveryMarker } from './delivery-marker.js';
import { chatClock } from './formatting.js';
import { identityState } from './identity-state.js';
import { messageMenu } from './message-menu.js';
import { strings } from './locale.js';
import { controller as peerNamesController } from './peer-names.js';
import { controller as reactionsUiController } from './reactions-ui.js';
import { controller as stickerMessagesController } from './sticker-messages.js';
import { controller as stickerRequestsController } from './sticker-requests.js';
import { controller as stickersController } from './stickers.js';
export const controller = {};

// Message rows use the chat controller's explicitly imported rendering helpers.
/**
 * @param {HTMLDivElement | HTMLParagraphElement} item
 * @param {import('./chat-state.js').ChatMessage} message
 * @param {string} peerId
 * @param {import('./chat-state.js').ChatHistory} history
 * @param {import('./ipc.js').Invoke} call
 * @param {boolean} showAuthor
 */
function appendMessageBody(item, message, peerId, history, call, showAuthor) {
  const sticker = message.sticker && !message.deleted;
  if (showAuthor && message.author !== identityState.current?.peerId) {
    const label = document.createElement('b');
    label.append(peerNamesController.peerLabelContent(peerId));
    if (sticker) {
      item.append(label);
    } else {
      item.append(label, document.createTextNode(': '));
    }
  }
  const body = document.createElement('span');
  body.textContent = messageText(message);
  if (message.forwarded && !message.deleted) {
    const forwarded = document.createElement('span');
    forwarded.className = 'caption';
    forwarded.textContent = `${strings['chats.forwarded']} · `;
    item.append(forwarded);
  }
  item.append(messageContent(message, peerId, history, call, body));
  if (sticker && message.author === peerId && history.state === 'open') {
    item.append(stickerRequestsController.stickerRequests.controls(message, peerId, call));
  }
}

/** @param {import('./chat-state.js').ChatMessage} message */
function messageText(message) {
  if (message.deleted) {
    return strings['chats.deleted'];
  }
  if (message.sticker) {
    return stickersController.stickerMessageText(message.sticker);
  }
  return message.text || '';
}

/**
 * @param {HTMLSpanElement} body
 * @param {import('./chat-state.js').ChatMessage} message
 * @param {string} peerId
 * @param {import('./chat-state.js').ChatHistory} history
 * @param {import('./ipc.js').Invoke} call
 */
function messageContent(message, peerId, history, call, body) {
  const { photoBubble } = chatsUiController.chatMessageHelpers;
  if (message.photo) {
    return photoBubble(
      message,
      peerId,
      message.author !== identityState.current?.peerId && history.state !== 'open',
      call,
    );
  }
  if (message.sticker && !message.deleted) {
    return stickerMessagesController.stickerMessages.bubble(message, peerId, call);
  }
  if (message.sharedPeer && !message.deleted) {
    return chatsShareController.profileCard(message.sharedPeer, call);
  }
  return body;
}

/**
 * @param {HTMLDivElement | HTMLParagraphElement} item
 * @param {import('./chat-state.js').ChatMessage} message
 */
function appendMessageMetadata(item, message) {
  const hosts = message.deleted ? [] : message.linkHosts || [];
  if (hosts.length > 0) {
    const host = document.createElement('span');
    host.className = 'caption';
    host.textContent = ` · ${strings['chats.linkHost']}: ${hosts.join(', ')}`;
    item.append(host);
  }
  const status = message.read && !message.edited && !message.deleted ? 'read' : message.delivery;
  if (message.author === identityState.current?.peerId && status) {
    item.append(document.createTextNode(' '), deliveryMarker(status));
  }
  if (message.edited && !message.deleted) {
    const edited = document.createElement('span');
    edited.className = 'caption';
    edited.textContent = ` (${strings['chats.edited']})`;
    item.append(edited);
  }
}

/**
 * @param {HTMLDivElement | HTMLParagraphElement} item
 * @param {import('./chat-state.js').ChatMessage} message
 */
function appendMessageTime(item, message) {
  const time = chatClock(message);
  if (time && message.sentAtMs !== null) {
    const stamp = document.createElement('time');
    stamp.className = 'caption';
    stamp.dateTime = new Date(message.sentAtMs).toISOString();
    stamp.textContent = time;
    item.append(document.createTextNode(' '), stamp);
  }
}

/**
 * @param {import('./chat-state.js').ChatMessage} message
 * @param {string} peerId
 * @param {import('./chat-state.js').ChatHistory} history
 * @param {import('./ipc.js').Invoke} call
 * @param {boolean} [showAuthor]
 */
controller.chatMessage = (message, peerId, history, call, showAuthor = true) => {
  if (!identityState.current) {
    throw new Error('Message row requires an open identity');
  }
  const sticker = message.sticker && !message.deleted;
  const item = document.createElement(sticker ? 'div' : 'p');
  item.className = sticker ? 'sticker-message' : 'msg';
  if (message.author === identityState.current?.peerId) {
    item.classList.add('out');
  }
  if (message.deleted) {
    item.classList.add('deleted');
  }
  appendMessageBody(item, message, peerId, history, call, showAuthor);
  appendMessageMetadata(item, message);
  messageMenu(item, message, history);
  reactionsUiController.reactions(item, message, peerId, history, call);
  appendMessageTime(item, message);
  return item;
};

const groupWindowMs = 15 * 60 * 1000;
/** @param {number} timestamp */
const dayKey = (timestamp) => {
  const date = new Date(timestamp);
  return `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
};
/** @param {number} timestamp */
const daySeparator = (timestamp) => {
  const separator = document.createElement('time');
  separator.className = 'day';
  separator.dateTime = new Date(timestamp).toISOString();
  separator.textContent = new Intl.DateTimeFormat(document.documentElement.lang, {
    dateStyle: 'medium',
  }).format(new Date(timestamp));
  return separator;
};
/** @param {import('./chat-state.js').ChatMessage | null} previous @param {import('./chat-state.js').ChatMessage} message */
const sameGroup = (previous, message) => {
  if (!previous || previous.author !== message.author) {
    return false;
  }
  if (previous.sentAtMs == null || message.sentAtMs == null) {
    return false;
  }
  const elapsed = message.sentAtMs - previous.sentAtMs;
  return (
    elapsed >= 0 &&
    elapsed <= groupWindowMs &&
    dayKey(previous.sentAtMs) === dayKey(message.sentAtMs)
  );
};
/**
 * @param {import('./chat-state.js').ChatMessage[]} messages
 * @param {string} peerId
 * @param {import('./chat-state.js').ChatHistory} history
 * @param {import('./ipc.js').Invoke} call
 */
controller.chatMessages = (messages, peerId, history, call) => {
  /** @type {(HTMLDivElement | HTMLTimeElement)[]} */
  const nodes = [];
  /** @type {HTMLDivElement | null} */
  let group = null;
  /** @type {import('./chat-state.js').ChatMessage | null} */
  let previous = null;
  let day = null;
  for (const message of messages) {
    const currentDay = message.sentAtMs == null ? null : dayKey(message.sentAtMs);
    if (currentDay && currentDay !== day) {
      nodes.push(daySeparator(/** @type {number} */ (message.sentAtMs)));
      day = currentDay;
      group = null;
      previous = null;
    }
    const fresh = !group || !sameGroup(previous, message);
    if (fresh) {
      group = document.createElement('div');
      group.className = 'message-group';
      nodes.push(group);
    }
    group?.append(controller.chatMessage(message, peerId, history, call, fresh));
    previous = message;
  }
  return nodes;
};
