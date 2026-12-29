import { strings } from './locale.js';

/** @type {Record<string, string>} */
const failureKeys = {
  ownUnpublished: 'chats.ownUnpublished',
  unpublished: 'chats.unpublished',
  deviceUnlisted: 'chats.deviceUnlisted',
  notConnected: 'chats.notConnected',
  checkClock: 'chats.checkClock',
  peerUnavailable: 'chats.peerUnavailable',
};
/** @param {string} error */
export const chatTextFailure = (error) => {
  if (Object.hasOwn(failureKeys, error)) {
    return strings[failureKeys[error]];
  }
  // The peer's unlike landed after this chat was drawn.
  if (error.endsWith('chat is closed')) {
    return strings['chats.closedNotice'];
  }
  return strings['chats.sendFailed'];
};
