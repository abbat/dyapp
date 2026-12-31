import { chatState } from './chat-state.js';
import { controller as chatsUiController } from './chats-ui.js';
import { identityCurrent, identityState } from './identity-state.js';
import { strings } from './locale.js';
import { controller as peerNamesController } from './peer-names.js';

/**
 * @typedef {'thumbsUp' | 'heart' | 'joy' | 'openMouth' | 'crying' | 'foldedHands'} ReactionName
 * @typedef {import('./chat-state.js').ChatMessage & {
 *   generation: number, peerId: string, current?: () => boolean, refresh?: () => Promise<void>
 * }} ReactionTarget
 * @typedef {{ target: ReactionTarget, picker: HTMLDivElement, busy: boolean }} ActiveReaction
 */
export const controller = {};
/** @type {Promise<void> | undefined} */
controller.reactionSubmitted = undefined;

/** @type {ReactionName[]} */
const inventory = ['thumbsUp', 'heart', 'joy', 'openMouth', 'crying', 'foldedHands'];
const reactionText = {
  name: {
    thumbsUp: strings['reaction.name.thumbsUp'],
    heart: strings['reaction.name.heart'],
    joy: strings['reaction.name.joy'],
    openMouth: strings['reaction.name.openMouth'],
    crying: strings['reaction.name.crying'],
    foldedHands: strings['reaction.name.foldedHands'],
  },
  add: {
    thumbsUp: strings['reaction.add.thumbsUp'],
    heart: strings['reaction.add.heart'],
    joy: strings['reaction.add.joy'],
    openMouth: strings['reaction.add.openMouth'],
    crying: strings['reaction.add.crying'],
    foldedHands: strings['reaction.add.foldedHands'],
  },
  remove: {
    thumbsUp: strings['reaction.remove.thumbsUp'],
    heart: strings['reaction.remove.heart'],
    joy: strings['reaction.remove.joy'],
    openMouth: strings['reaction.remove.openMouth'],
    crying: strings['reaction.remove.crying'],
    foldedHands: strings['reaction.remove.foldedHands'],
  },
};
const emoji = {
  thumbsUp: '👍',
  heart: '❤️',
  joy: '😂',
  openMouth: '😮',
  crying: '😢',
  foldedHands: '🙏',
};
/** @type {ActiveReaction | null} */
let active = null;

/** @param {ReactionTarget} target */
const current = (target) =>
  identityCurrent(target.generation) &&
  (target.current?.() ?? chatState.activeChat?.peerId === target.peerId);

const close = () => {
  active?.picker.remove();
  active = null;
};

/** @param {import('./chat-state.js').Reaction} reaction */
const reactorsText = (reaction) =>
  reaction.reactors.map((peerId) => peerNamesController.peerName(peerId)).join(', ');

/** @param {HTMLButtonElement} button @param {import('./chat-state.js').Reaction} reaction */
const showReactors = (button, reaction) => {
  const existing = button.nextElementSibling;
  if (existing?.classList.contains('reaction-reactor-list')) {
    existing.remove();
    return;
  }
  const list = document.createElement('div');
  list.className = 'reaction-reactor-list';
  list.setAttribute('aria-label', strings['reaction.reactors']);
  list.textContent = reactorsText(reaction);
  button.after(list);
};

/** @param {ReactionTarget} target @param {ActiveReaction} operation */
const showFailure = (target, operation) => {
  if (active !== operation || !current(target)) {
    return;
  }
  const failure = document.createElement('p');
  failure.className = 'caption error';
  failure.setAttribute('role', 'alert');
  failure.textContent = strings['reaction.failed'];
  operation.picker.replaceChildren(failure);
};

/** @param {ActiveReaction} operation */
const enablePicker = (operation) => {
  operation.busy = false;
  for (const button of operation.picker.querySelectorAll('button')) {
    button.disabled = false;
  }
};

/** @param {ReactionTarget} target @param {ReactionName} name
 * @param {import('./ipc.js').Invoke} call */
const submit = async (target, name, call) => {
  if (!active || active.busy) {
    return;
  }
  const operation = active;
  operation.busy = true;
  for (const button of operation.picker.querySelectorAll('button')) {
    button.disabled = true;
  }
  const targetReaction = target.reactions.find((reaction) => reaction.emoji === emoji[name]);
  const removed = targetReaction?.mine ?? false;
  const run = async () => {
    if (!current(target)) {
      close();
      return;
    }
    try {
      await call('submit_reaction', {
        groupId: target.groupId,
        targetAuthor: target.author,
        messageId: target.id,
        emoji: emoji[name],
        removed,
      });
      if (current(target)) {
        if (target.refresh) {
          await target.refresh();
        } else {
          await chatsUiController.chatMessageHelpers.openChat(target.peerId, call);
        }
      }
      if (active === operation) {
        close();
      }
    } catch {
      showFailure(target, operation);
    } finally {
      if (active === operation) {
        enablePicker(operation);
      }
    }
  };
  controller.reactionSubmitted = run();
  await controller.reactionSubmitted;
};

/** @param {HTMLDivElement | HTMLParagraphElement} item @param {ReactionTarget} target
 * @param {import('./ipc.js').Invoke} call */
const openPicker = (item, target, call) => {
  close();
  const picker = document.createElement('div');
  picker.className = 'reaction-picker';
  picker.setAttribute('role', 'group');
  picker.setAttribute('aria-label', strings['reaction.picker']);
  active = { target, picker, busy: false };
  for (const name of inventory) {
    const existing = target.reactions.find((reaction) => reaction.emoji === emoji[name]);
    const button = document.createElement('button');
    button.type = 'button';
    button.className = `reaction reaction-choice${existing?.mine ? ' active' : ''}`;
    button.textContent = emoji[name];
    button.setAttribute('aria-pressed', String(existing?.mine ?? false));
    button.setAttribute('aria-label', reactionText[existing?.mine ? 'remove' : 'add'][name]);
    button.addEventListener('click', () => {
      void submit(target, name, call);
    });
    picker.append(button);
  }
  item.append(picker);
};

/** @param {HTMLDivElement | HTMLParagraphElement} item
 * @param {import('./chat-state.js').ChatMessage} message @param {string} peerId
 * @param {import('./chat-state.js').ChatHistory} history @param {import('./ipc.js').Invoke} call
 * @param {{ current?: () => boolean, refresh?: () => Promise<void> }} [options] */
controller.reactions = (item, message, peerId, history, call, options = {}) => {
  if (message.deleted || history.state === 'closed') {
    return;
  }
  const target = { ...message, generation: identityState.generation, peerId, ...options };
  const footer = document.createElement('div');
  footer.className = 'reaction-footer';
  for (const reaction of message.reactions) {
    /** @type {ReactionName | undefined} */
    const name = inventory.find((candidate) => emoji[candidate] === reaction.emoji);
    if (!name) {
      continue;
    }
    const button = document.createElement('button');
    button.type = 'button';
    button.className = `reaction${reaction.mine ? ' active' : ''}`;
    if (reaction.unread) {
      button.classList.add('unread');
    }
    button.textContent = `${reaction.emoji} ${reaction.count}${reaction.pending ? '…' : ''}`;
    button.setAttribute('aria-pressed', String(reaction.mine));
    button.setAttribute(
      'aria-label',
      `${reactionText.name[name]}: ${reaction.count} — ${reactorsText(reaction)}`,
    );
    button.addEventListener('click', () => showReactors(button, reaction));
    footer.append(button);
  }
  const add = document.createElement('button');
  add.type = 'button';
  add.className = 'reaction reaction-add';
  add.textContent = '+';
  add.setAttribute('aria-label', strings['reaction.picker']);
  add.addEventListener('click', () => openPicker(item, target, call));
  footer.append(add);
  item.append(footer);
};

document.addEventListener('dyapp:identity-change', close);
document.addEventListener('dyapp:area-change', close);
