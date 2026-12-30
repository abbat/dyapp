(() => {
  const fixture = (name) => ({
    groupId: Array.from({ length: 32 }, (_, index) => index),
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
  const members = [
    {
      peerId: 'ab'.repeat(32),
      role: 'owner',
      state: 'member',
      source: 'addedByMember',
      addedBy: null,
      viaLink: null,
      sinceEpoch: 1,
      displayName: 'Owner',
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
    ]);
    return async (command) => {
      if (!responses.has(command)) {
        throw new Error(`unexpected group command ${command}`);
      }
      return responses.get(command);
    };
  };
  const checkStaleGroupResponses = async (ui, team, generation) => {
    const slow = deferred();
    const stale = ui.openGroup(team.groupId, async (command) => {
      if (command === 'group_history') {
        return slow.promise;
      }
      return callFor(team)(command);
    });
    identityState.generation += 1;
    slow.resolve(historyFor(team));
    await stale;
    if (!byId('group-detail').hidden) {
      throw new Error('stale identity response repainted the group detail');
    }
    identityState.generation = generation;

    const delayed = deferred();
    const first = ui.openGroup(team.groupId, async (command) => {
      if (command === 'group_history') {
        return delayed.promise;
      }
      return callFor(team)(command);
    });
    const other = fixture('Other');
    await ui.openGroup(other.groupId, callFor(other));
    delayed.resolve(historyFor(team));
    await first;
    if (byId('group-name').textContent !== 'Other') {
      throw new Error('stale group response replaced the current group');
    }
  };
  const checkGroupDetail = async (ui, team) => {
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
    if (byId('group-detail').querySelectorAll('button').length !== 1) {
      throw new Error('read-only group detail exposed an administration action');
    }
    await smoke.shot('group-detail');
    ui.closeGroup();
  };
  smoke.checkGroups = async () => {
    const ui = await import(new URL('groups-ui.js', document.baseURI).href);
    const generation = identityState.generation;
    const team = fixture('Team');
    try {
      await ui.showGroups(callFor(team));
      if (byId('group-list').children.length !== 1) {
        throw new Error('group list did not render its only group');
      }
      await smoke.shot('groups');
      await checkGroupDetail(ui, team);

      await ui.showGroups(async () => {
        throw new Error('fixture read failure');
      });
      if (!byId('group-list').textContent.includes(appApi.strings['groups.loadFailed'])) {
        throw new Error('group read failure is not visible');
      }

      await checkStaleGroupResponses(ui, team, generation);
    } finally {
      identityState.generation = generation;
      ui.closeGroup();
    }
  };
})();
