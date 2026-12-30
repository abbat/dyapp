import { byId as domById } from './dom.js';
import { identityCurrent, identityState } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings } from './locale.js';
import { shortPeerId } from './peer-labels.js';

const view = domById('groups-view', HTMLDivElement);
const list = document.createElement('div');
list.id = 'group-list';
const title = document.createElement('h2');
title.textContent = strings['groups.title'];
view.append(title, list);

const detail = document.createElement('section');
detail.id = 'group-detail';
detail.hidden = true;
const back = document.createElement('button');
back.type = 'button';
back.className = 'btn quiet back';
back.textContent = strings['chats.back'];
const groupName = document.createElement('h2');
groupName.id = 'group-name';
const description = document.createElement('p');
description.id = 'group-description';
description.className = 'caption';
const epoch = document.createElement('p');
epoch.id = 'group-epoch';
epoch.className = 'caption';
const membersTitle = document.createElement('h3');
membersTitle.textContent = strings['groups.members'];
const members = document.createElement('div');
members.id = 'group-members';
detail.append(back, groupName, description, epoch, membersTitle, members);
domById('chats-area', HTMLElement).append(detail);

const roleLabels = {
  owner: strings['groups.role.owner'],
  admin: strings['groups.role.admin'],
  member: strings['groups.role.member'],
};
const stateLabels = {
  invited: strings['groups.state.invited'],
  member: strings['groups.state.member'],
  left: strings['groups.state.left'],
  removed: strings['groups.state.removed'],
  awaitingApproval: strings['groups.state.awaitingApproval'],
  banned: strings['groups.state.banned'],
};

let request = 0;

const closeGroup = () => {
  request += 1;
  detail.hidden = true;
  domById('chats-overview', HTMLElement).hidden = false;
};
back.addEventListener('click', closeGroup);
document.addEventListener('dyapp:area-change', closeGroup);
document.addEventListener('dyapp:identity-change', () => {
  closeGroup();
  list.replaceChildren();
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

/** @param {number[]} groupId @param {import('./ipc.js').Invoke} call */
const openGroup = async (groupId, call = invoke) => {
  closeGroup();
  const generation = identityState.generation;
  const current = ++request;
  try {
    const [group, groupMembers] = await Promise.all([
      call('group', { groupId }),
      call('group_members', { groupId }),
    ]);
    if (current !== request || !identityCurrent(generation) || !group) {
      return;
    }
    groupName.textContent = group.name;
    description.textContent = group.description;
    description.hidden = !group.description;
    epoch.textContent = strings['groups.epoch'].replace('{epoch}', String(group.epoch));
    members.replaceChildren(
      ...groupMembers.map((member) => {
        const row = document.createElement('p');
        row.className = 'caption';
        const role = roleLabels[member.role] || member.role;
        const state = stateLabels[member.state] || member.state;
        const label = member.displayName || shortPeerId(member.peerId);
        row.textContent = `${label} · ${role} · ${state}`;
        return row;
      }),
    );
    domById('chat-detail', HTMLElement).hidden = true;
    domById('chats-overview', HTMLElement).hidden = true;
    detail.hidden = false;
  } catch {
    if (current === request && identityCurrent(generation)) {
      closeGroup();
      list.textContent = strings['groups.loadFailed'];
    }
  }
};

export { closeGroup, openGroup, showGroups };
