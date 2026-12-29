const prototypeInputFieldFindings = (field) => {
  const findings = [];
  for (const [type, event] of [
    ['paste', new Event('paste', { bubbles: true, cancelable: true })],
    [
      'beforeinput',
      new InputEvent('beforeinput', {
        bubbles: true,
        cancelable: true,
        inputType: 'insertFromPaste',
      }),
    ],
  ]) {
    if (!field.dispatchEvent(event)) {
      findings.push(`A1: ${field.id || field.tagName} cancels ${type}`);
    }
  }
  return findings;
};

smoke.prototypeInputAndMotion = () => {
  const findings = [];
  for (const field of document.querySelectorAll(
    'input[type="password"], #device-code, #link-code',
  )) {
    if (field.getClientRects().length === 0 || field.matches(':disabled, [readonly]')) {
      continue;
    }
    findings.push(...prototypeInputFieldFindings(field));
  }
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
    for (const animation of document.getAnimations()) {
      if (animation.playState === 'running') {
        findings.push('A5: animation runs in reduced motion');
      }
    }
  }
  return findings;
};
