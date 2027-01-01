import { copyFrom } from './clipboard.js';
import { byId as domById } from './dom.js';
import { chatClock } from './formatting.js';
import { identityCurrent, identityState } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings, stringsShown } from './locale.js';
import { shortPeerId } from './peer-labels.js';
import { controller as reactionsUiController } from './reactions-ui.js';

/** @param {HTMLElement} element @param {string} key */
const staticText = (element, key) => {
  element.dataset.i18n = key;
  void stringsShown.then(() => {
    element.textContent = strings[key];
  });
};

const view = domById('groups-view', HTMLDivElement);
const list = document.createElement('div');
list.id = 'group-list';
const title = document.createElement('h2');
staticText(title, 'groups.title');
const overviewActions = document.createElement('div');
overviewActions.className = 'actions';
const createGroupButton = document.createElement('button');
createGroupButton.type = 'button';
createGroupButton.id = 'groups-create';
createGroupButton.className = 'btn primary';
staticText(createGroupButton, 'groups.create');
const joinGroupButton = document.createElement('button');
joinGroupButton.type = 'button';
joinGroupButton.id = 'groups-join';
joinGroupButton.className = 'btn';
staticText(joinGroupButton, 'groups.join');
overviewActions.append(createGroupButton, joinGroupButton);
const overviewStatus = document.createElement('p');
overviewStatus.id = 'groups-status';
overviewStatus.className = 'caption';
overviewStatus.setAttribute('role', 'status');
view.append(title, overviewActions, overviewStatus, list);

const detail = document.createElement('section');
detail.id = 'group-detail';
detail.hidden = true;
const back = document.createElement('button');
back.type = 'button';
back.className = 'btn quiet back';
staticText(back, 'chats.back');
const groupName = document.createElement('h2');
groupName.id = 'group-name';
const description = document.createElement('p');
description.id = 'group-description';
description.className = 'caption';
const epoch = document.createElement('p');
epoch.id = 'group-epoch';
epoch.className = 'caption';
const membersTitle = document.createElement('h3');
staticText(membersTitle, 'groups.members');
const members = document.createElement('div');
members.id = 'group-members';
const administration = document.createElement('div');
administration.id = 'group-administration';
administration.className = 'actions';
const pendingTitle = document.createElement('h3');
pendingTitle.id = 'group-pending-title';
staticText(pendingTitle, 'groups.pending');
pendingTitle.hidden = true;
const pendingRows = document.createElement('div');
pendingRows.id = 'group-pending';
pendingRows.hidden = true;
const feedTitle = document.createElement('h3');
staticText(feedTitle, 'groups.feed');
const feed = document.createElement('div');
feed.id = 'group-feed';
feed.className = 'thread';
feed.setAttribute('role', 'log');
feed.setAttribute('aria-live', 'polite');
const mentionsTitle = document.createElement('h3');
staticText(mentionsTitle, 'groups.mentions');
const mentionRows = document.createElement('div');
mentionRows.id = 'group-mentions';
detail.append(
  back,
  groupName,
  description,
  epoch,
  membersTitle,
  members,
  administration,
  pendingTitle,
  pendingRows,
  feedTitle,
  feed,
  mentionsTitle,
  mentionRows,
);
domById('chats-area', HTMLElement).append(detail);

/** @param {string} id @param {string} label @param {string} [className] */
const actionButton = (id, label, className = 'btn') => {
  const button = document.createElement('button');
  button.type = 'button';
  button.id = id;
  button.className = className;
  button.textContent = label;
  return button;
};

/** @param {string} id @param {string} label @param {HTMLElement} control */
const actionField = (id, label, control) => {
  const row = document.createElement('div');
  row.className = 'field';
  const caption = document.createElement('label');
  caption.htmlFor = control.id;
  staticText(caption, label);
  row.append(caption, control);
  row.id = id;
  return row;
};

/** @param {string} id @param {string} type */
const actionInput = (id, type) => {
  const input = document.createElement('input');
  input.id = id;
  input.type = type;
  return input;
};

/** @param {string} id */
const actionArea = (id) => {
  const input = document.createElement('textarea');
  input.id = id;
  input.rows = 4;
  return input;
};

/** @type {HTMLDialogElement & { submitted?: Promise<void> }} */
const dialog = document.createElement('dialog');
dialog.id = 'group-action-dialog';
dialog.className = 'modal';
dialog.tabIndex = -1;
dialog.setAttribute('role', 'dialog');
dialog.dataset.dialogKind = 'form';
const dialogTitle = document.createElement('h2');
dialogTitle.id = 'group-action-title';
dialog.setAttribute('aria-labelledby', dialogTitle.id);
const dialogPrompt = document.createElement('p');
dialogPrompt.id = 'group-action-prompt';
const nameInput = actionInput('group-action-name', 'text');
const descriptionInput = actionArea('group-action-description');
const membersInput = actionArea('group-action-members');
const peerInput = actionInput('group-action-peer', 'text');
const linkInput = actionArea('group-action-link');
const maxUsesInput = actionInput('group-action-max-uses', 'number');
maxUsesInput.min = '1';
maxUsesInput.max = '4294967295';
maxUsesInput.step = '1';
const approvalInput = actionInput('group-action-approval', 'checkbox');
const approvalLabel = document.createElement('label');
approvalLabel.className = 'choice';
approvalLabel.htmlFor = approvalInput.id;
const approvalText = document.createElement('span');
staticText(approvalText, 'groups.approval');
approvalLabel.append(approvalInput, approvalText);
const nameField = actionField('group-action-name-field', 'groups.name', nameInput);
const descriptionField = actionField(
  'group-action-description-field',
  'groups.description',
  descriptionInput,
);
const membersField = actionField(
  'group-action-members-field',
  'groups.initialMembers',
  membersInput,
);
const membersHint = document.createElement('p');
membersHint.className = 'caption';
staticText(membersHint, 'groups.initialMembersHint');
membersField.append(membersHint);
const peerField = actionField('group-action-peer-field', 'groups.peerId', peerInput);
const linkField = actionField('group-action-link-field', 'groups.inviteLink', linkInput);
const maxUsesField = actionField('group-action-max-uses-field', 'groups.maxUses', maxUsesInput);
const dialogError = document.createElement('p');
dialogError.id = 'group-action-error';
dialogError.className = 'caption error';
dialogError.setAttribute('role', 'alert');
const inviteCreated = document.createElement('p');
inviteCreated.id = 'group-action-invite-created';
staticText(inviteCreated, 'groups.inviteCreated');
const inviteResult = document.createElement('code');
inviteResult.id = 'group-action-invite-result';
inviteResult.className = 'full-id identifier';
const copyInvite = actionButton('group-action-copy', '');
staticText(copyInvite, 'action.copy');
copyFrom(copyInvite, inviteResult);
const dialogActions = document.createElement('div');
dialogActions.className = 'actions';
const cancelAction = actionButton('group-action-cancel', '');
staticText(cancelAction, 'action.cancel');
const confirmAction = actionButton('group-action-confirm', '', 'btn primary');
dialogActions.append(cancelAction, confirmAction);
dialog.append(
  dialogTitle,
  dialogPrompt,
  nameField,
  descriptionField,
  membersField,
  peerField,
  linkField,
  maxUsesField,
  approvalLabel,
  dialogError,
  inviteCreated,
  inviteResult,
  copyInvite,
  dialogActions,
);
domById('chats-area', HTMLElement).append(dialog);

const roleLabels = {
  owner: 'groups.role.owner',
  admin: 'groups.role.admin',
  member: 'groups.role.member',
};
const stateLabels = {
  invited: 'groups.state.invited',
  member: 'groups.state.member',
  left: 'groups.state.left',
  removed: 'groups.state.removed',
  awaitingApproval: 'groups.state.awaitingApproval',
  banned: 'groups.state.banned',
};

/**
 * @typedef {'create' | 'join' | 'add' | 'invite' | 'remove' | 'ban' | 'role' | 'approve'} GroupActionKind
 * @typedef {{ kind: GroupActionKind, groupId: number[] | null, peerId: string | null,
 *   requestId: number[] | null, role: 'admin' | 'member' | null, name: string,
 *   generation: number, request: number, opener: HTMLButtonElement,
 *   call: import('./ipc.js').Invoke, busy: boolean }} GroupActionTarget
 */
let request = 0;
/** @type {number[] | null} */
let activeGroupId = null;
/** @type {GroupActionTarget | null} */
let actionTarget = null;
/** @type {(GroupActionTarget | null)[]} */
const closingActionTargets = [];

/** @param {number[] | null} left @param {number[] | null} right */
const sameGroup = (left, right) =>
  left === null || right === null
    ? left === right
    : left.length === right.length && left.every((value, index) => value === right[index]);

/** @param {GroupActionTarget} target */
const actionShown = (target) =>
  actionTarget === target &&
  identityCurrent(target.generation) &&
  target.request === request &&
  (target.kind === 'create' || target.kind === 'join' || sameGroup(target.groupId, activeGroupId));

/** @param {GroupActionTarget | null} [closingTarget] */
const resetActionDialog = (closingTarget = actionTarget) => {
  if (actionTarget !== closingTarget) {
    return;
  }
  const target = actionTarget;
  actionTarget = null;
  nameInput.value = '';
  descriptionInput.value = '';
  membersInput.value = '';
  peerInput.value = '';
  linkInput.value = '';
  maxUsesInput.value = '';
  approvalInput.checked = true;
  inviteResult.textContent = '';
  copyInvite.textContent = strings['action.copy'];
  dialogError.textContent = '';
  dialogError.hidden = true;
  inviteCreated.hidden = true;
  inviteResult.hidden = true;
  copyInvite.hidden = true;
  cancelAction.disabled = false;
  confirmAction.disabled = false;
  if (target?.opener.isConnected && identityCurrent(target.generation)) {
    target.opener.focus({ preventScroll: true });
  }
};

const closeAction = () => {
  if (dialog.open) {
    closingActionTargets.push(actionTarget);
    dialog.close();
  } else {
    resetActionDialog();
  }
};
dialog.addEventListener('close', () => {
  const target = closingActionTargets.length > 0 ? closingActionTargets.shift() : actionTarget;
  resetActionDialog(target);
});
dialog.addEventListener('cancel', (event) => {
  if (actionTarget?.busy) {
    event.preventDefault();
  }
});
cancelAction.addEventListener('click', closeAction);

/** @param {GroupActionTarget} target */
const actionLabel = (target) => {
  /** @type {Record<string, string>} */
  const keys = {
    create: 'groups.create',
    join: 'groups.join',
    add: 'groups.addMember',
    invite: 'groups.createInvite',
    remove: 'groups.removeFor',
    ban: 'groups.banFor',
    approve: 'groups.approveFor',
  };
  const roleKey = target.role === 'admin' ? 'groups.makeAdminFor' : 'groups.makeMemberFor';
  const key = target.kind === 'role' ? roleKey : keys[target.kind];
  return strings[key].replace('{member}', target.name);
};

/**
 * @param {GroupActionKind} kind @param {HTMLButtonElement} opener
 * @param {Partial<{ groupId: number[], peerId: string, requestId: number[],
 *   role: 'admin' | 'member', name: string }>} details
 * @param {import('./ipc.js').Invoke} call
 */
const makeActionTarget = (kind, opener, details, call) => {
  const groupId = details.groupId || activeGroupId;
  if (!['create', 'join'].includes(kind) && !groupId) {
    return null;
  }
  return {
    kind,
    groupId: groupId ? [...groupId] : null,
    peerId: details.peerId || null,
    requestId: details.requestId ? [...details.requestId] : null,
    role: details.role || null,
    name: details.name || details.peerId || '',
    generation: identityState.generation,
    request,
    opener,
    call,
    busy: false,
  };
};

/** @param {GroupActionKind} kind */
const showActionFields = (kind) => {
  /** @type {Record<GroupActionKind, HTMLElement[]>} */
  const fields = {
    create: [nameField, descriptionField, membersField],
    join: [linkField],
    add: [peerField],
    invite: [maxUsesField, approvalLabel],
    remove: [],
    ban: [],
    role: [],
    approve: [],
  };
  for (const field of [
    nameField,
    descriptionField,
    membersField,
    peerField,
    linkField,
    maxUsesField,
    approvalLabel,
  ]) {
    field.hidden = !fields[kind].includes(field);
  }
};

/** @param {GroupActionTarget} target @param {HTMLButtonElement} opener */
const presentAction = (target, opener) => {
  const label = actionLabel(target);
  dialogTitle.textContent = label;
  confirmAction.textContent = label;
  /** @type {Record<string, string>} */
  const prompts = {
    remove: 'groups.removePrompt',
    ban: 'groups.banPrompt',
    approve: 'groups.approvePrompt',
  };
  const promptKey = prompts[target.kind] || null;
  dialogPrompt.textContent = promptKey ? strings[promptKey] : '';
  dialogPrompt.hidden = !promptKey;
  confirmAction.hidden = false;
  cancelAction.textContent = strings['action.cancel'];
  dialogError.hidden = true;
  inviteCreated.hidden = true;
  inviteResult.hidden = true;
  copyInvite.hidden = true;
  opener.setAttribute('aria-haspopup', 'dialog');
  opener.setAttribute('aria-controls', dialog.id);
  dialog.showModal();
  cancelAction.focus();
};

/**
 * @param {GroupActionKind} kind @param {HTMLButtonElement} opener
 * @param {Partial<{ groupId: number[], peerId: string, requestId: number[],
 *   role: 'admin' | 'member', name: string }>} [details]
 * @param {import('./ipc.js').Invoke} [call]
 */
const openAction = (kind, opener, details = {}, call = invoke) => {
  const target = makeActionTarget(kind, opener, details, call);
  if (!target) {
    return;
  }
  if (dialog.open) {
    closeAction();
  }
  actionTarget = target;
  showActionFields(kind);
  presentAction(target, opener);
};

/** @param {GroupActionTarget} target */
const requiredPeer = (target) => {
  if (!target.peerId) {
    throw new Error('Missing group action peer');
  }
  return target.peerId;
};

/** @param {GroupActionTarget} target */
const invokeCreateOrJoin = async (target) => {
  if (target.kind === 'create') {
    const initialMembers = membersInput.value.split(/\s+/u).filter(Boolean);
    const created = await target.call('create_group', {
      name: nameInput.value.trim(),
      description: descriptionInput.value.trim(),
      members: initialMembers,
    });
    return { groupId: created.groupId, link: null };
  }
  if (target.kind === 'join') {
    await target.call('join_group', { link: linkInput.value.trim() });
    return { groupId: null, link: null };
  }
  return null;
};

/** @param {GroupActionTarget} target @param {number[]} groupId */
const invokeAddOrInvite = async (target, groupId) => {
  if (target.kind === 'add') {
    await target.call('add_group_member', { groupId, peerId: peerInput.value.trim() });
    return { groupId: null, link: null };
  }
  if (target.kind === 'invite') {
    const created = await target.call('create_group_invite', {
      groupId,
      expiresAtMs: null,
      maxUses: maxUsesInput.value === '' ? null : Number(maxUsesInput.value),
      approval: approvalInput.checked,
    });
    return { groupId: null, link: created.link };
  }
  return null;
};

/** @param {GroupActionTarget} target @param {number[]} groupId */
const invokeModeration = async (target, groupId) => {
  if (target.kind === 'remove' || target.kind === 'ban') {
    await target.call(target.kind === 'remove' ? 'remove_group_member' : 'ban_group_member', {
      groupId,
      target: requiredPeer(target),
    });
  } else if (target.kind === 'role') {
    if (target.role !== 'admin' && target.role !== 'member') {
      throw new Error('Missing group action role');
    }
    await target.call('set_group_member_role', {
      groupId,
      target: requiredPeer(target),
      role: target.role,
    });
  } else {
    if (!target.requestId) {
      throw new Error('Missing group join request ID');
    }
    await target.call('approve_group_join_request', {
      groupId,
      requester: requiredPeer(target),
      requestId: target.requestId,
    });
  }
};

/** @param {GroupActionTarget} target */
const invokeAction = async (target) => {
  const direct = await invokeCreateOrJoin(target);
  if (direct) {
    return direct;
  }
  const groupId = target.groupId;
  if (!groupId) {
    throw new Error('Missing group action ID');
  }
  const membership = await invokeAddOrInvite(target, groupId);
  if (membership) {
    return membership;
  }
  await invokeModeration(target, groupId);
  return { groupId: null, link: null };
};

/** @param {string} message */
const showActionError = (message) => {
  dialogError.textContent = message;
  dialogError.hidden = false;
};

/** @param {GroupActionTarget} target */
const actionValidation = (target) => {
  /** @type {Partial<Record<GroupActionKind, HTMLInputElement | HTMLTextAreaElement>>} */
  const requiredInputs = { create: nameInput, join: linkInput, add: peerInput };
  /** @type {Partial<Record<GroupActionKind, string>>} */
  const requiredKeys = {
    create: 'groups.nameRequired',
    join: 'groups.inviteRequired',
    add: 'groups.peerRequired',
  };
  const input = requiredInputs[target.kind];
  if (input && !input.value.trim()) {
    return requiredKeys[target.kind];
  }
  const maxUses = maxUsesInput.value === '' ? null : Number(maxUsesInput.value);
  const invalidMax =
    maxUses !== null && (!Number.isInteger(maxUses) || maxUses < 1 || maxUses > 4_294_967_295);
  return target.kind === 'invite' && invalidMax ? 'groups.maxUsesInvalid' : null;
};

/**
 * @param {GroupActionTarget} target
 * @param {{ groupId: number[] | null, link: string | null }} result
 */
const completeAction = async (target, result) => {
  if (!actionShown(target)) {
    return;
  }
  if (result.link !== null) {
    inviteResult.textContent = result.link;
    inviteCreated.hidden = false;
    inviteResult.hidden = false;
    copyInvite.hidden = false;
    confirmAction.hidden = true;
    cancelAction.textContent = strings['action.close'];
    target.busy = false;
    confirmAction.disabled = false;
    cancelAction.disabled = false;
    copyInvite.focus();
    return;
  }
  const kind = target.kind;
  const groupId = target.groupId;
  const call = target.call;
  closeAction();
  if (kind === 'join') {
    overviewStatus.textContent = strings['groups.joinSubmitted'];
    await showGroups(call);
    return;
  }
  const destination = kind === 'create' ? result.groupId : groupId;
  if (destination) {
    await openGroup(destination, call);
  }
};

const submitAction = async () => {
  const target = actionTarget;
  if (!target || !actionShown(target)) {
    return;
  }
  dialog.focus({ preventScroll: true });
  if (target.busy) {
    return;
  }
  const validation = actionValidation(target);
  if (validation) {
    showActionError(strings[validation]);
    return;
  }
  target.busy = true;
  confirmAction.disabled = true;
  cancelAction.disabled = true;
  dialogError.hidden = true;
  try {
    const result = await invokeAction(target);
    await completeAction(target, result);
  } catch {
    if (actionShown(target)) {
      target.busy = false;
      confirmAction.disabled = false;
      cancelAction.disabled = false;
      showActionError(strings['groups.actionFailed']);
    }
  }
};
confirmAction.addEventListener('click', () => {
  dialog.submitted = submitAction();
});
createGroupButton.addEventListener('click', () => openAction('create', createGroupButton));
joinGroupButton.addEventListener('click', () => openAction('join', joinGroupButton));

const closeGroup = () => {
  request += 1;
  activeGroupId = null;
  closeAction();
  administration.replaceChildren();
  pendingRows.replaceChildren();
  pendingTitle.hidden = true;
  pendingRows.hidden = true;
  detail.hidden = true;
  domById('chats-overview', HTMLElement).hidden = false;
};
back.addEventListener('click', closeGroup);
document.addEventListener('dyapp:area-change', closeGroup);
document.addEventListener('dyapp:identity-change', () => {
  closeGroup();
  list.replaceChildren();
  overviewStatus.textContent = '';
});

/** @param {import('./ipc.js').GroupView} group @param {import('./ipc.js').Invoke} call */
const groupRow = (group, call) => {
  /** @type {HTMLButtonElement & { opened?: Promise<void> }} */
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'list-button';
  const content = document.createElement('span');
  content.className = 'grow';
  const rowName = document.createElement('b');
  rowName.textContent = group.name;
  const caption = document.createElement('span');
  caption.className = 'caption';
  caption.textContent = strings['groups.epoch'].replace('{epoch}', String(group.epoch));
  content.append(rowName, caption);
  button.append(content);
  button.addEventListener('click', () => {
    button.opened = openGroup(group.groupId, call);
  });
  return button;
};

/** @param {import('./ipc.js').Invoke} call */
const showGroups = async (call = invoke) => {
  closeAction();
  const generation = identityState.generation;
  const current = ++request;
  try {
    const groups = await call('groups');
    if (current !== request || !identityCurrent(generation)) {
      return;
    }
    list.replaceChildren(...groups.map((group) => groupRow(group, call)));
    if (groups.length === 0) {
      list.textContent = strings['groups.empty'];
    }
  } catch {
    if (current === request && identityCurrent(generation)) {
      list.textContent = strings['groups.loadFailed'];
    }
  }
};

/** @param {import('./ipc.js').GroupEventView} event */
const renderEvent = (event) => {
  const row = document.createElement('p');
  row.className = 'msg system';
  const actor = shortPeerId(event.actor);
  const target = event.target ? shortPeerId(event.target) : '';
  if (event.kind === 1) {
    row.textContent = `${actor} ${strings['groups.event.created']}`;
  } else if (event.kind === 2) {
    row.textContent = `${actor} ${strings['groups.event.memberAdded'].replace('{member}', target)}`;
  } else if (event.kind === 3) {
    row.textContent = `${actor} ${strings['groups.event.memberRemoved'].replace('{member}', target)}`;
  } else if (event.kind === 4) {
    row.textContent = `${actor} ${strings['groups.event.memberBanned'].replace('{member}', target)}`;
  } else {
    row.textContent = `${actor} ${strings['groups.event.neutral']}`;
  }
  return row;
};

/** @param {import('./chat-state.js').ChatMessage} message
 * @param {number[]} groupId @param {import('./ipc.js').Invoke} call */
const renderMessage = (message, groupId, call) => {
  const row = document.createElement('p');
  row.className = 'msg';
  row.textContent = message.deleted ? strings['chats.deleted'] : message.text;
  const caption = document.createElement('span');
  caption.className = 'caption';
  const time = chatClock(message);
  caption.textContent = `${shortPeerId(message.author)}${time ? ` · ${time}` : ''}`;
  row.append(caption);
  /** @type {import('./chat-state.js').ChatHistory} */
  const history = { state: 'open', messages: [], activeRecently: false, muted: false };
  reactionsUiController.reactions(row, message, groupId.join(','), history, call, {
    current: () => sameGroup(groupId, activeGroupId),
    refresh: () => openGroup(groupId, call),
  });
  return row;
};

/** @param {import('./ipc.js').GroupMentionView} mention */
const renderMention = (mention) => {
  const row = document.createElement('p');
  row.className = 'caption';
  row.textContent = `${shortPeerId(mention.author)}${mention.unread ? ` · ${strings['groups.unreadMention']}` : ''}`;
  return row;
};

/** @param {import('./ipc.js').GroupMemberView | null | undefined} own */
const canManage = (own) =>
  own?.state === 'member' && (own.role === 'owner' || own.role === 'admin');

/**
 * @param {GroupActionKind} kind @param {string} label @param {number[]} groupId
 * @param {import('./ipc.js').GroupMemberView} member @param {import('./ipc.js').Invoke} call
 * @param {'admin' | 'member'} [role]
 */
const memberAction = (kind, label, groupId, member, call, role) => {
  const name = member.displayName || shortPeerId(member.peerId);
  const button = actionButton('', label.replace('{member}', name), 'btn quiet');
  button.dataset.groupAction = kind;
  button.addEventListener('click', () =>
    openAction(kind, button, { groupId, peerId: member.peerId, role, name }, call),
  );
  return button;
};

/**
 * @param {import('./ipc.js').GroupMemberView} member
 * @param {import('./ipc.js').GroupMemberView | undefined} own
 * @param {number[]} groupId @param {import('./ipc.js').Invoke} call
 */
const memberRow = (member, own, groupId, call) => {
  const row = document.createElement('div');
  const text = document.createElement('p');
  text.className = 'caption';
  const role = strings[roleLabels[member.role]] || member.role;
  const state = strings[stateLabels[member.state]] || member.state;
  const label = member.displayName || shortPeerId(member.peerId);
  text.textContent = `${label} · ${role} · ${state}`;
  row.append(text);
  const actionable =
    canManage(own) &&
    member.state === 'member' &&
    member.peerId !== own?.peerId &&
    member.role !== 'owner';
  if (actionable) {
    const actions = document.createElement('div');
    actions.className = 'actions';
    actions.append(memberAction('remove', strings['groups.removeFor'], groupId, member, call));
    if (own?.role === 'owner') {
      const nextRole = member.role === 'admin' ? 'member' : 'admin';
      const roleKey = nextRole === 'admin' ? 'groups.makeAdminFor' : 'groups.makeMemberFor';
      actions.append(
        memberAction('role', strings[roleKey], groupId, member, call, nextRole),
        memberAction('ban', strings['groups.banFor'], groupId, member, call),
      );
    }
    row.append(actions);
  }
  return row;
};

/**
 * @param {import('./ipc.js').GroupMemberView | undefined} own
 * @param {number[]} groupId @param {import('./ipc.js').Invoke} call
 */
const renderAdministration = (own, groupId, call) => {
  administration.replaceChildren();
  pendingRows.replaceChildren();
  pendingTitle.hidden = true;
  pendingRows.hidden = true;
  if (!canManage(own)) {
    return false;
  }
  const add = actionButton('group-add', strings['groups.addMember'], 'btn');
  add.addEventListener('click', () => openAction('add', add, { groupId }, call));
  const invite = actionButton('group-invite', strings['groups.createInvite'], 'btn');
  invite.addEventListener('click', () => openAction('invite', invite, { groupId }, call));
  administration.append(add, invite);
  return true;
};

/**
 * @param {{ groupId: number[], requester: string, requestId: number[] }[]} requests
 * @param {number[]} groupId @param {import('./ipc.js').Invoke} call
 */
const renderPending = (requests, groupId, call) => {
  const pending = requests.filter((item) => sameGroup(item.groupId, groupId));
  pendingTitle.hidden = pending.length === 0;
  pendingRows.hidden = pending.length === 0;
  pendingRows.replaceChildren(
    ...pending.map((item) => {
      const row = document.createElement('div');
      const name = shortPeerId(item.requester);
      const text = document.createElement('p');
      text.className = 'caption';
      text.textContent = name;
      const approve = actionButton(
        '',
        strings['groups.approveFor'].replace('{member}', name),
        'btn quiet',
      );
      approve.dataset.groupAction = 'approve';
      approve.addEventListener('click', () =>
        openAction(
          'approve',
          approve,
          {
            groupId,
            peerId: item.requester,
            requestId: item.requestId,
            name,
          },
          call,
        ),
      );
      row.append(text, approve);
      return row;
    }),
  );
};

/**
 * @param {number[]} groupId @param {import('./ipc.js').Invoke} call
 * @param {number} generation @param {number} current
 */
const showPending = async (groupId, call, generation, current) => {
  try {
    const requests = await call('pending_group_invites');
    if (current === request && identityCurrent(generation) && sameGroup(groupId, activeGroupId)) {
      renderPending(requests, groupId, call);
    }
  } catch {
    if (current === request && identityCurrent(generation) && sameGroup(groupId, activeGroupId)) {
      pendingTitle.hidden = false;
      pendingRows.hidden = false;
      pendingRows.textContent = strings['groups.loadFailed'];
    }
  }
};

/** @param {number[]} groupId @param {import('./ipc.js').Invoke} call */
const markGroupRead = async (groupId, call) => {
  if (!document.hidden) {
    await call('mark_group_reactions_read', { groupId });
  }
};

/** @param {number[]} groupId @param {import('./ipc.js').Invoke} call */
const openGroup = async (groupId, call = invoke) => {
  closeGroup();
  const generation = identityState.generation;
  const current = ++request;
  try {
    const [history, groupMembers] = await Promise.all([
      call('group_history', { groupId }),
      call('group_members', { groupId }),
    ]);
    const group = history.group;
    if (current !== request || !identityCurrent(generation) || !group) {
      return;
    }
    activeGroupId = [...groupId];
    const own = groupMembers.find((member) => member.peerId === identityState.current?.peerId);
    groupName.textContent = group.name;
    description.textContent = group.description;
    description.hidden = !group.description;
    epoch.textContent = strings['groups.epoch'].replace('{epoch}', String(group.epoch));
    members.replaceChildren(...groupMembers.map((member) => memberRow(member, own, groupId, call)));
    const managing = renderAdministration(own, groupId, call);
    feed.replaceChildren(
      ...history.items.map((item) =>
        item.kind === 'message'
          ? renderMessage(item.message, groupId, call)
          : renderEvent(item.event),
      ),
    );
    mentionRows.replaceChildren(...history.mentions.map(renderMention));
    domById('chat-detail', HTMLElement).hidden = true;
    domById('chats-overview', HTMLElement).hidden = true;
    detail.hidden = false;
    await markGroupRead(groupId, call);
    if (managing) {
      await showPending(groupId, call, generation, current);
    }
  } catch {
    if (current === request && identityCurrent(generation)) {
      closeGroup();
      list.textContent = strings['groups.loadFailed'];
    }
  }
};

const markVisibleGroupRead = async (call = invoke) => {
  const groupId = activeGroupId;
  if (groupId) {
    try {
      await markGroupRead(groupId, call);
    } catch {
      if (sameGroup(groupId, activeGroupId)) {
        list.textContent = strings['groups.loadFailed'];
      }
    }
  }
};
document.addEventListener('visibilitychange', () => {
  void markVisibleGroupRead();
});

export { closeGroup, markVisibleGroupRead, openAction as openGroupAction, openGroup, showGroups };
