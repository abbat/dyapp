// Profile photo editor smoke phases, preserving draft actions and focus assertions.
(() => {
  const createFixture = async () => {
    const source = document.createElement('canvas');
    source.width = 4;
    source.height = 4;
    source.getContext('2d').fillRect(0, 0, 4, 4);
    const jpeg = await new Promise((resolve) => {
      source.toBlob(resolve, 'image/jpeg');
    });
    const file = new File([jpeg], 'photo.jpg', { type: 'image/jpeg' });
    const bytes = await jpeg.arrayBuffer();
    const hashes = [];
    const commands = [];
    const fixture = { refusal: null, revision: 0 };
    const preparation = {
      photo_picked_byte_limit: () => Promise.resolve(64 << 20),
      check_picked_image: () => Promise.resolve(null),
      photo_decode_plan: ({ mime, width, height }) =>
        mime === 'image/jpeg' ? Promise.resolve({ width, height }) : Promise.reject('unsupported'),
    };
    const store = (command, args) => {
      commands.push(command);
      if (command === 'profile_photo' || command === 'own_avatar') {
        return Promise.resolve(bytes);
      }
      if (fixture.refusal) {
        return Promise.reject(fixture.refusal);
      }
      const view = () => ({
        draft: { photos: [...hashes] },
        photoRevision: [fixture.revision],
        maxProfilePhotos: 6,
      });
      if (command === 'load_profile') {
        return Promise.resolve(view());
      }
      const checked = command !== 'add_profile_photo';
      if (checked && String(args.revision) !== String(fixture.revision)) {
        return Promise.reject('photoChanged');
      }
      fixture.revision += 1;
      edits[command]?.(args);
      return Promise.resolve(view());
    };
    const edits = {
      add_profile_photo: () => hashes.push([hashes.length + 1]),
      remove_profile_photo: ({ index }) => hashes.splice(index, 1),
      move_profile_photo: ({ from, to }) => hashes.splice(to, 0, ...hashes.splice(from, 1)),
    };
    const call = (command, args) =>
      Object.hasOwn(preparation, command) ? preparation[command](args) : store(command, args);
    const { strings } = appApi;
    const status = byId('profile-status');
    const add = byId('profile-photo-add');
    const grid = byId('profile-photos');
    return Object.assign(fixture, { file, hashes, commands, call, strings, status, add, grid });
  };
  const checkInvalidPhotos = async (fixture) => {
    const { call, grid, add, status, strings, commands, file } = fixture;
    await openArea('profile-area');
    await checkPhotoMetadata(fixture);
    appApi.showProfilePhotos([], call, [], 6);
    if (grid.children.length > 0 || add.disabled || !byId('profile-photo-limit').hidden) {
      throw new Error('an empty editor did not offer a photo');
    }

    const before = commands.length;
    await appBindings.addProfilePhoto(new File(['text'], 'a.txt', { type: 'text/plain' }), call);
    if (status.textContent !== strings['profile.photoUnsupported'] || commands.length !== before) {
      throw new Error('a wrong file type was not named or reached the core');
    }
    fixture.refusal = 'photoRefused';
    await appBindings.addProfilePhoto(file, call);
    if (status.textContent !== strings['profile.photoRefused'] || grid.children.length > 0) {
      throw new Error('a refused photo was not named or changed the grid');
    }
    fixture.refusal = null;
  };
  const checkPhotoMetadata = async ({ call, file, add, commands }) => {
    for (const maximum of [undefined, 0, -1, 1.5, Number.NaN]) {
      appApi.showProfilePhotos([], call, [], maximum);
      await appApi.ownAvatarsShown;
      const before = commands.length;
      await appBindings.addProfilePhoto(file, call);
      if (!add.disabled || commands.length !== before) {
        throw new Error('unknown photo policy admitted an upload');
      }
    }
    appApi.showProfilePhotos([[1], [2]], call, [], 2);
    await appApi.ownAvatarsShown;
    const full = commands.length;
    await appBindings.addProfilePhoto(file, call);
    if (!add.disabled || commands.length !== full) {
      throw new Error('supplied photo limit was replaced by a local constant');
    }
    appApi.showProfilePhotos([[1]], call, [], 2);
    if (add.disabled) {
      throw new Error('a place below the supplied limit stayed unavailable');
    }
    await appApi.ownAvatarsShown;
    const beforeIdentity = commands.length;
    document.dispatchEvent(new Event('dyapp:identity-change'));
    await appBindings.addProfilePhoto(file, call);
    if (!add.disabled || commands.length !== beforeIdentity) {
      throw new Error('identity change retained the preceding photo policy');
    }
  };
  const checkPhotoRemoveGeometry = (tile) => {
    const image = tile.querySelector('canvas').getBoundingClientRect();
    const control = tile.querySelector('.remove');
    const remove = control.getBoundingClientRect();
    const style = getComputedStyle(control);
    if (
      Math.abs(remove.width - 28) > 0.5 ||
      Math.abs(remove.height - 28) > 0.5 ||
      style.borderRadius !== '50%' ||
      style.backgroundColor === style.color ||
      style.zIndex < 1 ||
      style.boxShadow === 'none' ||
      Math.abs(remove.left + remove.width / 2 - image.right) > 1 ||
      Math.abs(remove.top + remove.height / 2 - image.top) > 1
    ) {
      throw new Error('Remove is not a circular upper-right thumbnail control');
    }
    for (const reorder of tile.querySelectorAll('.left, .right')) {
      const other = reorder.getBoundingClientRect();
      if (
        remove.left < other.right &&
        remove.right > other.left &&
        remove.top < other.bottom &&
        remove.bottom > other.top
      ) {
        throw new Error('Remove overlaps a reorder control');
      }
    }
  };
  const checkLegacyInsetRemoveIsRejected = (tile) => {
    const control = tile.querySelector('.remove');
    const previous = control.style.cssText;
    control.style.cssText =
      'width:32px;height:36px;top:4px;inset-inline-end:4px;z-index:auto;box-shadow:none';
    let rejected = false;
    try {
      checkPhotoRemoveGeometry(tile);
    } catch {
      rejected = true;
    } finally {
      control.style.cssText = previous;
    }
    if (!rejected) {
      throw new Error('legacy inset Remove was accepted');
    }
  };
  const checkPhotoLimit = async (fixture) => {
    const { file, call, grid, add, status, strings } = fixture;
    for (let added = 0; added < 6; added += 1) {
      await appBindings.addProfilePhoto(file, call);
    }
    await Promise.all([...grid.children].map((tile) => tile.ready));
    if (
      grid.children.length !== 6 ||
      !add.disabled ||
      byId('profile-photo-limit').hidden ||
      !byId('profile-photo-hint').hidden
    ) {
      throw new Error('six photos did not disable Add photo with the reason');
    }
    if (status.textContent !== strings['profile.draft']) {
      throw new Error('a photo was not a draft change');
    }
    if (grid.children[0].querySelector('canvas').hidden) {
      throw new Error('a stored photo was not drawn');
    }
    for (const tile of grid.children) {
      checkPhotoRemoveGeometry(tile);
    }
    checkLegacyInsetRemoveIsRejected(grid.children[0]);
    if (grid.children[0].querySelector('.left') || grid.children[5].querySelector('.right')) {
      throw new Error('a photo offered a move past the end');
    }
    await smoke.shot('profile-photos');
  };
  const checkPhotoReorderAndRemoval = async (fixture) => {
    const { grid, hashes, add } = fixture;
    grid.children[0].querySelector('.right').click();
    await appApi.profilePhotoChanged;
    if (String(hashes.slice(0, 2)) !== '2,1') {
      throw new Error('Move right did not reorder the draft');
    }
    if (!grid.children[1].contains(document.activeElement)) {
      throw new Error('the move lost the focus');
    }
    const dialog = byId('photo-remove-dialog');
    grid.children[0].querySelector('.remove').click();
    if (!dialog.open || document.activeElement !== byId('photo-remove-cancel')) {
      throw new Error('removal did not ask first with Cancel focused');
    }
    await smoke.shot('photo-remove-dialog');
    byId('photo-remove-cancel').click();
    if (dialog.open || hashes.length !== 6) {
      throw new Error('Cancel removed a photo');
    }
    grid.children[0].querySelector('.remove').click();
    byId('photo-remove-confirm').click();
    await appApi.profilePhotoChanged;
    if (hashes.length !== 5 || add.disabled || document.activeElement !== add) {
      throw new Error('removal did not free a place and move the focus to Add photo');
    }
    await checkStalePhotoRemoval(fixture);
    // Enter busy state before pending avatar draws get another microtask.
    return checkPhotoBusy(fixture);
  };
  const checkStalePhotoRemoval = async (fixture) => {
    const { grid, hashes, status, strings, commands } = fixture;
    const removal = 'remove_profile_photo';
    const removals = () => commands.filter((name) => name === removal).length;
    const before = removals();
    grid.children[0].querySelector('.remove').click();
    // Another window reorders the photos while this confirmation is open.
    hashes.reverse();
    fixture.revision += 1;
    const reordered = String(hashes);
    byId('photo-remove-confirm').click();
    await appApi.profilePhotoChanged;
    if (hashes.length !== 5 || String(hashes) !== reordered || removals() !== before + 1) {
      throw new Error('a stale removal changed the photos or was retried');
    }
    const reason = strings['profile.photoChanged'];
    const reloaded = commands.lastIndexOf('load_profile') > commands.lastIndexOf(removal);
    if (status.textContent !== reason || !reloaded) {
      throw new Error('a stale removal did not show the current list with the reason');
    }
    grid.children[0].querySelector('.right').click();
    await appApi.profilePhotoChanged;
    const moved = String(hashes[1]) === reordered.split(',')[0];
    if (!moved || status.textContent !== strings['profile.draft']) {
      throw new Error('the refreshed list did not accept the next action');
    }
  };
  const checkPhotoBusy = async (fixture) => {
    const { commands, file, call, add } = fixture;
    appBindings.setProfileBusy(true);
    if (!add.disabled) {
      throw new Error('Add photo stayed enabled while busy');
    }
    const before = commands.length;
    await appBindings.addProfilePhoto(file, call);
    if (commands.length !== before) {
      throw new Error('a photo changed while the form was busy');
    }
    await checkOwnAvatarPaint(fixture);
    appBindings.setProfileBusy(false);
    if (add.disabled) {
      throw new Error('Add photo stayed disabled after the form was free');
    }
  };
  const checkOwnNativeAvatar = async (name, avatar) => {
    const [pixel] = await smoke.nativeFramePixels(name, avatar.querySelector('canvas'), [
      [0.5, 0.5],
    ]);
    if (pixel && (pixel[3] !== 255 || pixel[0] > 2 || pixel[1] > 2 || pixel[2] > 2)) {
      throw new Error(`${name}: native own avatar has RGBA ${pixel.join(',')}; expected black`);
    }
  };
  const checkOwnAvatarPaint = async ({ call, commands }) => {
    const avatar = document.querySelector('#sidebar-identity .avatar');
    await appApi.ownAvatarsShown;
    const letters = avatar.querySelector('[data-avatar-letters]');
    if (!avatar.querySelector('canvas') || !letters?.hidden || !letters.textContent) {
      throw new Error('the identity photo did not hide its letter fallback');
    }
    if (commands.some((name) => name.includes('peer') || name.includes('fetch'))) {
      throw new Error('the own photo touched a peer or node command');
    }
    await checkOwnNativeAvatar('sidebar-own-avatar', avatar);
    await openArea('search-area');
    await openArea('profile-area');
    await appApi.ownAvatarsShown;
    await checkOwnNativeAvatar('sidebar-own-avatar-navigation', avatar);
    await invokeTest('ui_test_hide', { close: false, restore: false });
    await invokeTest('ui_test_restored');
    await checkOwnNativeAvatar('sidebar-own-avatar-window-restored', avatar);
    appApi.showProfilePhotos([], () => Promise.resolve(new ArrayBuffer(0)), [], 6);
    await appApi.ownAvatarsShown;
    if (avatar.querySelector('canvas') || letters.hidden) {
      throw new Error('an identity without photos did not restore its letters');
    }
    appApi.showProfilePhotos([[1]], () => Promise.resolve(new ArrayBuffer(0)), [], 6);
    await appApi.ownAvatarsShown;
    if (avatar.querySelector('canvas') || letters.hidden) {
      throw new Error('an undecodable identity photo did not restore its letters');
    }
    appApi.showProfilePhotos([], call, [], 6);
    await appApi.ownAvatarsShown;
  };
  const checkPhotoPublication = async (fixture) => {
    const { status, strings } = fixture;
    if (
      !appBindings
        .publicFields({
          name: '',
          photos: [[1], [2]],
          birthYear: null,
          birthMonth: null,
          birthDay: null,
        })
        .includes(`${strings['profile.photos']}: 2`)
    ) {
      throw new Error('the publish dialog did not count the photos');
    }
    appBindings.profileFailure('full');
    if (status.textContent !== strings['profile.full']) {
      throw new Error('a full node was not named');
    }
    await appBindings.showProfile();
    const kept = document.getElementById('birth-year').value;
    document.getElementById('birth-year').value = '1971';
    await appBindings.profileFailure('changed');
    if (
      status.textContent !== strings['profile.changed'] ||
      document.getElementById('birth-year').value !== kept
    ) {
      throw new Error('a profile from another device was not shown in place of the edit');
    }
  };
  const matchesControlHintGap = (control, hint) => {
    const gap = hint.getBoundingClientRect().top - control.getBoundingClientRect().bottom;
    const token = getComputedStyle(document.documentElement).getPropertyValue('--space-1');
    return Math.abs(gap - Number.parseFloat(token)) < 0.5;
  };
  const checkControlHintSpacing = async ({ call }) => {
    await openArea('profile-area');
    appApi.showProfilePhotos([], call, [], 6);
    const add = byId('profile-photo-add');
    const hint = byId('profile-photo-hint');
    if (
      !matchesControlHintGap(add, hint) ||
      !matchesControlHintGap(byId('profile-name'), byId('profile-name-hint'))
    ) {
      throw new Error('A profile control hint does not use the shared gap');
    }
    hint.classList.remove('control-hint');
    try {
      if (matchesControlHintGap(add, hint)) {
        throw new Error('An unspaced hint passed the gate');
      }
    } finally {
      hint.classList.add('control-hint');
    }
  };
  smoke.uiSmokeProfilePhotos = async () => {
    const fixture = await createFixture();
    await checkControlHintSpacing(fixture);
    await checkInvalidPhotos(fixture);
    await checkPhotoLimit(fixture);
    await checkPhotoReorderAndRemoval(fixture);
    await checkPhotoPublication(fixture);
  };
})();
