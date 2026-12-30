(() => {
  smoke.nativeFramePixels = async (name, canvas, points) => {
    let pixels = [];
    await smoke.shot(
      name,
      () => {
        // The caller's render-completion signal has already run.
      },
      async () => {
        const bounds = canvas?.getBoundingClientRect();
        if (!bounds?.width || canvas.hidden) {
          throw new Error(`${name}: no visible native canvas`);
        }
        const nativePoints = points.map(([x, y]) => [
          Math.floor((bounds.left + bounds.width * x) * devicePixelRatio),
          Math.floor((bounds.top + bounds.height * y) * devicePixelRatio),
        ]);
        pixels = await invokeTest('ui_test_pixels', { points: nativePoints });
        if (pixels.length > 0 && pixels.length !== points.length) {
          throw new Error(
            `${name}: native frame returned ${pixels.length}/${points.length} pixels`,
          );
        }
      },
    );
    return pixels;
  };
  const checkCatalogue = async (localization, catalogue, load) => {
    const before = [localization.locale, localization.pseudoLocale, localization.strings];
    const fetch = window.fetch;
    let rejected = false;
    try {
      window.fetch = async () => Response.json(catalogue);
      await load(async () => [false, false]);
    } catch (error) {
      rejected = error instanceof Error && error.message.startsWith('Invalid translation');
    } finally {
      window.fetch = fetch;
    }
    if (
      !rejected ||
      localization.locale !== before[0] ||
      localization.pseudoLocale !== before[1] ||
      localization.strings !== before[2]
    ) {
      throw new Error('Invalid catalogue accepted or changed locale state');
    }
  };
  const checkInterpolation = (localization) => {
    for (const [key, names] of [
      ['stickers.message', ['emoji', 'name']],
      ['profile.photoLabel', ['n', 'count']],
    ]) {
      for (const name of names) {
        if (!localization.strings[key].includes(`{${name}}`)) {
          throw new Error(`Catalogue changed interpolation token: ${key} ${name}`);
        }
      }
    }
  };
  const checkCanvas = (pixels) => {
    const getContext = HTMLCanvasElement.prototype.getContext;
    let rejected = false;
    try {
      HTMLCanvasElement.prototype.getContext = () => null;
      pixels.stickerPixels({ width: 1, height: 1, pixels: [0, 0, 0, 255] }, 'fixture');
    } catch (error) {
      rejected = error instanceof Error && error.message === 'Sticker canvas unavailable';
    } finally {
      HTMLCanvasElement.prototype.getContext = getContext;
    }
    if (!rejected) {
      throw new Error('Unavailable sticker canvas was accepted');
    }
  };
  const checkPhotoFailure = async (draw) => {
    const decode = window.createImageBitmap;
    const canvas = document.createElement('canvas');
    let closed = 0;
    let rejected = false;
    try {
      window.createImageBitmap = async (source) => {
        if (!(source instanceof Blob) || source.type !== 'image/png') {
          throw new Error('Photo fixture did not pass a PNG blob to the decoder');
        }
        return {
          close: () => {
            closed += 1;
          },
        };
      };
      canvas.getContext = () => null;
      await draw(canvas, [], 'image/png');
    } catch (error) {
      rejected = error instanceof Error && error.message === 'Photo canvas unavailable';
    } finally {
      window.createImageBitmap = decode;
    }
    if (!rejected || closed !== 1) {
      throw new Error('Photo canvas failure leaked its bitmap');
    }
  };
  const checkPhotoBytes = async (draw) => {
    const source = document.createElement('canvas');
    source.width = 1;
    source.height = 1;
    const context = source.getContext('2d');
    context.fillStyle = 'rgb(10,20,30)';
    context.fillRect(0, 0, 1, 1);
    const blob = await new Promise((resolve) => source.toBlob(resolve, 'image/png'));
    if (!blob) {
      throw new Error('Photo fixture PNG unavailable');
    }
    const bytes = await blob.arrayBuffer();
    for (const value of [bytes, new Uint8Array(bytes), Array.from(new Uint8Array(bytes))]) {
      const canvas = document.createElement('canvas');
      await draw(canvas, value, 'image/png', 1);
      const pixel = canvas.getContext('2d').getImageData(0, 0, 1, 1).data;
      if (canvas.width !== 1 || canvas.height !== 1 || pixel.join() !== '10,20,30,255') {
        throw new Error('Photo bytes lost their pixel content');
      }
    }
    await checkPhotoFailure(draw);
    return bytes;
  };
  const checkPeerPhotos = async (controller, bytes) => {
    const cards = [0, 1].map(() => {
      const card = document.createElement('div');
      const avatar = document.createElement('span');
      avatar.className = 'avatar';
      card.append(avatar);
      return card;
    });
    const calls = [];
    await controller.showCardPhotos(
      [{ draft: { photos: [[1]] } }, { draft: { photos: [] } }],
      cards,
      async (command, args) => {
        calls.push([command, args]);
        if (command === 'peer_photo') {
          return bytes;
        }
      },
    );
    const expected = [
      ['fetch_peer_photos', { hashes: [[1]], full: false }],
      ['peer_photo', { hash: [1] }],
    ];
    if (
      JSON.stringify(calls) !== JSON.stringify(expected) ||
      !cards[0].querySelector('canvas') ||
      cards[1].querySelector('canvas')
    ) {
      throw new Error('Peer thumbnail lost its hash or card ownership');
    }
  };
  const checkUnavailableMedia = async () => {
    const { identityState } = await import(new URL('identity-state.js', document.baseURI).href);
    const picker = await import(new URL('sticker-picker.js', document.baseURI).href);
    const manager = await import(new URL('stickers.js', document.baseURI).href);
    const cache = await import(new URL('media-cache.js', document.baseURI).href);
    const before = identityState.current;
    let calls = 0;
    const call = async () => {
      calls += 1;
    };
    try {
      identityState.current = null;
      await picker.controller.stickerPicker.open({ peerId: 'fixture-peer', call });
      await manager.controller.stickerCollection.open(call);
      await cache.controller.showMediaCache(call);
      if (
        calls ||
        document.getElementById('sticker-picker').open ||
        document.getElementById('sticker-manager').open ||
        !document.getElementById('media-cache-enabled').disabled
      ) {
        throw new Error('Media operation accepted an unavailable identity');
      }
    } finally {
      identityState.current = before;
    }
  };
  const checkCurrentPhotoRemoval = async (controller, grid, call, writes) => {
    const dialog = document.getElementById('photo-remove-dialog');
    const confirm = document.getElementById('photo-remove-confirm');
    controller.showProfilePhotos([[2]], call, [], 6);
    grid.querySelector('.remove').click();
    document.getElementById('photo-remove-cancel').click();
    confirm.click();
    await controller.profilePhotoChanged;
    if (writes()) {
      throw new Error('Cancelled photo confirmation removed a photo');
    }
    grid.querySelector('.remove').click();
    const { identityState } = await import(new URL('identity-state.js', document.baseURI).href);
    identityState.generation += 1;
    confirm.click();
    await controller.profilePhotoChanged;
    if (writes()) {
      throw new Error('Photo confirmation ignored its opening generation');
    }
    grid.querySelector('.remove').click();
    dialog.dispatchEvent(new Event('close'));
    if (!dialog.open || dialog.hidden) {
      throw new Error('Old close event hid a new photo dialog');
    }
    confirm.click();
    confirm.click();
    await controller.profilePhotoChanged;
    if (writes() !== 1) {
      throw new Error('Current photo confirmation did not remove exactly once');
    }
  };
  const restoreProfilePhotos = async (controller, owner) => {
    if (owner?.status !== 'ready') {
      controller.showProfilePhotos();
      return;
    }
    const { invoke } = await import(new URL('ipc.js', document.baseURI).href);
    const view = await invoke('load_profile');
    controller.showProfilePhotos(
      view.draft.photos,
      invoke,
      view.photoRevision,
      view.maxProfilePhotos,
    );
  };
  const checkPhotoRemovalOwner = async () => {
    const { identityState } = await import(new URL('identity-state.js', document.baseURI).href);
    const app = await import(new URL('app.js', document.baseURI).href);
    const { controller } = await import(new URL('profile-photos.js', document.baseURI).href);
    const before = {
      current: identityState.current,
      generation: identityState.generation,
      busy: app.profileBusy,
    };
    const grid = document.getElementById('profile-photos');
    let writes = 0;
    const call = async (command) => {
      if (command === 'remove_profile_photo') {
        writes += 1;
      }
      if (command === 'own_avatar' || command === 'profile_photo') {
        throw new Error('Fixture has no image bytes');
      }
      return { draft: { photos: [] }, maxProfilePhotos: 6 };
    };
    try {
      identityState.current = {
        status: 'ready',
        peerId: 'a'.repeat(64),
        mode: 'file',
        slot: 'first',
      };
      identityState.generation += 1;
      app.setProfileBusy(false);
      controller.showProfilePhotos([[1]], call, [], 6);
      await Promise.all([
        controller.ownAvatarsShown,
        ...[...grid.children].map((tile) => tile.ready),
      ]);
      grid.querySelector('.remove').click();
      identityState.current = {
        status: 'ready',
        peerId: 'b'.repeat(64),
        mode: 'file',
        slot: 'second',
      };
      identityState.generation += 1;
      document.dispatchEvent(new Event('dyapp:identity-change'));
      document.getElementById('photo-remove-confirm').click();
      await controller.profilePhotoChanged;
      if (writes) {
        throw new Error('Stale photo confirmation changed another identity');
      }
      await checkCurrentPhotoRemoval(controller, grid, call, () => writes);
    } finally {
      document.getElementById('photo-remove-dialog').close();
      identityState.current = before.current;
      identityState.generation = before.generation;
      await restoreProfilePhotos(controller, before.current);
      app.setProfileBusy(before.busy);
    }
  };
  const checkChatRow = (build, strings) => {
    const message = {
      groupId: [],
      author: 'a'.repeat(64),
      id: [],
      text: 'row preview',
      edited: false,
      deleted: false,
      unread: false,
      forwarded: false,
      delivery: null,
      read: false,
      sentAtMs: 1,
      photo: null,
      sticker: null,
      sharedPeer: null,
    };
    let opened = 0;
    const row = build(
      {
        peerId: 'b'.repeat(64),
        state: 'requestReceived',
        lastMessage: message,
        preview: { body: { kind: 'text', text: 'row preview' }, forwarded: false, sentAtMs: 1 },
        unreadCount: 2,
        activeRecently: true,
        muted: true,
      },
      () => {
        opened += 1;
      },
    );
    if (
      row.dataset.peerId !== 'b'.repeat(64) ||
      !row.textContent.includes(strings['chats.state.requestReceived']) ||
      !row.textContent.includes(strings['chats.active']) ||
      !row.textContent.includes(strings['chats.muted']) ||
      row.querySelector('.chat-preview').textContent !== 'row preview' ||
      row.querySelector('.meta .badge').textContent !== '2' ||
      !row.querySelector('.meta .caption').textContent
    ) {
      throw new Error('Chat row lost its identity, preview or status metadata');
    }
    row.click();
    if (opened !== 1) {
      throw new Error('Chat row did not retain its opening callback');
    }
  };
  const checkMissingScaleSelection = (scale, scales, fields, profileForm) => {
    const key = fields.scaleKey(scale.key);
    const id = scale.key === 'relationship_goal' ? 'goal' : scale.key;
    const select = document.getElementById(`profile-${id}`);
    select.value = '999';
    if (select.selectedIndex !== -1 || select.value !== '' || Number(select.value) !== 0) {
      throw new Error('Missing-option counterexample was not established by the real select');
    }
    let refused = false;
    try {
      profileForm.readScales(scales);
    } catch {
      refused = true;
    }
    if (!refused) {
      throw new Error(`Missing ${key} selection became an implicit unset`);
    }
    select.value = '0';
    const draft = profileForm.readScales(scales);
    if (
      draft[key] !== 0 ||
      scales.some((other) => other !== scale && draft[fields.scaleKey(other.key)] !== 7)
    ) {
      throw new Error('Explicit unset changed other profile selections');
    }
    select.value = '7';
  };
  const checkChoiceCancel = (fixture) => {
    const cancel = fixture.querySelector('#profile-goal-picker-cancel');
    const expected = appApi.strings['profile.cancel'];
    if (!expected || cancel?.textContent !== expected) {
      throw new Error('Native profile choice Cancel is missing or incorrectly localized');
    }
  };
  const checkProfileScales = async () => {
    const fields = await import(new URL('profile-fields.js', document.baseURI).href);
    const { profileForm } = await import(new URL('profile-form.js', document.baseURI).href);
    const keys = [
      'gender',
      'orientation',
      'relationship_goal',
      'role_preference',
      'career_ambition',
      'financial_philosophy',
      'employment_status',
      'fitness_level',
      'zodiac',
      'smoking',
      'drinking',
      'tattoos',
      'marital_status',
      'pets',
    ];
    const scales = keys.map((key, field) => ({
      key,
      field,
      ordered: false,
      choices: [{ code: 7, key: 'fixture' }],
    }));
    const fixture = document.createElement('div');
    fixture.hidden = true;
    fixture.append(...scales.map((scale) => profileForm.scaleRow(scale, {})));
    for (const select of fixture.querySelectorAll('select')) {
      select.value = '7';
    }
    document.body.prepend(fixture);
    try {
      checkChoiceCancel(fixture);
      const draft = profileForm.readScales(scales);
      if (keys.some((key) => draft[fields.scaleKey(key)] !== 7)) {
        throw new Error('Profile scale values changed during serialization');
      }
      let rejected = 0;
      try {
        fields.scaleKey('unknown_scale');
      } catch {
        rejected += 1;
      }
      try {
        profileForm.readScales(scales.slice(1));
      } catch {
        rejected += 1;
      }
      if (rejected !== 2) {
        throw new Error('Unknown or missing profile scales were accepted');
      }
      for (const scale of scales) {
        checkMissingScaleSelection(scale, scales, fields, profileForm);
      }
    } finally {
      fixture.remove();
    }
  };
  smoke.checkModuleBindings = async () => {
    const [localization, interests, pixels, fields, form, seeking, peers, input] =
      await Promise.all([
        import(new URL('locale.js', document.baseURI).href),
        import(new URL('profile-interests.js', document.baseURI).href),
        import(new URL('sticker-pixels.js', document.baseURI).href),
        import(new URL('profile-fields.js', document.baseURI).href),
        import(new URL('profile-form.js', document.baseURI).href),
        import(new URL('profile-seeking.js', document.baseURI).href),
        import(new URL('peer-labels.js', document.baseURI).href),
        import(new URL('profile-input.js', document.baseURI).href),
      ]);
    if (
      localization.strings !== appApi.strings ||
      localization.locale !== appApi.locale ||
      localization.pseudoLocale !== appApi.pseudoLocale ||
      typeof input.profileTextInput !== 'function' ||
      input.profileTextInput !== appBindings.profileTextInput ||
      input.profileInputReady !== appBindings.profileInputReady ||
      input.assessProfileInput !== appBindings.assessProfileInput ||
      interests.showProfileInterests !== appApi.showProfileInterests ||
      pixels.stickerPixels !== appApi.stickerPixels ||
      pixels.stickerBinaryPixels !== appApi.stickerBinaryPixels ||
      fields !== appApi.profileFields ||
      form.profileForm !== appApi.profileForm ||
      seeking.seekingDraft !== appApi.seekingDraft ||
      seeking.showSeeking !== appApi.showSeeking ||
      seeking.seekingFacts !== appApi.seekingFacts ||
      seeking.profileFormValid !== appApi.profileFormValid ||
      peers.shortPeerId !== appApi.shortPeerId
    ) {
      throw new Error('Desktop module startup bridge is inconsistent');
    }
  };
  smoke.checkFoundationContracts = async () => {
    const localization = await import(new URL('locale.js', document.baseURI).href);
    const pixels = await import(new URL('sticker-pixels.js', document.baseURI).href);
    for (const catalogue of [null, [], 'text', { invalid: 1 }]) {
      await checkCatalogue(localization, catalogue, localization.loadLocale);
    }
    checkInterpolation(localization);
    await checkProfileScales();
    checkCanvas(pixels);
    const photos = await import(new URL('chat-photos.js', document.baseURI).href);
    const bytes = await checkPhotoBytes(photos.drawPhoto);
    const peers = await import(new URL('peer-photos.js', document.baseURI).href);
    await checkPeerPhotos(peers.controller, bytes);
    await checkUnavailableMedia();
    await checkPhotoRemovalOwner();
    const rows = await import(new URL('chat-row.js', document.baseURI).href);
    checkChatRow(rows.chatRow, localization.strings);
    const formatting = await import(new URL('formatting.js', document.baseURI).href);
    smoke.checkChatPreviews(rows.chatRow, localization.strings, formatting.chatTime);
  };
})();
