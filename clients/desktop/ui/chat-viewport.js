import { byId } from './dom.js';

const shell = byId('identity', HTMLElement);
const thread = byId('chat-messages', HTMLDivElement);
/** @type {{ bottom: boolean, index: number, offset: number } | null} */
let anchor = null;
let active = false;

const capture = () => {
  const children = [...thread.children];
  const top = thread.getBoundingClientRect().top;
  const found = children.findIndex(
    (candidate) => candidate.getBoundingClientRect().bottom > top + 1,
  );
  const index = Math.max(0, found);
  const child = children[index];
  return {
    bottom: thread.scrollHeight - thread.clientHeight - thread.scrollTop <= 2,
    index,
    offset: child ? child.getBoundingClientRect().top - top : 0,
  };
};
/** @param {boolean} forceBottom */
const restore = (forceBottom) => {
  if (!anchor) {
    return;
  }
  if (forceBottom || anchor.bottom || thread.children.length === 0) {
    thread.scrollTop = thread.scrollHeight;
    return;
  }
  const child = thread.children[Math.min(anchor.index, thread.children.length - 1)];
  if (!child) {
    return;
  }
  const top = thread.getBoundingClientRect().top;
  thread.scrollTop += child.getBoundingClientRect().top - top - anchor.offset;
};
const observer = new ResizeObserver(() => {
  if (!active) {
    return;
  }
  restore(false);
  anchor = capture();
});
thread.addEventListener(
  'scroll',
  () => {
    if (active) {
      anchor = capture();
    }
  },
  { passive: true },
);

export const beforeChatViewport = () => {
  if (active) {
    anchor = capture();
  }
};
/** @param {boolean} forceBottom */
export const afterChatViewport = (forceBottom) => {
  active = true;
  shell.dataset.chatOpen = 'true';
  observer.disconnect();
  restore(forceBottom);
  observer.observe(thread);
  for (const child of thread.children) {
    observer.observe(child);
  }
  anchor = capture();
};
export const closeChatViewport = () => {
  active = false;
  observer.disconnect();
  delete shell.dataset.chatOpen;
  anchor = null;
};
