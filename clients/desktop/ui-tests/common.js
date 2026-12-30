// Runs in the actual Tauri webview after the bundled page loads.
smoke.fail = (error) =>
  invokeTest('ui_test_result', {
    passed: false,
    peerId: '',
    reason: String(error),
  });
const expectIpcRefusal = async (command, args, expected) => {
  try {
    await invokeTest(command, args);
  } catch (error) {
    if (String(error).toLowerCase().includes(expected)) {
      return;
    }
    throw error;
  }
  throw new Error(`${command} accepted a forbidden request`);
};

smoke.checkIpc = async () => {
  if ('__TAURI__' in window) {
    throw new Error('Unexpected global Tauri API');
  }
  Object.defineProperty(window, '__TAURI__', {
    configurable: true,
    get() {
      throw new Error('Read a replacement global Tauri API');
    },
  });
  try {
    const version = await invokeTest('app_version');
    if (typeof version !== 'string' || !version) {
      throw new Error('Allowed version command failed');
    }
    await expectIpcRefusal('ui_test_denied', {}, 'not allowed');
    await expectIpcRefusal(
      'solve_profile',
      { attested: true, revision: new Array(33).fill(0) },
      'invalid args',
    );
  } finally {
    Reflect.deleteProperty(window, '__TAURI__');
  }
};

// A check that never settles fails by name instead of as a silent process timeout. The timers are
// kept here because some checks replace the global ones.
const CHECK_LIMIT_MS = 100_000;
const { setTimeout: startTimer, clearTimeout: stopTimer } = globalThis;
smoke.timedChecks = (checks) =>
  Object.fromEntries(
    Object.entries(checks).map(([name, check]) => [
      name,
      typeof check === 'function'
        ? async (...args) => {
            let timer;
            const limit = new Promise((_, reject) => {
              timer = startTimer(() => reject(new Error(`${name} did not finish`)), CHECK_LIMIT_MS);
            });
            try {
              return await Promise.race([check(...args), limit]);
            } finally {
              stopTimer(timer);
            }
          }
        : check,
    ]),
  );
// Each observed transition gets the existing check deadline; completion cancels that deadline.
smoke.waitForSignal = (name, signal) => smoke.timedChecks({ [name]: () => signal })[name]();
smoke.withTransition = async (operation, work) => {
  const mark = (phase) => invokeTest('ui_test_transition', { operation, phase });
  await mark('start');
  try {
    const value = await work();
    await mark('done');
    return value;
  } catch (error) {
    await mark('error').catch(() => {
      // Preserve the original error when error marking itself fails.
    });
    throw error;
  }
};
// Create each held promise at invocation time; started acknowledges the first real invocation.
smoke.pendingSmokeCall = () => {
  const pending = {};
  let started;
  pending.started = new Promise((resolve) => {
    started = resolve;
  });
  pending.call = () =>
    new Promise((resolve, reject) => {
      pending.resolve = resolve;
      pending.reject = reject;
      started();
    });
  return pending;
};
const frames = () =>
  new Promise((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(resolve));
  });
const physicalViewport = () => ({
  width: window.innerWidth * window.devicePixelRatio,
  height: window.innerHeight * window.devicePixelRatio,
});
const viewportInsets = async (current) => {
  while (current()) {
    const before = physicalViewport();
    const [native] = await invokeTest('ui_test_window', { set: null });
    const after = physicalViewport();
    if (before.width === after.width && before.height === after.height) {
      return { width: native.width - before.width, height: native.height - before.height };
    }
  }
};
// Derive native/WebView insets from live geometry, then require the actual resize callback.
smoke.resizeWindow = async (set) => {
  let active = true;
  let nativeReady = false;
  let insets;
  let ready;
  const changed = new Promise((resolve) => {
    ready = resolve;
  });
  const check = () => {
    if (
      nativeReady &&
      window.innerWidth === Math.round((set.width - insets.width) / window.devicePixelRatio) &&
      window.innerHeight === Math.round((set.height - insets.height) / window.devicePixelRatio)
    ) {
      ready();
    }
  };
  window.addEventListener('resize', check);
  try {
    insets = await smoke.waitForSignal(
      'viewport geometry',
      viewportInsets(() => active),
    );
    await smoke.waitForSignal(
      'webview resize',
      (async () => {
        await invokeTest('ui_test_window', { set });
        nativeReady = true;
        check();
        await changed;
      })(),
    );
  } catch (error) {
    throw new Error(
      `${error}; requested ${set.width}x${set.height} physical, viewport ${window.innerWidth}x${window.innerHeight} at DPR ${window.devicePixelRatio}`,
    );
  } finally {
    active = false;
    window.removeEventListener('resize', check);
  }
};
const documentFocused = () =>
  new Promise((resolve, reject) => {
    const finish = () => {
      if (!document.hasFocus()) {
        return;
      }
      stopTimer(deadline);
      window.removeEventListener('focus', finish, true);
      resolve();
    };
    const deadline = startTimer(() => {
      window.removeEventListener('focus', finish, true);
      reject(new Error('native document focus deadline'));
    }, 10_000);
    window.addEventListener('focus', finish, true);
    finish();
    if (!document.hasFocus()) {
      invokeTest('ui_test_focus').catch((error) => {
        stopTimer(deadline);
        window.removeEventListener('focus', finish, true);
        reject(error);
      });
    }
  });
// With axe-core loaded (DYAPP_AXE), checks the current screen: WCAG 2.x A/AA (labels and
// contrast included) in the light and dark themes, tab order following the DOM, a visible focus
// ring on every focusable control and no horizontal overflow at 440 px.
const audit = (() => {
  const visible = (element) =>
    element.getClientRects().length > 0 && getComputedStyle(element).visibility === 'visible';
  const auditThemes = async (problems) => {
    const root = document.documentElement;
    const theme = root.dataset.theme;
    try {
      for (const mode of ['light', 'dark']) {
        root.dataset.theme = mode;
        await frames();
        for (const finding of await smoke.accessibility()) {
          problems.push(`${mode} ${finding.rule} ${finding.element}: ${finding.detail}`);
        }
      }
    } finally {
      if (theme) {
        root.dataset.theme = theme;
      } else {
        delete root.dataset.theme;
      }
    }
  };
  const auditTabOrder = (problems) => {
    for (const element of document.querySelectorAll('[tabindex]')) {
      if (element.tabIndex > 0 && visible(element)) {
        problems.push(`tabindex>0 ${element.id || element.tagName}`);
      }
    }
  };
  const focusPaint = (element) => {
    const style = getComputedStyle(element);
    return {
      outline:
        style.outlineStyle !== 'none' && Number.parseFloat(style.outlineWidth) > 0
          ? style.outline
          : 'none',
      shadow: style.boxShadow,
    };
  };
  const hasSingleFocusRing = (element, before) => {
    const after = focusPaint(element);
    const outline = after.outline !== 'none' && after.outline !== before.outline;
    const shadow = after.shadow !== 'none' && after.shadow !== before.shadow;
    return outline !== shadow;
  };
  const auditFocusRing = (problems) => {
    const focusable = 'a[href], button, input, select, textarea, [tabindex]:not([tabindex="-1"])';
    const check = (element) => {
      if (element.disabled || !visible(element)) {
        return;
      }
      if (document.activeElement === element) {
        element.blur();
      }
      const before = focusPaint(element);
      element.focus();
      if (document.activeElement !== element || !element.matches(':focus-visible')) {
        return;
      }
      if (!hasSingleFocusRing(element, before)) {
        problems.push(`expected one focus indicator on ${element.id || element.tagName}`);
      }
    };
    document.querySelectorAll(focusable).forEach(check);
  };
  const auditKeyboard = (problems) => {
    auditTabOrder(problems);
    const before = document.activeElement;
    const [scrollLeft, scrollTop] = [window.scrollX, window.scrollY];
    auditFocusRing(problems);
    if (before?.focus) {
      before.focus();
    } else {
      document.activeElement.blur();
    }
    return [scrollLeft, scrollTop];
  };
  const auditViewport = async (problems, scrollLeft, scrollTop) => {
    const root = document.documentElement;
    const [window0, , { minSize, workArea, frameInsets }] = await invokeTest('ui_test_window');
    const fit = (size) => {
      if (!workArea) {
        return size;
      }
      const [frameWidth, frameHeight] = frameInsets;
      const width = Math.min(size.width, workArea.width - frameWidth);
      const height = Math.min(size.height, workArea.height - frameHeight);
      if (width < minSize[0] || height < minSize[1]) {
        throw new Error(`display work area too small for audit: ${JSON.stringify(workArea)}`);
      }
      return {
        x: Math.max(workArea.x, Math.min(size.x, workArea.x + workArea.width - width - frameWidth)),
        y: Math.max(
          workArea.y,
          Math.min(size.y, workArea.y + workArea.height - height - frameHeight),
        ),
        width,
        height,
      };
    };
    // AppKit can leave the initial frame outside its work area, then constrain it on resize.
    const restore = fit(window0);
    const narrow = Math.round(440 * devicePixelRatio);
    const target = fit({ ...restore, width: narrow, height: minSize[1] });
    if (target.width !== narrow) {
      throw new Error('display work area cannot fit the 440px audit');
    }
    await smoke.resizeWindow(target);
    await frames();
    const overflow = root.scrollWidth - root.clientWidth;
    const wide = [...document.querySelectorAll('body *')]
      .filter((element) => element.scrollWidth > element.clientWidth + 1 && visible(element))
      .slice(-3)
      .map((element) => element.id || element.className || element.tagName);
    await smoke.resizeWindow(restore);
    await frames();
    // Focusing and the narrow window scroll the page; the checks after the audit expect it as it was.
    window.scrollTo(scrollLeft, scrollTop);
    if (overflow > 0) {
      problems.push(`overflow ${overflow}px at 440: ${wide}`);
    }
  };
  let calibration;
  smoke.calibrateAccessibility = () => {
    if (!calibration) {
      calibration = (async () => {
        await documentFocused();
        await document.fonts.ready;
        await paintReady();
        await smoke.accessibilitySelfCheck();
        await smoke.modalAccessibilitySelfCheck();
      })();
    }
    return calibration;
  };
  return async (name) => {
    await smoke.calibrateAccessibility();
    const problems = [];
    await auditThemes(problems);
    await documentFocused();
    const [scrollLeft, scrollTop] = auditKeyboard(problems);
    await auditViewport(problems, scrollLeft, scrollTop);
    if (problems.length > 0) {
      throw new Error(`accessibility ${name}: ${problems.join('; ')}`);
    }
  };
})();
// Audit first, then capture each requested size through the native WebKit snapshot callback.
smoke.shot = async (
  name,
  beforeCapture = () => {
    // The capture hooks are optional.
  },
  afterCapture = () => {
    // The capture hooks are optional.
  },
) => {
  await audit(name);
  const widths = await invokeTest('ui_test_shot', { name });
  if (widths.length === 0) {
    return;
  }
  const [window0] = await invokeTest('ui_test_window', { set: null });
  try {
    for (const width of widths) {
      await smoke.resizeWindow({
        x: 0,
        y: 0,
        width: Math.round(width * devicePixelRatio),
        height: Math.round(1400 * devicePixelRatio),
      });
      beforeCapture();
      await frames();
      await invokeTest('ui_test_shot', { name, width });
      await afterCapture(width);
    }
  } finally {
    await smoke.resizeWindow(window0);
    await frames();
  }
};

(() => {
  const fakeMedia = (getUserMedia) =>
    Object.defineProperty(navigator, 'mediaDevices', {
      configurable: true,
      value: { getUserMedia },
    });
  const checkSafetyInstructionGap = async () => {
    await document.fonts.ready;
    const instruction = document.querySelector(
      '#view-safety-panel [data-i18n="view.safety.compare"]',
    );
    let previous = instruction.previousElementSibling;
    while (previous && previous.getClientRects().length === 0) {
      previous = previous.previousElementSibling;
    }
    if (!previous) {
      throw new Error('safety instruction has no visible preceding block');
    }
    const expected = Number.parseFloat(getComputedStyle(instruction).getPropertyValue('--space-3'));
    const gap = instruction.getBoundingClientRect().top - previous.getBoundingClientRect().bottom;
    if (!Number.isFinite(expected) || expected <= 0 || gap < expected) {
      throw new Error(`safety instruction gap ${gap} is smaller than spacing token ${expected}`);
    }
  };
  const checkNativeSafetyQr = async (qr) => {
    const points = [
      [0.01, 0.01],
      [24 / qr.width, 24 / qr.height],
    ];
    const sample = async (name) => {
      const [quiet, finder] = await smoke.nativeFramePixels(name, qr, points);
      if (
        quiet &&
        (quiet[0] !== 255 ||
          quiet[1] !== 255 ||
          quiet[2] !== 255 ||
          finder[0] !== 0 ||
          finder[1] !== 0 ||
          finder[2] !== 0)
      ) {
        throw new Error(`${name}: native QR lost its quiet zone or finder pattern`);
      }
    };
    await sample('safety-qr-native');
    document.getElementById('view-safety').click();
    await smoke.shot('safety-qr-collapsed');
    document.getElementById('view-safety').click();
    await appApi.safetyDone;
    await sample('safety-qr-native-restored');
  };
  const checkSafetyQr = async () => {
    document.getElementById('view-safety').click();
    await appApi.safetyDone;
    await checkSafetyInstructionGap();
    // Exercise the preview layout without requesting a real camera stream.
    const preview = document.getElementById('view-safety-preview');
    const wasHidden = preview.hidden;
    try {
      preview.hidden = false;
      await checkSafetyInstructionGap();
    } finally {
      preview.hidden = wasHidden;
    }
    const number = document.getElementById('view-safety-number').textContent;
    const qr = document.getElementById('view-safety-qr');
    const pixels = qr.getContext('2d');
    const quiet = pixels.getImageData(0, 0, 1, 1).data;
    const finder = pixels.getImageData(24, 24, 1, 1).data;
    if (
      qr.width < 174 ||
      quiet[0] !== 255 ||
      quiet[1] !== 255 ||
      quiet[2] !== 255 ||
      finder[0] !== 0 ||
      finder[1] !== 0 ||
      finder[2] !== 0
    ) {
      throw new Error('the contact QR lacks a quiet zone or finder pattern');
    }
    if (
      document.getElementById('view-safety-panel').hidden ||
      !/^(?:\d{5} ){11}\d{5}$/u.test(number) ||
      document.getElementById('view-safety').getAttribute('aria-expanded') !== 'true' ||
      !document.querySelector('#view-safety-panel [data-i18n="view.safety.unverified"]').textContent
    ) {
      throw new Error('the unverified safety number was not shown as 12 groups of five digits');
    }
    await checkNativeSafetyQr(qr);
    return { number, qr };
  };
  const checkSafetyScan = async (qr) => {
    const scan = document.getElementById('view-safety-scan-status');
    await appApi.scanQrFile(new File(['not an image'], 'invalid.png', { type: 'image/png' }));
    if (scan.textContent !== appApi.strings['view.safety.scan.loadFailed']) {
      throw new Error('malformed PNG was not reported');
    }
    const png = await new Promise((resolve) => qr.toBlob(resolve, 'image/png'));
    if (!png) {
      throw new Error('could not make the QR fixture PNG');
    }
    // Only the header is needed to exercise pre-decode geometry rejection.
    const oversized = await png.slice(0, 33).arrayBuffer();
    const header = new DataView(oversized);
    header.setUint32(16, 5000);
    header.setUint32(20, 5000);
    await appApi.scanQrFile(new File([oversized], 'oversized.png', { type: 'image/png' }));
    if (scan.textContent !== appApi.strings['view.safety.scan.tooLarge']) {
      throw new Error('oversized PNG geometry was not rejected before bitmap decoding');
    }
    // This search fixture opens our own profile, so both QR directions are identical.
    // Direction rejection for two distinct peers is covered by the Rust safety tests.
    await appApi.scanQrFile(new File([png], 'loopback.png', { type: 'image/png' }));
    if (scan.hidden || scan.textContent !== appApi.strings['view.safety.scan.matched']) {
      throw new Error('loopback QR image did not match');
    }
    await checkSafetyInstructionGap();
    return scan;
  };
  const checkSafetyWording = () => {
    const action = document.getElementById('view-safety').textContent;
    const trusted = document.documentElement.lang.startsWith('ru')
      ? 'надёжному каналу'
      : 'trusted channel';
    if (!action.includes(trusted)) {
      throw new Error('safety entry did not explain the trusted channel');
    }
    for (const key of ['peer.verified', 'peer.unverified']) {
      if (!/contact|контакт/iu.test(appApi.strings[key])) {
        throw new Error(`${key} does not identify the contact mark`);
      }
    }
    if (!/nobody checks|никто/iu.test(document.getElementById('view-claims').textContent)) {
      throw new Error('profile claims were not described as self-reported');
    }
  };
  const checkSafetyConfirm = async (scan) => {
    // Opening the panel marks nothing, Cancel sends nothing, and the real command refuses this
    // own-profile fixture; identity.js answers the command for the other outcomes.
    checkSafetyWording();
    const confirm = document.getElementById('view-confirm');
    const dialog = document.getElementById('verify-dialog');
    const mark = document.getElementById('view-verified');
    if (confirm.hidden || !mark.hidden) {
      throw new Error('opening the safety panel changed the mark');
    }
    confirm.click();
    if (!dialog.open || document.activeElement.id !== 'verify-cancel') {
      throw new Error('verification did not ask first with Cancel focused');
    }
    await smoke.waitForSignal('safety confirmation capture', smoke.shot('search-safety-confirm'));
    const cancelled = new Promise((resolve) => {
      dialog.addEventListener('close', resolve, { once: true });
    });
    document.getElementById('verify-cancel').click();
    await smoke.waitForSignal('safety confirmation close after Cancel', cancelled);
    if (
      dialog.open ||
      confirm.disabled ||
      scan.textContent !== appApi.strings['view.safety.scan.matched']
    ) {
      throw new Error('Cancel did not leave the comparison as it was');
    }
    confirm.click();
    document.getElementById('verify-confirm').click();
    await smoke.waitForSignal('own-profile verification response', appApi.confirmDone);
    if (
      scan.textContent !== appApi.strings['view.safety.confirm.ownPeer'] ||
      !mark.hidden ||
      confirm.disabled ||
      document.activeElement !== confirm
    ) {
      throw new Error('own profile was not refused');
    }
  };
  const checkSafetyCamera = async (scan) => {
    const camera = document.getElementById('view-safety-camera');
    const mediaDescriptor = Object.getOwnPropertyDescriptor(navigator, 'mediaDevices');
    try {
      for (const [name, expected] of [
        ['NotAllowedError', 'denied'],
        ['NotFoundError', 'unavailable'],
      ]) {
        fakeMedia(async () => {
          const error = new Error(name);
          error.name = name;
          throw error;
        });
        camera.click();
        await smoke.waitForSignal(`safety camera ${expected}`, appApi.cameraDone);
        if (scan.textContent !== appApi.strings[`view.safety.camera.${expected}`]) {
          throw new Error(`camera ${name} was not reported`);
        }
      }
      let finishCapture;
      let stopped = false;
      fakeMedia(
        () =>
          new Promise((resolve) => {
            finishCapture = resolve;
          }),
      );
      camera.click();
      camera.click();
      finishCapture({
        getTracks: () => [
          {
            stop: () => {
              stopped = true;
            },
          },
        ],
      });
      await smoke.waitForSignal('cancelled safety camera', appApi.cameraDone);
      if (!stopped || scan.textContent !== appApi.strings['view.safety.camera.stopped']) {
        throw new Error('cancelled camera capture was not stopped');
      }
    } finally {
      if (mediaDescriptor) {
        Object.defineProperty(navigator, 'mediaDevices', mediaDescriptor);
      } else {
        delete navigator.mediaDevices;
      }
    }
  };
  const checkSafetyClipboard = async (number) => {
    const originalTimeout = globalThis.setTimeout;
    const expiries = [];
    globalThis.setTimeout = (callback, delay, ...args) => {
      if (delay === 60_000) {
        expiries.push(callback);
        return 0;
      }
      return originalTimeout(callback, delay, ...args);
    };
    try {
      const copy = document.getElementById('copy-safety-number');
      copy.click();
      await smoke.waitForSignal('copy safety number for expiry', appApi.safetyCopied);
      if (copy.textContent !== appApi.strings['action.copied'] || expiries.length !== 1) {
        throw new Error('safety copy was not scheduled');
      }
      expiries.shift()();
      if ((await smoke.waitForSignal('expire safety copy', appApi.safetyClearDone)) !== true) {
        throw new Error('safety copy did not expire');
      }
      copy.click();
      await smoke.waitForSignal('copy safety number for replacement', appApi.safetyCopied);
      const other = await smoke.waitForSignal(
        'copy a different safety number',
        appBindings.invoke('copy_safety_number', { peerId: '00'.repeat(32) }),
      );
      if (other === number) {
        throw new Error('second safety number was not different');
      }
      expiries.shift()();
      if (
        (await smoke.waitForSignal('preserve newer safety copy', appApi.safetyClearDone)) !== false
      ) {
        throw new Error('expiry erased a later clipboard value');
      }
      copy.click();
      await smoke.waitForSignal('copy safety number before Peer ID', appApi.safetyCopied);
      // WebView2 can leave a scripted clipboard write waiting for user permission.
      await smoke.waitForSignal(
        'copy ordinary Peer ID',
        checkCopy('copy-view-peer', document.getElementById('view-peer').dataset.peerId),
      );
      expiries.shift()();
      if (
        (await smoke.waitForSignal('preserve ordinary Peer ID', appApi.safetyClearDone)) !== false
      ) {
        throw new Error('safety expiry erased an ordinary Peer ID copy');
      }
    } finally {
      globalThis.setTimeout = originalTimeout;
    }
  };
  smoke.checkSafetyNumber = async () => {
    const { number, qr } = await checkSafetyQr();
    const scan = await checkSafetyScan(qr);
    await checkSafetyConfirm(scan);
    await checkSafetyCamera(scan);
    await checkSafetyClipboard(number);
  };
})();
