// Peer photo smoke phases, retaining download policy, retries and gallery assertions.
(() => {
  const createBytes = async () => {
    const source = document.createElement('canvas');
    source.width = 4;
    source.height = 4;
    const context = source.getContext('2d');
    context.fillStyle = 'red';
    context.fillRect(0, 0, 4, 4);
    const jpeg = await new Promise((resolve) => {
      source.toBlob(resolve, 'image/jpeg');
    });
    return jpeg.arrayBuffer();
  };
  const checkRedFrame = async (name, canvas) => {
    const [pixel] = await smoke.nativeFramePixels(name, canvas, [[0.5, 0.5]]);
    if (pixel && (pixel[3] !== 255 || pixel[0] <= pixel[2] + 64)) {
      throw new Error(`${name}: native frame has no red photo pixel: ${pixel.join(',')}`);
    }
  };
  const createCall = (fixture) => {
    const { fetches, held, refused, chatRows, bytes } = fixture;
    const handlers = {
      fetch_peer_photos: (args) => {
        fetches.push(args);
        for (const hash of args.hashes) {
          if (!refused.has(hash[0])) {
            held.add(hash[0]);
          }
        }
        return Promise.resolve();
      },
      peer_photo: ({ hash }) =>
        held.has(hash[0]) ? Promise.resolve(bytes) : Promise.reject('notFound'),
      peer_photo_auto: () => Promise.resolve(fixture.auto),
      chat_history: () =>
        Promise.resolve({
          state: fixture.state || 'open',
          messages: [],
          activeRecently: false,
          muted: false,
        }),
      mark_chat_read: () => Promise.resolve(0),
      chat_rows: () => Promise.resolve(chatRows),
      contact_names: () =>
        Promise.resolve(
          chatRows.map(({ peerId }, index) => ({
            peerId,
            name: '',
            verified: null,
            photo: index ? [] : [9],
          })),
        ),
    };
    return (command, args) =>
      Object.hasOwn(handlers, command) ? handlers[command](args) : Promise.reject('unsupported');
  };
  const createFixture = async () => {
    const bytes = await createBytes();
    const fetches = [];
    const held = new Set();
    const refused = new Set();
    const chatRows = ['ab', 'cd'].map((byte) => ({
      peerId: byte.repeat(32),
      state: 'open',
      lastMessage: null,
      preview: { body: { kind: 'empty' }, forwarded: false, sentAtMs: null },
      unreadCount: 0,
      activeRecently: false,
    }));
    const fixture = { auto: false, state: 'open', bytes, fetches, held, refused, chatRows };
    const call = createCall(fixture);
    const person = (byte, photos, fullPhotos) => ({
      peerId: byte.repeat(32),
      version: 1,
      place: '',
      fullPhotos,
      draft: { photos, gender: 0, birthYear: null, birthMonth: null, birthDay: null },
    });
    const { strings } = appApi;
    const found = person('ab', [[1], [2]], [[3], [4]]);
    const card = appBindings.resultCard(found, 'peer-photo-card');
    const avatar = card.querySelector('.avatar');
    const letters = avatar.textContent;

    return Object.assign(fixture, {
      call,
      person,
      strings,
      found,
      card,
      avatar,
      letters,
    });
  };
  const checkCardPhotos = async (fixture) => {
    const { refused, found, card, call, avatar, letters, fetches } = fixture;
    refused.add(1);
    await appApi.showCardPhotos([found], [card], call);
    if (avatar.querySelector('canvas') || avatar.textContent !== letters) {
      throw new Error('a refused thumbnail did not leave the letters');
    }
    refused.clear();
    await appApi.showCardPhotos([found], [card], call);
    if (!avatar.querySelector('canvas')) {
      throw new Error('the next view did not retry the thumbnail');
    }
    if (fetches.some(({ hashes, full }) => full || String(hashes) !== '1')) {
      throw new Error('a list asked for more than the first thumbnail');
    }
  };
  const checkCardPhotoBatches = async ({ person, bytes }) => {
    const found = Array.from({ length: 257 }, () => person('ab', [[1]], []));
    const cards = found.map((entry) => appBindings.resultCard(entry, 'peer-photo-card'));
    const batches = [];
    let reads = 0;
    const call = (command, args) => {
      if (command === 'fetch_peer_photos') {
        batches.push([args.hashes.length, reads]);
        return Promise.resolve();
      }
      reads += 1;
      return reads === 257 ? Promise.resolve(bytes) : Promise.reject('notFound');
    };
    await appApi.showCardPhotos(found, cards, call);
    if (JSON.stringify(batches) !== '[[256,0],[1,256]]' || !cards[256].querySelector('canvas')) {
      throw new Error('card photos did not finish drawing each batch before fetching the next');
    }
    const generation = appBindings.identityGeneration;
    try {
      await appApi.showCardPhotos(found, cards, () => {
        appBindings.identityGeneration += 1;
        batches.push('retired');
        return Promise.resolve();
      });
      if (batches.length !== 3) {
        throw new Error('a retired card batch issued more requests');
      }
    } finally {
      appBindings.identityGeneration = generation;
    }
  };
  const checkChatPhotos = async (fixture) => {
    const { call, chatRows } = fixture;
    const [photoPeer] = chatRows.map((row) => row.peerId);
    await openArea('chats-area');
    await appApi.chatsDone;
    await appApi.showChats(call);
    await appApi.chatPhotosShown;
    const [shownRow, plainRow] = chatRows.map(({ peerId }) => liveRow('chat-list', peerId));
    if (
      !shownRow.querySelector('.avatar canvas') ||
      plainRow.querySelector('canvas') ||
      !plainRow.querySelector('.avatar').textContent
    ) {
      throw new Error('a chat row did not show its photo, or letters without one');
    }
    await checkRedFrame('chat-row-photo', shownRow.querySelector('.avatar canvas'));
    await openArea('search-area');
    await openArea('chats-area');
    await appApi.showChats(call);
    await appApi.chatPhotosShown;
    await checkRedFrame(
      'chat-row-photo-restored',
      liveRow('chat-list', photoPeer).querySelector('.avatar canvas'),
    );
    chatRows[0].state = 'requestReceived';
    await appApi.showChats(call);
    await appApi.chatPhotosShown;
    await checkRedFrame(
      'chat-request-photo',
      liveRow('chats-requests', photoPeer).querySelector('.avatar canvas'),
    );
    chatRows[0].state = 'open';
    await appApi.showChats(call);
  };
  const checkLikedPhotos = async (fixture) => {
    const { found, call } = fixture;
    const list = byId('chats-liked-list');
    const previous = { nodes: [...list.childNodes], hidden: list.hidden };
    try {
      await openArea('chats-area');
      const card = appBindings.resultCard(found, 'liked-peer-photo');
      list.replaceChildren(card);
      list.hidden = false;
      await appApi.showCardPhotos([found], [card], call);
      await appApi.chatPhotosShown;
      await checkRedFrame('liked-photo-initial', card.querySelector('.avatar canvas'));
      list.hidden = true;
      await smoke.shot('liked-photo-collapsed');
      list.hidden = false;
      await appApi.chatPhotosShown;
      await checkRedFrame('liked-photo-expanded', card.querySelector('.avatar canvas'));
      await openArea('search-area');
      await openArea('chats-area');
      await appApi.chatPhotosShown;
      await checkRedFrame('liked-photo-restored', card.querySelector('.avatar canvas'));
    } finally {
      list.replaceChildren(...previous.nodes);
      list.hidden = previous.hidden;
    }
  };
  const checkMeteredPhotos = async (fixture) => {
    const { card, fetches, held, refused, found, call, strings } = fixture;
    await openArea('search-area');
    byId('search-results').append(card);
    const main = document.querySelector('#view-photos .main');
    const thumbs = document.querySelectorAll.bind(document, '#view-photos .thumbs button');
    const load = byId('view-photo-load');
    fetches.length = 0;
    held.clear();
    refused.add(3);
    appBindings.openFound(found, card, call);
    await appApi.peerPhotosShown;
    if (fetches.some(({ full }) => full) || !main.querySelector('canvas') || load.hidden) {
      throw new Error(
        'on a metered network the view did not wait for a tap with the thumbnail shown',
      );
    }
    if (
      thumbs().length !== 2 ||
      !thumbs()[0].hasAttribute('aria-current') ||
      main.getAttribute('aria-label') !==
        strings['profile.photoLabel'].replace('{n}', '1').replace('{count}', '2')
    ) {
      throw new Error('the gallery did not name the photo or mark it current');
    }
    Object.assign(fixture, { main, thumbs, load });
  };
  const checkFoundNativeFrames = async (fixture) => {
    const { found, card, avatar, call, main, thumbs } = fixture;
    byId('view-back').click();
    await checkRedFrame('search-card-photo', avatar.querySelector('canvas'));
    appBindings.openFound(found, card, call);
    await appApi.peerPhotosShown;
    await checkRedFrame('found-main-photo', main.querySelector('canvas'));
    for (const [index, thumbnail] of [...thumbs()].entries()) {
      await checkRedFrame(`found-gallery-photo-${index + 1}`, thumbnail.querySelector('canvas'));
    }
    await openArea('chats-area');
    await openArea('search-area');
    await appApi.peerPhotosShown;
    await checkRedFrame('found-main-photo-restored', main.querySelector('canvas'));
    for (const [index, thumbnail] of [...thumbs()].entries()) {
      await checkRedFrame(
        `found-gallery-photo-restored-${index + 1}`,
        thumbnail.querySelector('canvas'),
      );
    }
    byId('view-back').click();
    await checkRedFrame('search-card-photo-restored', avatar.querySelector('canvas'));
    appBindings.openFound(found, card, call);
    await appApi.peerPhotosShown;
  };
  const checkFullPhotoRetry = async (fixture) => {
    const { refused, load, main, fetches, thumbs, strings } = fixture;
    load.click();
    await appApi.peerPhotoLoaded;
    if (
      byId('view-status').textContent !== strings['view.photoFailed'] ||
      load.hidden ||
      load.disabled ||
      document.activeElement !== load
    ) {
      throw new Error('a failed full photo did not say so and offer the button again');
    }
    refused.clear();
    load.click();
    await appApi.peerPhotoLoaded;
    if (
      !load.hidden ||
      document.activeElement !== main ||
      !fetches.at(-1).full ||
      String(fetches.at(-1).hashes) !== '3'
    ) {
      throw new Error('a tap did not load the full photo and move the focus to it');
    }
    await smoke.shot('peer-photos');
    thumbs()[1].click();
    await appApi.peerPhotoChosen;
    if (
      load.hidden ||
      thumbs()[0].hasAttribute('aria-current') ||
      !thumbs()[1].hasAttribute('aria-current')
    ) {
      throw new Error('the second photo was not chosen or waited for no tap');
    }
  };
  const checkAutomaticPhotos = async (fixture) => {
    const { held, refused, person, card, call, main, load, found, fetches } = fixture;
    fixture.auto = true;
    held.clear();
    refused.add(5);
    const missing = person('cd', [[5]], [[6]]);
    appBindings.openFound(missing, card, call);
    if (main.querySelector('canvas')) {
      throw new Error('the last profile stayed under the new name');
    }
    await appApi.peerPhotosShown;
    if (!load.hidden || !held.has(6)) {
      throw new Error('a free network did not load the full photo');
    }
    refused.clear();
    held.delete(6);
    refused.add(6);
    await appApi.showFoundPhotos(missing, call);
    if (!main.querySelector('canvas') || !load.hidden) {
      throw new Error('the next view did not retry, or a free network offered a tap');
    }
    refused.clear();
    await appApi.showFoundPhotos(found, call);
    if (fetches.at(-1).hashes[0][0] !== 3 || !fetches.at(-1).full) {
      throw new Error('a free network did not fetch the full photo without a tap');
    }
  };
  const checkThumbnailNames = async (fixture) => {
    const { person, call, strings } = fixture;
    await appApi.showFoundPhotos(person('ef', [[1], [2]], [[], []]), call);
    const [fallback, photo] = document.querySelectorAll('#view-photos .thumbs button');
    const label = (n) => strings['profile.photoLabel'].replace('{n}', n).replace('{count}', '2');
    if (
      !fallback.textContent ||
      fallback.querySelector('canvas') ||
      fallback.getAttribute('aria-label') !== `${fallback.textContent}: ${label('1')}` ||
      !photo.querySelector('canvas') ||
      photo.textContent ||
      photo.getAttribute('aria-label') !== label('2')
    ) {
      throw new Error('Thumbnail names lost visible letters or retained hidden ones');
    }
  };
  const checkHeaderNativeFrame = (name) =>
    checkRedFrame(name, byId('chat-peer-avatar').querySelector('canvas'));
  const checkVerificationNativeFrames = async (fixture) => {
    const { found, card, call } = fixture;
    appBindings.openFound(found, card, call);
    await appApi.peerPhotosShown;
    await appBindings.confirmContact(() => Promise.resolve({ ...found, version: 2 }));
    await appApi.peerPhotosShown;
    const currentMain = () => document.querySelector('#view-photos .main');
    await checkRedFrame('verification-photo-confirmed', currentMain().querySelector('canvas'));
    await openArea('chats-area');
    await openArea('search-area');
    await appApi.peerPhotosShown;
    await checkRedFrame(
      'verification-photo-confirmed-restored',
      currentMain().querySelector('canvas'),
    );
    await appBindings.removeMark(() => Promise.resolve());
    await appApi.peerPhotosShown;
    await checkRedFrame('verification-photo-unverified', currentMain().querySelector('canvas'));
    await openArea('chats-area');
    await openArea('search-area');
    await appApi.peerPhotosShown;
    await checkRedFrame(
      'verification-photo-unverified-restored',
      currentMain().querySelector('canvas'),
    );
  };
  const checkHeaderPhotos = async (fixture) => {
    await openArea('chats-area');
    const { chatRows, call } = fixture;
    const [first, second] = chatRows.map(({ peerId }) => peerId);
    const avatar = byId('chat-peer-avatar');
    for (const state of ['open', 'none', 'requestSent']) {
      fixture.state = state;
      await appBindings.openChat(first, call);
      await appBindings.chatHeaderPhotoShown;
      if (!avatar.querySelector('canvas') || avatar.getAttribute('aria-hidden') !== 'true') {
        throw new Error(`chat header has no decorative peer photo in ${state}`);
      }
      if (state === 'open') {
        await checkHeaderNativeFrame('chat-header-photo');
      }
    }
    fixture.state = 'open';
    await appBindings.openChat(second, call);
    await appBindings.chatHeaderPhotoShown;
    if (avatar.querySelector('canvas') || !avatar.textContent) {
      throw new Error('chat header lost the no-photo letters');
    }
    await openArea('search-area');
    await openArea('chats-area');
    await appBindings.openChat(first, call);
    await appBindings.chatHeaderPhotoShown;
    await checkHeaderNativeFrame('chat-header-photo-restored');
  };
  const checkStaleHeaderPhoto = async (fixture) => {
    const { chatRows, call, bytes } = fixture;
    const [first, second] = chatRows.map(({ peerId }) => peerId);
    const held = smoke.pendingSmokeCall();
    const slowCall = (command, args) =>
      command === 'peer_photo' ? held.call() : call(command, args);
    const opening = appBindings.openChat(first, slowCall);
    await held.started;
    const ready = appBindings.chatHeaderPhotoShown;
    await appBindings.openChat(second, call);
    await appBindings.chatHeaderPhotoShown;
    held.resolve(bytes);
    await Promise.all([opening, ready]);
    const avatar = byId('chat-peer-avatar');
    if (avatar.querySelector('canvas') || !avatar.textContent) {
      throw new Error('late peer photo painted the replacement chat header');
    }
  };
  const checkMissingPhoto = async (fixture) => {
    const { held, refused, person, call, main, card } = fixture;
    held.clear();
    refused.add(1);
    await appApi.showFoundPhotos(person('ef', [[1]], [[]]), call);
    if (
      main.querySelector('canvas') ||
      main.getAttribute('aria-hidden') !== 'true' ||
      !main.textContent ||
      document.querySelectorAll('#view-photos .thumbs button').length > 0
    ) {
      throw new Error('a missing photo did not show the letters');
    }
    await checkThumbnailNames(fixture);
    byId('view-back').click();
    card.remove();
  };
  smoke.uiSmokePeerPhotos = async () => {
    const fixture = await createFixture();
    await checkCardPhotos(fixture);
    await checkCardPhotoBatches(fixture);
    await checkChatPhotos(fixture);
    await checkLikedPhotos(fixture);
    await checkMeteredPhotos(fixture);
    await checkFoundNativeFrames(fixture);
    await checkFullPhotoRetry(fixture);
    await checkAutomaticPhotos(fixture);
    await checkVerificationNativeFrames(fixture);
    await checkHeaderPhotos(fixture);
    await checkStaleHeaderPhoto(fixture);
    await checkMissingPhoto(fixture);
  };
})();
