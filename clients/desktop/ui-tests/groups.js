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
  const deferred = () => {
    let resolve;
    const promise = new Promise((done) => {
      resolve = done;
    });
    return { promise, resolve };
  };
  const callFor = (group) => async (command) => {
    if (command === 'groups') {
      return [group];
    }
    if (command === 'group') {
      return group;
    }
    if (command === 'group_members') {
      return members;
    }
    throw new Error(`unexpected group command ${command}`);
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
      const row = byId('group-list').firstElementChild;
      row.click();
      await row.opened;
      if (byId('group-name').textContent !== 'Team') {
        throw new Error('group detail rendered the wrong group');
      }
      if (!byId('group-members').textContent.includes('Owner')) {
        throw new Error('group member card is missing');
      }
      await smoke.shot('group-detail');
      ui.closeGroup();

      await ui.showGroups(async () => {
        throw new Error('fixture read failure');
      });
      if (!byId('group-list').textContent.includes(appApi.strings['groups.loadFailed'])) {
        throw new Error('group read failure is not visible');
      }

      const slow = deferred();
      const stale = ui.openGroup(team.groupId, async (command) => {
        if (command === 'group') {
          return slow.promise;
        }
        return callFor(team)(command);
      });
      identityState.generation += 1;
      slow.resolve(team);
      await stale;
      if (!byId('group-detail').hidden) {
        throw new Error('stale identity response repainted the group detail');
      }
      identityState.generation = generation;

      const delayed = deferred();
      const first = ui.openGroup(team.groupId, async (command) => {
        if (command === 'group') {
          return delayed.promise;
        }
        return callFor(team)(command);
      });
      const other = fixture('Other');
      await ui.openGroup(other.groupId, callFor(other));
      delayed.resolve(team);
      await first;
      if (byId('group-name').textContent !== 'Other') {
        throw new Error('stale group response replaced the current group');
      }
    } finally {
      identityState.generation = generation;
      ui.closeGroup();
    }
  };
})();
