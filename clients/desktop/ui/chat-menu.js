import { byId } from './dom.js';

const more = byId('chat-more', HTMLButtonElement);
const menu = byId('chat-menu', HTMLDivElement);
const items = () =>
  [...menu.querySelectorAll('button')].filter(
    (item) => item.getAttribute('role') === 'menuitem' && !item.hidden && !item.disabled,
  );

export const closeChatMenu = (restoreFocus = false) => {
  const wasOpen = !menu.hidden;
  menu.hidden = true;
  more.setAttribute('aria-expanded', 'false');
  if (wasOpen && restoreFocus) {
    more.focus();
  }
};

const openChatMenu = (last = false) => {
  const available = items();
  if (available.length === 0) {
    return;
  }
  menu.hidden = false;
  more.setAttribute('aria-expanded', 'true');
  available.at(last ? -1 : 0)?.focus();
};

more.addEventListener('click', () => {
  if (menu.hidden) {
    openChatMenu();
  } else {
    closeChatMenu(true);
  }
});
more.addEventListener('keydown', (event) => {
  if (!['ArrowDown', 'ArrowUp'].includes(event.key)) {
    return;
  }
  event.preventDefault();
  openChatMenu(event.key === 'ArrowUp');
});
menu.addEventListener(
  'click',
  (event) => {
    if (event.target instanceof Element && event.target.closest('[role="menuitem"]')) {
      closeChatMenu(true);
    }
  },
  true,
);
menu.addEventListener('keydown', (event) => {
  if (event.key === 'Tab') {
    closeChatMenu(true);
    return;
  }
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
    return;
  }
  const available = items();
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
document.addEventListener('click', (event) => {
  if (event.target instanceof Node && !menu.parentElement?.contains(event.target)) {
    closeChatMenu();
  }
});
document.addEventListener('keydown', (event) => {
  if (event.key !== 'Escape' || menu.hidden) {
    return;
  }
  event.preventDefault();
  event.stopImmediatePropagation();
  closeChatMenu(true);
});
