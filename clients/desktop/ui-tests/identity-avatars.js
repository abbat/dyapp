// Native identity picker avatar regression with synthetic local identities.
(() => {
  const jpeg = async (level) => {
    const source = document.createElement('canvas');
    source.width = 4;
    source.height = 4;
    const context = source.getContext('2d');
    context.fillStyle = `rgb(${level}, ${level}, ${level})`;
    context.fillRect(0, 0, 4, 4);
    const blob = await new Promise((resolve) => source.toBlob(resolve, 'image/jpeg'));
    return blob.arrayBuffer();
  };
  const identity = (slot, letter) => ({
    status: 'ready',
    peerId: letter.repeat(64),
    slot,
    mode: 'file',
  });
  const assertAvatar = (root, expected) => {
    const canvas = root.querySelector('.avatar canvas');
    const letters = root.querySelector('[data-avatar-letters]');
    if (expected === null) {
      if (canvas || letters.hidden) {
        throw new Error('Missing identity photo hid its fallback');
      }
      return;
    }
    if (!canvas || !letters.hidden) {
      throw new Error('Identity photo did not replace its fallback');
    }
    const context = canvas.getContext('2d');
    const pixel = context.getImageData(canvas.width / 2, canvas.height / 2, 1, 1).data;
    if (Math.abs(pixel[0] - expected) > 2) {
      throw new Error(`Identity avatar has channel ${pixel[0]}, expected ${expected}`);
    }
  };
  const assertNativeAvatar = async (name, root, expected) => {
    assertAvatar(root, expected);
    if (expected === null) {
      return;
    }
    const canvas = root.querySelector('.avatar canvas');
    const [pixel] = await smoke.nativeFramePixels(name, canvas, [[0.5, 0.5]]);
    if (pixel && (pixel[3] !== 255 || Math.abs(pixel[0] - expected) > 2)) {
      throw new Error(
        `${name}: native identity avatar has RGBA ${pixel.join(',')}; expected ${expected}`,
      );
    }
  };
  const checkNativeRows = async (prefix, roots, expected) => {
    for (const [index, root] of roots.entries()) {
      await assertNativeAvatar(`${prefix}-${index + 1}`, root, expected[index]);
    }
  };
  const checkPickerNative = async (buttons, expected) => {
    const picker = byId('picker');
    const mains = [...document.querySelectorAll('main')];
    const visibility = mains.map((main) => [main, main.hidden]);
    try {
      for (const main of mains) {
        main.hidden = main !== picker;
      }
      await checkNativeRows('identity-picker-initial', buttons, expected);
      picker.hidden = true;
      await smoke.shot('identity-picker-hidden');
      picker.hidden = false;
      await appApi.identityAvatarsShown;
      await checkNativeRows('identity-picker-restored', buttons, expected);
    } finally {
      for (const [main, hidden] of visibility) {
        main.hidden = hidden;
      }
    }
  };
  const checkSettingsNative = async (rows, expected) => {
    await openArea('settings', 'identities');
    const settingsView = byId('settings');
    await checkNativeRows('settings-identities-initial', rows, expected);
    settingsView.hidden = true;
    await smoke.shot('settings-identities-hidden');
    settingsView.hidden = false;
    await appApi.identityAvatarsShown;
    await checkNativeRows('settings-identities-restored', rows, expected);
  };
  const checkLinkAvatar = async (call, identityState) => {
    const { pollLink, stopLink } = await import(new URL('link.js', document.baseURI).href);
    const linkCall = (command, args) => {
      if (command === 'poll_link') {
        return Promise.resolve(identityState.current);
      }
      if (command === 'receive_mail') {
        return Promise.resolve(0);
      }
      if (command === 'link_pending') {
        return Promise.resolve(false);
      }
      if (command === 'cancel_link') {
        return Promise.resolve();
      }
      return call(command, args);
    };
    try {
      appApi.showProfilePhotos([[1]], call, [], 6);
      await appApi.ownAvatarsShown;
      await pollLink(0, linkCall);
      await appApi.identityAvatarsShown;
      await assertNativeAvatar('link-completion-initial', byId('link-peer'), 0);
      await openArea('chats-area');
      await pollLink(0, linkCall);
      await appApi.identityAvatarsShown;
      await assertNativeAvatar('link-completion-restored', byId('link-peer'), 0);
    } finally {
      await stopLink(linkCall);
      await openArea('chats-area');
    }
  };
  const checkRemovalAvatar = async (call) => {
    const { showRemove } = await import(new URL('remove.js', document.baseURI).href);
    const removeCall = (command, args) => {
      if (command === 'list_identities') {
        return Promise.resolve([]);
      }
      if (command === 'load_profile') {
        return Promise.resolve({ draft: { photos: [] } });
      }
      return call(command, args);
    };
    const dialog = byId('remove');
    try {
      appApi.showProfilePhotos([[1]], call, [], 6);
      await appApi.ownAvatarsShown;
      await showRemove(removeCall);
      await appApi.identityAvatarsShown;
      await assertNativeAvatar('remove-own-avatar-initial', byId('remove-who'), 0);
      const closed = new Promise((resolve) =>
        dialog.addEventListener('close', resolve, { once: true }),
      );
      dialog.close();
      await closed;
      await showRemove(removeCall);
      await appApi.identityAvatarsShown;
      await assertNativeAvatar('remove-own-avatar-restored', byId('remove-who'), 0);
    } finally {
      if (dialog.open) {
        dialog.close();
      }
    }
  };
  const avatarRenderer = (items, photos, switcher, settings, identityState) => {
    const commands = [];
    const call = (command, args) => {
      commands.push(command);
      if (command === 'own_avatar') {
        return Promise.resolve(photos[identityState.current.slot] || new ArrayBuffer(0));
      }
      if (command === 'identity_avatar') {
        return Promise.resolve(photos[args.slot] || new ArrayBuffer(0));
      }
      return Promise.reject(new Error(`Unexpected avatar command ${command}`));
    };
    const render = async (active, expected) => {
      identityState.current = items.find((item) => item.slot === active);
      appApi.showProfilePhotos(photos[active].byteLength > 0 ? [[1]] : [], call, [], 6);
      await appApi.ownAvatarsShown;
      const buttons = items.map((item) => appBindings.controller.identityButton(item, call));
      const rows = items.map((item) => appBindings.controller.settingsIdentity(item, call));
      switcher.replaceChildren(...buttons);
      settings.replaceChildren(...rows);
      await appApi.identityAvatarsShown;
      for (const [index, root] of [...buttons, ...rows].entries()) {
        assertAvatar(root, expected[index % items.length]);
      }
      return { buttons, rows };
    };
    return { call, commands, render };
  };
  const checkIdentityAvatars = async () => {
    const { identityState } = await import(new URL('identity-state.js', document.baseURI).href);
    const switcher = document.getElementById('identities');
    const settings = document.getElementById('settings-identities');
    const previous = {
      current: identityState.current,
      switcher: [...switcher.childNodes],
      settings: [...settings.childNodes],
    };
    const photos = {
      'avatar-first': await jpeg(0),
      'avatar-second': await jpeg(255),
      'avatar-empty': new ArrayBuffer(0),
    };
    const items = [
      identity('avatar-first', 'a'),
      identity('avatar-second', 'b'),
      identity('avatar-empty', 'c'),
    ];
    const { call, commands, render } = avatarRenderer(
      items,
      photos,
      switcher,
      settings,
      identityState,
    );
    try {
      const initial = await render('avatar-first', [0, 255, null]);
      await checkPickerNative(initial.buttons, [0, 255, null]);
      await checkSettingsNative(initial.rows, [0, 255, null]);
      await checkLinkAvatar(call, identityState);
      await checkRemovalAvatar(call);
      await render('avatar-second', [0, 255, null]);
      await render('avatar-first', [0, 255, null]);
      if (commands.some((command) => command.includes('peer') || command.includes('fetch'))) {
        throw new Error('Local identity avatars touched peer or network commands');
      }
    } finally {
      identityState.current = previous.current;
      switcher.replaceChildren(...previous.switcher);
      settings.replaceChildren(...previous.settings);
      appApi.showProfilePhotos([], () => Promise.resolve(new ArrayBuffer(0)), [], 6);
      await appApi.ownAvatarsShown;
      await openArea('chats-area');
    }
  };
  smoke.uiSmokeIdentityAvatars = checkIdentityAvatars;
})();
