const reactionOwner = 'ab'.repeat(32);
const reactionPeer = 'cd'.repeat(32);
const reactionMessageId = new Array(16).fill(9);
const reactionBase = {
  groupId: new Array(16).fill(7),
  author: reactionOwner,
  id: reactionMessageId,
  text: 'hello',
  linkHosts: [],
  edited: false,
  deleted: false,
  unread: false,
  forwarded: false,
  delivery: null,
  read: false,
  sentAtMs: 1000,
  photo: null,
  sticker: null,
  sharedPeer: null,
};
const reactionView = {
  messageId: reactionMessageId,
  emoji: '👍',
  count: 1,
  mine: false,
  reactors: [reactionPeer],
  unread: true,
  pending: false,
};
const reactionHistory = {
  state: 'open',
  messages: [{ ...reactionBase, reactions: [reactionView] }],
  activeRecently: false,
  muted: false,
};
const reactionUpdated = {
  ...reactionBase,
  reactions: [
    {
      ...reactionView,
      count: 2,
      mine: true,
      reactors: [reactionOwner, reactionPeer],
      unread: false,
    },
  ],
};
const reactionCalls = [];
let reactionFailNext = false;

const reactionCall = async (command, args) => {
  reactionCalls.push({ command, args });
  if (command === 'submit_reaction') {
    if (reactionFailNext) {
      reactionFailNext = false;
      throw new Error('offline fixture');
    }
    return { id: new Array(16).fill(3), queued: null };
  }
  if (command === 'chat_history') {
    return { ...reactionHistory, messages: [reactionUpdated] };
  }
  if (command === 'contact_names') {
    return [
      { peerId: reactionOwner, name: 'Alice', verified: null, photo: null },
      { peerId: reactionPeer, name: 'Bob', verified: null, photo: null },
    ];
  }
  if (command === 'contact_new_device' || command === 'linked_device') {
    return false;
  }
  if (command === 'mark_chat_read' || command === 'chat_rows') {
    return command === 'mark_chat_read' ? 0 : [];
  }
  if (command === 'send_read_receipts') {
    return true;
  }
  throw new Error(`unexpected reaction command ${command}`);
};

const submit = async (item, controller, signal) => {
  item.querySelector('.reaction-add').click();
  item.querySelector('.reaction-choice').click();
  await smoke.waitForSignal(signal, controller.reactionSubmitted);
};

const checkSubmission = async (item, controller) => {
  await submit(item, controller, 'reaction add');
  const added = reactionCalls.filter((entry) => entry.command === 'submit_reaction');
  smoke.check(added.length === 1 && !added[0].args.removed, 'Reaction is added once');
  smoke.check(
    added[0].args.groupId.join(',') === reactionBase.groupId.join(',') &&
      added[0].args.targetAuthor === reactionOwner &&
      added[0].args.messageId.join(',') === reactionMessageId.join(','),
    'Submission keeps the exact message key',
  );
  smoke.check(item.querySelector('.reaction').textContent.includes('👍 2'), 'Aggregate refreshes');
  item.querySelector('.reaction').click();
  smoke.check(
    item.querySelector('.reaction-reactor-list').textContent.includes('Bob'),
    'Reactor disclosure names the peer',
  );
  await submit(item, controller, 'reaction removal');
  const removed = reactionCalls.filter((entry) => entry.command === 'submit_reaction');
  smoke.check(removed.length === 2 && removed[1].args.removed, 'Repeat selection removes reaction');
};

const checkStaleAndFailure = async (item, controller, chatState) => {
  item.querySelector('.reaction-add').click();
  chatState.activeChat = { ...reactionHistory, peerId: 'ef'.repeat(32) };
  item.querySelector('.reaction-choice').click();
  await smoke.waitForSignal('stale reaction is refused', controller.reactionSubmitted);
  smoke.check(
    reactionCalls.filter((entry) => entry.command === 'submit_reaction').length === 2,
    'A stale peer cannot submit a reaction',
  );
  chatState.activeChat = { ...reactionHistory, peerId: reactionPeer };
  reactionFailNext = true;
  await submit(item, controller, 'reaction failure is visible');
  smoke.check(
    item.querySelector('.error').textContent === appApi.strings['reaction.failed'],
    'Delivery failure is localized and visible',
  );
};

const checkGroupSubmission = async (controller) => {
  const item = document.createElement('p');
  let refreshes = 0;
  controller.reactions(
    item,
    { ...reactionBase, reactions: [] },
    'group',
    { state: 'open' },
    reactionCall,
    {
      current: () => true,
      refresh: async () => {
        refreshes += 1;
      },
    },
  );
  const before = reactionCalls.length;
  await submit(item, controller, 'group reaction add');
  const added = reactionCalls.slice(before).filter((entry) => entry.command === 'submit_reaction');
  smoke.check(
    added.length === 1 && !added[0].args.removed,
    'Group reaction uses the shared submission',
  );
  smoke.check(
    added[0].args.groupId.join(',') === reactionBase.groupId.join(',') &&
      added[0].args.targetAuthor === reactionOwner &&
      added[0].args.messageId.join(',') === reactionMessageId.join(','),
    'Group reaction keeps the exact message key',
  );
  smoke.check(refreshes === 1, 'Group reaction refreshes its own history once');
};

smoke.checkReactions = async () => {
  const { controller: messageController } = await import(
    new URL('chat-message.js', document.baseURI).href
  );
  const { controller: reactionController } = await import(
    new URL('reactions-ui.js', document.baseURI).href
  );
  const { identityState } = await import(new URL('identity-state.js', document.baseURI).href);
  const { chatState } = await import(new URL('chat-state.js', document.baseURI).href);
  const previousIdentity = identityState.current;
  const previousGeneration = identityState.generation;
  const previousChat = chatState.activeChat;
  identityState.current = { status: 'ready', peerId: reactionOwner, mode: 'file', slot: 'smoke' };
  chatState.activeChat = { ...reactionHistory, peerId: reactionPeer };
  try {
    const item = messageController.chatMessage(
      reactionHistory.messages[0],
      reactionPeer,
      reactionHistory,
      reactionCall,
    );
    smoke.check(item.querySelector('.reaction.unread'), 'Foreign reaction is marked unread');
    await checkSubmission(item, reactionController);
    await checkStaleAndFailure(item, reactionController, chatState);
    await checkGroupSubmission(reactionController);
  } finally {
    identityState.current = previousIdentity;
    identityState.generation = previousGeneration;
    chatState.activeChat = previousChat;
    document.dispatchEvent(new CustomEvent('dyapp:identity-change'));
  }
};
