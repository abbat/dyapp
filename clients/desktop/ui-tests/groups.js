(async () => {
  const { identityState } = await import(new URL('identity-state.js', document.baseURI).href);
  const fixture = (name, offset = 0) => ({
    groupId: Array.from({ length: 32 }, (_, index) => (index + offset) % 256),
    state: 'member',
    epoch: 2,
    name,
    description: 'Bounded group',
    avatar: null,
    pinnedAuthor: null,
    pinnedMessage: null,
    permissions: 63,
    muted: false,
    favorite: false,
  });
  const ownerId = 'ab'.repeat(32);
  const memberId = 'ef'.repeat(32);
  const members = [
    {
      peerId: ownerId,
      role: 'owner',
      state: 'member',
      source: 'addedByMember',
      addedBy: null,
      viaLink: null,
      sinceEpoch: 1,
      displayName: 'Owner',
      photo: null,
    },
    {
      peerId: memberId,
      role: 'member',
      state: 'member',
      source: 'addedByMember',
      addedBy: ownerId,
      viaLink: null,
      sinceEpoch: 2,
      displayName: 'Bob',
      photo: null,
    },
  ];
  const message = (text, id, sentAtMs) => ({
    groupId: Array.from({ length: 32 }, (_, index) => index),
    author: 'cd'.repeat(32),
    id: Array.from({ length: 16 }, () => id),
    text,
    linkHosts: [],
    edited: false,
    deleted: false,
    unread: false,
    forwarded: false,
    delivery: null,
    read: false,
    sentAtMs,
    photo: null,
    sticker: null,
    sharedPeer: null,
  });
  const historyFor = (group) => ({
    group,
    items: [
      { kind: 'message', arrivalOrder: 1, message: message('first', 1, 1000) },
      {
        kind: 'event',
        event: {
          kind: 99,
          actor: 'cd'.repeat(32),
          target: null,
          epoch: 2,
          eventOrder: 1,
          afterArrival: 1,
          atMs: 1500,
          detail: null,
        },
      },
      { kind: 'message', arrivalOrder: 2, message: message('second', 2, 2000) },
    ],
    mentions: [
      {
        author: 'cd'.repeat(32),
        messageId: Array.from({ length: 16 }, () => 9),
        unread: true,
      },
    ],
  });
  const deferred = () => {
    let resolve;
    const promise = new Promise((done) => {
      resolve = done;
    });
    return { promise, resolve };
  };
  const callFor = (group) => {
    const responses = new Map([
      ['groups', [group]],
      ['group', group],
      ['group_members', members],
      ['group_history', historyFor(group)],
      ['mark_group_reactions_read', 1],
      [
        'pending_group_invites',
        [{ groupId: group.groupId, requester: memberId, requestId: new Array(16).fill(7) }],
      ],
      ['create_group', { groupId: group.groupId }],
      ['join_group', new Array(16).fill(8)],
      ['add_group_member', undefined],
      ['remove_group_member', undefined],
      ['ban_group_member', undefined],
      ['set_group_member_role', undefined],
      ['create_group_invite', { groupId: group.groupId, link: 'dyapp/group-invite/v1?fixture' }],
      ['approve_group_join_request', undefined],
    ]);
    const calls = [];
    const call = async (command, args) => {
      calls.push({ command, args });
      if (!responses.has(command)) {
        throw new Error(`unexpected group command ${command}`);
      }
      return responses.get(command);
    };
    call.calls = calls;
    return call;
  };
  const checkStaleGroupResponses = async (ui, team, generation) => {
    const slow = deferred();
    const staleCall = callFor(team);
    const stale = ui.openGroup(team.groupId, async (command) => {
      if (command === 'group_history') {
        return slow.promise;
      }
      return staleCall(command);
    });
    identityState.generation += 1;
    slow.resolve(historyFor(team));
    await stale;
    if (!byId('group-detail').hidden) {
      throw new Error('stale identity response repainted the group detail');
    }
    identityState.generation = generation;

    const delayed = deferred();
    const delayedCall = callFor(team);
    const first = ui.openGroup(team.groupId, async (command) => {
      if (command === 'group_history') {
        return delayed.promise;
      }
      return delayedCall(command);
    });
    const other = fixture('Other', 1);
    const otherCall = callFor(other);
    await ui.openGroup(other.groupId, otherCall);
    delayed.resolve(historyFor(team));
    await first;
    if (byId('group-name').textContent !== 'Other') {
      throw new Error('stale group response replaced the current group');
    }
    assertGroupRead(otherCall, other);
    if (
      callsFor(staleCall, 'mark_group_reactions_read').length > 0 ||
      callsFor(delayedCall, 'mark_group_reactions_read').length > 0
    ) {
      throw new Error('stale group response cleared reaction unread state');
    }
  };
  const checkGroupDetail = async (ui, team, call) => {
    const row = byId('group-list').firstElementChild;
    row.click();
    await row.opened;
    if (byId('group-name').textContent !== team.name) {
      throw new Error('group detail rendered the wrong group');
    }
    if (!byId('group-members').textContent.includes('Owner')) {
      throw new Error('group member card is missing');
    }
    if (byId('group-feed').children.length !== 3) {
      throw new Error('group history did not render messages and the neutral event');
    }
    const feedText = byId('group-feed').textContent;
    if (
      !feedText.includes('first') ||
      !feedText.includes('changed the group') ||
      !feedText.includes('second')
    ) {
      throw new Error('group history is missing ordered text or the neutral event');
    }
    if (!byId('group-mentions').textContent.includes('Unread mention')) {
      throw new Error('unread group mention is missing');
    }
    const administration = byId('group-detail').querySelectorAll(
      '#group-add, #group-invite, [data-group-action]',
    );
    if (administration.length > 0) {
      throw new Error('read-only group detail exposed an administration action');
    }
    assertGroupRead(call, team);
    await smoke.shot('group-detail');
    ui.closeGroup();
  };
  const actionDialog = () => byId('group-action-dialog');
  const submitAction = async () => {
    const dialog = actionDialog();
    byId('group-action-confirm').click();
    await dialog.submitted;
  };
  const closeAction = async () => {
    const dialog = actionDialog();
    const closed = new Promise((resolve) =>
      dialog.addEventListener('close', resolve, { once: true }),
    );
    byId('group-action-cancel').click();
    await closed;
  };
  const callsFor = (call, command) => call.calls.filter((item) => item.command === command);
  const assertGroupRead = (call, group) => {
    const reads = callsFor(call, 'mark_group_reactions_read');
    if (reads.length !== 1 || reads[0].args.groupId.join(',') !== group.groupId.join(',')) {
      throw new Error('visible group did not clear reaction unread state for its exact ID');
    }
  };
  const checkAddMember = async (call) => {
    byId('group-add').click();
    await submitAction();
    if (byId('group-action-error').textContent !== appApi.strings['groups.peerRequired']) {
      throw new Error('empty member Peer ID was not explained');
    }
    byId('group-action-peer').value = '12'.repeat(32);
    await submitAction();
    const added = callsFor(call, 'add_group_member');
    if (added.length !== 1 || added[0].args.peerId !== '12'.repeat(32)) {
      throw new Error('add member did not use the typed command');
    }
  };
  const checkMembershipWrites = async (call, team) => {
    await checkAddMember(call);
    for (const [action, command, role] of [
      ['remove', 'remove_group_member', null],
      ['role', 'set_group_member_role', 'admin'],
      ['ban', 'ban_group_member', null],
      ['approve', 'approve_group_join_request', null],
    ]) {
      document.querySelector(`#group-detail [data-group-action="${action}"]`).click();
      if (action !== 'role' && !byId('group-action-prompt').textContent) {
        throw new Error(`${action} lost its confirmation`);
      }
      await submitAction();
      const writes = callsFor(call, command);
      if (writes.length !== 1 || writes[0].args.groupId.join(',') !== team.groupId.join(',')) {
        throw new Error(`${command} targeted the wrong group`);
      }
      if (role && writes[0].args.role !== role) {
        throw new Error('role command used the wrong role');
      }
    }
  };
  const checkInviteWrite = async (call) => {
    byId('group-invite').click();
    byId('group-action-max-uses').value = '0';
    await submitAction();
    if (byId('group-action-error').textContent !== appApi.strings['groups.maxUsesInvalid']) {
      throw new Error('invalid invite limit was not explained');
    }
    byId('group-action-max-uses').value = '3';
    await submitAction();
    const invites = callsFor(call, 'create_group_invite');
    if (
      invites.length !== 1 ||
      invites[0].args.maxUses !== 3 ||
      invites[0].args.expiresAtMs !== null ||
      invites[0].args.approval !== true ||
      !byId('group-action-invite-result').textContent.includes('fixture')
    ) {
      throw new Error('invite command or visible recovery link is wrong');
    }
    await smoke.shot('group-invite-created');
    await closeAction();
  };
  const checkAdminControls = async (ui, team, call) => {
    members[0].role = 'admin';
    await ui.openGroup(team.groupId, call);
    if (
      !byId('group-add') ||
      !document.querySelector('#group-detail [data-group-action="remove"]') ||
      document.querySelector('#group-detail [data-group-action="role"]') ||
      document.querySelector('#group-detail [data-group-action="ban"]')
    ) {
      throw new Error('admin received an owner-only action or lost membership controls');
    }
    members[0].role = 'owner';
  };
  const checkCreateJoin = async (ui, team, call) => {
    ui.closeGroup();
    ui.openGroupAction('create', byId('groups-create'), {}, call);
    byId('group-action-name').value = 'New team';
    byId('group-action-description').value = 'Bounded description';
    byId('group-action-members').value = `${memberId}\n${'34'.repeat(32)}`;
    await smoke.shot('group-create');
    await submitAction();
    const created = callsFor(call, 'create_group');
    if (
      created.length !== 1 ||
      created[0].args.name !== 'New team' ||
      created[0].args.members.length !== 2 ||
      byId('group-name').textContent !== team.name
    ) {
      throw new Error('create group did not submit and open the created group');
    }
    ui.closeGroup();
    ui.openGroupAction('join', byId('groups-join'), {}, call);
    await submitAction();
    if (byId('group-action-error').textContent !== appApi.strings['groups.inviteRequired']) {
      throw new Error('empty invite link was not explained');
    }
    byId('group-action-link').value = '  dyapp/group-invite/v1?fixture  ';
    await submitAction();
    if (
      callsFor(call, 'join_group').length !== 1 ||
      callsFor(call, 'join_group')[0].args.link !== 'dyapp/group-invite/v1?fixture' ||
      !byId('groups-status').textContent.includes(appApi.strings['groups.joinSubmitted'])
    ) {
      throw new Error('join request was not submitted with visible recovery');
    }
  };
  const checkHiddenGroupRead = async (ui, team) => {
    const call = callFor(team);
    Object.defineProperty(document, 'hidden', { configurable: true, value: true });
    try {
      await ui.openGroup(team.groupId, call);
      if (callsFor(call, 'mark_group_reactions_read').length > 0) {
        throw new Error('hidden group counted as read');
      }
      delete document.hidden;
      await ui.markVisibleGroupRead(call);
      assertGroupRead(call, team);
      if (callsFor(call, 'group_history').length !== 1) {
        throw new Error('visible read completion reloaded the group and could lose drafts');
      }
      await ui.markVisibleGroupRead(async (command, args) => {
        if (command === 'mark_group_reactions_read') {
          throw new Error('fixture read failure');
        }
        return call(command, args);
      });
      if (!byId('group-list').textContent.includes(appApi.strings['groups.loadFailed'])) {
        throw new Error('visible read failure was not reported');
      }
    } finally {
      delete document.hidden;
    }
  };
  const checkOwnerWrites = async (ui, team) => {
    identityState.current = { status: 'ready', peerId: ownerId, mode: 'file', slot: 'smoke' };
    const call = callFor(team);
    await ui.openGroup(team.groupId, call);
    if (!byId('group-add') || !byId('group-invite')) {
      throw new Error('owner administration controls are missing');
    }
    for (const action of ['remove', 'role', 'ban', 'approve']) {
      if (!document.querySelector(`#group-detail [data-group-action="${action}"]`)) {
        throw new Error(`owner ${action} control is missing`);
      }
    }
    await smoke.shot('group-admin');
    await checkMembershipWrites(call, team);
    await checkInviteWrite(call);
    await checkAdminControls(ui, team, call);
    await checkCreateJoin(ui, team, call);
  };
  const checkFailedWrite = async (ui, team, call) => {
    let refuse = true;
    const failing = async (command, args) => {
      if (command === 'add_group_member' && refuse) {
        refuse = false;
        throw new Error('raw storage diagnostic');
      }
      return call(command, args);
    };
    await ui.openGroup(team.groupId, failing);
    byId('group-add').click();
    byId('group-action-peer').value = memberId;
    await submitAction();
    if (
      !actionDialog().open ||
      byId('group-action-peer').value !== memberId ||
      byId('group-action-error').textContent !== appApi.strings['groups.actionFailed'] ||
      byId('group-action-error').textContent.includes('raw storage')
    ) {
      throw new Error('failed group write lost its draft or exposed diagnostics');
    }
    await submitAction();
  };
  const checkDoubleClick = async (ui, team, call) => {
    const slow = deferred();
    const started = deferred();
    let additions = 0;
    const delayed = async (command, args) => {
      if (command === 'add_group_member') {
        additions += 1;
        started.resolve();
        await slow.promise;
      }
      return call(command, args);
    };
    await ui.openGroup(team.groupId, delayed);
    byId('group-add').click();
    byId('group-action-peer').value = memberId;
    byId('group-action-confirm').click();
    const first = actionDialog().submitted;
    await started.promise;
    byId('group-action-confirm').click();
    if (additions !== 1 || !actionDialog().contains(document.activeElement)) {
      throw new Error(
        `double click submitted twice or let focus escape the busy dialog: additions=${additions}, active=${document.activeElement?.tagName}, open=${actionDialog().open}`,
      );
    }
    slow.resolve();
    await first;
  };
  const checkRapidDialogs = async (ui, team, call) => {
    byId('group-add').click();
    const firstClosed = new Promise((resolve) =>
      actionDialog().addEventListener('close', resolve, { once: true }),
    );
    byId('group-action-cancel').click();
    ui.openGroupAction('invite', byId('group-invite'), { groupId: team.groupId }, call);
    const secondClosed = new Promise((resolve) =>
      actionDialog().addEventListener('close', resolve, { once: true }),
    );
    byId('group-action-cancel').click();
    ui.openGroupAction('add', byId('group-add'), { groupId: team.groupId }, call);
    await Promise.all([firstClosed, secondClosed]);
    if (!actionDialog().open || byId('group-action-peer-field').hidden) {
      throw new Error('an old dialog close cleared the newly opened action');
    }
    byId('group-action-peer').value = memberId;
    await submitAction();
  };
  const checkWriteRecovery = async (ui, team) => {
    const call = callFor(team);
    await checkFailedWrite(ui, team, call);
    await checkDoubleClick(ui, team, call);
    await checkRapidDialogs(ui, team, call);
  };
  const checkStaleIdentityWrite = async (ui, team, generation) => {
    const call = callFor(team);
    const slow = deferred();
    const delayed = async (command, args) => {
      if (command === 'remove_group_member') {
        await slow.promise;
      }
      return call(command, args);
    };
    await ui.openGroup(team.groupId, delayed);
    document.querySelector('#group-detail [data-group-action="remove"]').click();
    byId('group-action-confirm').click();
    const write = actionDialog().submitted;
    identityState.generation += 1;
    ui.closeGroup();
    slow.resolve();
    await write;
    if (!byId('group-detail').hidden) {
      throw new Error('stale identity write repainted group detail');
    }
    identityState.generation = generation;
  };
  const checkStaleGroupWrite = async (ui, team) => {
    const call = callFor(team);
    const slow = deferred();
    const delayed = async (command, args) => {
      if (command === 'remove_group_member') {
        await slow.promise;
      }
      return call(command, args);
    };
    await ui.openGroup(team.groupId, delayed);
    document.querySelector('#group-detail [data-group-action="remove"]').click();
    byId('group-action-confirm').click();
    const write = actionDialog().submitted;
    const other = fixture('Other', 2);
    await ui.openGroup(other.groupId, callFor(other));
    slow.resolve();
    await write;
    if (byId('group-name').textContent !== 'Other') {
      throw new Error('stale group write replaced the current group');
    }
  };
  const checkStaleWrites = async (ui, team, generation) => {
    await checkStaleIdentityWrite(ui, team, generation);
    await checkStaleGroupWrite(ui, team);
  };
  smoke.checkGroups = async () => {
    const ui = await import(new URL('groups-ui.js', document.baseURI).href);
    const generation = identityState.generation;
    const previousIdentity = identityState.current;
    identityState.current = {
      status: 'ready',
      peerId: 'ff'.repeat(32),
      mode: 'file',
      slot: 'smoke',
    };
    const team = fixture('Team');
    try {
      const initialCall = callFor(team);
      await ui.showGroups(initialCall);
      if (byId('group-list').children.length !== 1) {
        throw new Error('group list did not render its only group');
      }
      await smoke.shot('groups');
      await checkGroupDetail(ui, team, initialCall);

      await ui.showGroups(async () => {
        throw new Error('fixture read failure');
      });
      if (!byId('group-list').textContent.includes(appApi.strings['groups.loadFailed'])) {
        throw new Error('group read failure is not visible');
      }

      await checkStaleGroupResponses(ui, team, generation);
      await checkHiddenGroupRead(ui, team);
      await checkOwnerWrites(ui, team);
      await checkWriteRecovery(ui, team);
      await checkStaleWrites(ui, team, generation);
    } finally {
      members[0].role = 'owner';
      identityState.current = previousIdentity;
      identityState.generation = generation;
      ui.closeGroup();
    }
  };
})();
