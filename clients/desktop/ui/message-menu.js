import { controller as chatsUiController } from './chats-ui.js';
import { identityState } from './identity-state.js';
import { strings } from './locale.js';

let sequence = 0;
/** @type {{ menu: HTMLSpanElement, more: HTMLButtonElement } | null} */
let active = null;

const closeActive = (restoreFocus = false) => {
  if (!active) {
    return;
  }
  const current = active;
  active = null;
  current.menu.hidden = true;
  current.more.setAttribute('aria-expanded', 'false');
  if (restoreFocus) {
    current.more.focus();
  }
};

/** @param {HTMLSpanElement} menu */
const items = (menu) =>
  [...menu.querySelectorAll('button')].filter(
    (item) => item.getAttribute('role') === 'menuitem' && !item.hidden && !item.disabled,
  );

/** @param {HTMLSpanElement} menu @param {HTMLButtonElement} more @param {boolean} [last] */
const openMenu = (menu, more, last = false) => {
  closeActive();
  active = { menu, more };
  menu.hidden = false;
  more.setAttribute('aria-expanded', 'true');
  const available = items(menu);
  available.at(last ? -1 : 0)?.focus();
};

/** @param {HTMLSpanElement} menu @param {string} label @param {() => void} callback */
const action = (menu, label, callback) => {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'btn quiet';
  button.setAttribute('role', 'menuitem');
  button.tabIndex = -1;
  button.textContent = label;
  button.addEventListener('click', () => {
    closeActive(true);
    callback();
  });
  menu.append(button);
};

/** @param {HTMLSpanElement} menu @param {HTMLButtonElement} more */
const bindKeyboard = (menu, more) => {
  more.addEventListener('keydown', (event) => {
    if (!['ArrowDown', 'ArrowUp'].includes(event.key)) {
      return;
    }
    event.preventDefault();
    openMenu(menu, more, event.key === 'ArrowUp');
  });
  menu.addEventListener('keydown', (event) => {
    if (event.key === 'Tab') {
      closeActive(true);
      return;
    }
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
      return;
    }
    const available = items(menu);
    const current = available.indexOf(/** @type {HTMLButtonElement} */ (document.activeElement));
    let next = event.key === 'End' ? available.length - 1 : 0;
    if (event.key === 'ArrowDown') {
      next = (current + 1) % available.length;
    }
    if (event.key === 'ArrowUp') {
      next = (current - 1 + available.length) % available.length;
    }
    event.preventDefault();
    available[next]?.focus();
  });
};

document.addEventListener('click', (event) => {
  if (
    active &&
    event.target instanceof Node &&
    !active.menu.parentElement?.contains(event.target)
  ) {
    closeActive();
  }
});
document.addEventListener('keydown', (event) => {
  if (event.key !== 'Escape' || !active) {
    return;
  }
  event.preventDefault();
  event.stopImmediatePropagation();
  closeActive(true);
});
document.addEventListener('dyapp:area-change', () => closeActive());
document.addEventListener('dyapp:identity-change', () => closeActive());

/**
 * @param {HTMLDivElement | HTMLParagraphElement} item
 * @param {import('./chat-state.js').ChatMessage} message
 * @param {import('./chat-state.js').ChatHistory} history
 */
export const messageMenu = (item, message, history) => {
  const { openEdit, openDelete, openForward } = chatsUiController.chatMessageHelpers;
  /** @type {[string, () => void][]} */
  const actions = [];
  const own = message.author === identityState.current?.peerId;
  const sticker = message.sticker && !message.deleted;
  if (own && !message.deleted && !message.photo && !message.sticker && history.state !== 'closed') {
    actions.push([strings['chats.edit'], () => openEdit(message)]);
    actions.push([strings['chats.delete'], () => openDelete(message)]);
  }
  if (sticker && own && history.state !== 'closed') {
    actions.push([strings['chats.delete'], () => openDelete(message)]);
  }
  if (!message.deleted && message.text) {
    actions.push([strings['chats.forward'], () => openForward(message)]);
  }
  if (actions.length === 0) {
    return;
  }

  sequence += 1;
  const more = document.createElement('button');
  more.type = 'button';
  more.className = 'btn quiet message-more';
  more.id = `message-more-${sequence}`;
  more.textContent = '⋯';
  more.title = strings['chats.more'];
  more.setAttribute('aria-label', strings['chats.more']);
  more.setAttribute('aria-haspopup', 'menu');
  more.setAttribute('aria-expanded', 'false');
  more.setAttribute('aria-controls', `message-menu-${sequence}`);
  const menu = document.createElement('span');
  menu.className = 'msg-menu';
  menu.id = `message-menu-${sequence}`;
  menu.hidden = true;
  menu.setAttribute('role', 'menu');
  menu.setAttribute('aria-labelledby', more.id);
  for (const [label, callback] of actions) {
    action(menu, label, callback);
  }
  more.addEventListener('click', () => {
    if (menu.hidden) {
      openMenu(menu, more);
    } else {
      closeActive(true);
    }
  });
  bindKeyboard(menu, more);
  item.addEventListener('contextmenu', (event) => {
    if (window.getSelection()?.toString()) {
      return;
    }
    event.preventDefault();
    openMenu(menu, more);
  });
  const container = document.createElement('span');
  container.className = 'msg-menu message-actions';
  container.append(more, menu);
  item.append(document.createTextNode(' '), container);
};
