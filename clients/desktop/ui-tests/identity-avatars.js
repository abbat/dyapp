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
    };
    try {
      await render('avatar-first', [0, 255, null]);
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
    }
  };
  smoke.uiSmokeIdentityAvatars = checkIdentityAvatars;
})();
