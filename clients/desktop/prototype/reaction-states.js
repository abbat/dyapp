// Static reaction picker, aggregate and reactor-disclosure fixtures; no backend or remote media.
(() => {
  const state = location.hash.slice(1);
  const t = (key) => window.strings[key];
  const reactionText = {
    name: {
      thumbsUp: t('reaction.name.thumbsUp'),
      heart: t('reaction.name.heart'),
      joy: t('reaction.name.joy'),
      openMouth: t('reaction.name.openMouth'),
      crying: t('reaction.name.crying'),
      foldedHands: t('reaction.name.foldedHands'),
    },
    add: {
      thumbsUp: t('reaction.add.thumbsUp'),
      heart: t('reaction.add.heart'),
      joy: t('reaction.add.joy'),
      openMouth: t('reaction.add.openMouth'),
      crying: t('reaction.add.crying'),
      foldedHands: t('reaction.add.foldedHands'),
    },
    remove: {
      thumbsUp: t('reaction.remove.thumbsUp'),
      heart: t('reaction.remove.heart'),
      joy: t('reaction.remove.joy'),
      openMouth: t('reaction.remove.openMouth'),
      crying: t('reaction.remove.crying'),
      foldedHands: t('reaction.remove.foldedHands'),
    },
  };
  const inventory = [
    ['thumbsUp', '👍', 2, true],
    ['heart', '❤️', 1, false],
    ['joy', '😂', 3, false],
    ['openMouth', '😮', 0, false],
    ['crying', '😢', 0, false],
    ['foldedHands', '🙏', 0, false],
  ];
  const reactors =
    state === 'reaction-reactors'
      ? 'Alice, Bob, A very long fictional reactor name that wraps without clipping'
      : 'Alice, Bob';
  const footer = document.getElementById('reaction-footer');
  for (const [name, emoji, count, active] of inventory.filter(([, , total]) => total > 0)) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = `reaction${active ? ' active' : ''}`;
    button.textContent = `${emoji} ${count}`;
    button.setAttribute('aria-pressed', String(active));
    button.setAttribute('aria-label', `${reactionText.name[name]}: ${count} — ${reactors}`);
    footer.append(button);
  }
  const add = document.createElement('button');
  add.type = 'button';
  add.id = 'reaction-add';
  add.className = 'reaction';
  add.textContent = '+';
  add.setAttribute('aria-label', t('reaction.picker'));
  add.hidden = state !== 'reaction-aggregates';
  add.addEventListener('click', () => {
    location.hash = 'reaction-picker';
  });
  footer.append(add);

  const picker = document.getElementById('reaction-picker');
  for (const [name, emoji, , active] of inventory) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = `reaction reaction-choice${active ? ' active' : ''}`;
    button.textContent = emoji;
    button.setAttribute('aria-pressed', String(active));
    button.setAttribute('aria-label', reactionText[active ? 'remove' : 'add'][name]);
    button.disabled = state === 'reaction-pending';
    button.addEventListener('click', () => {
      const next = button.getAttribute('aria-pressed') !== 'true';
      button.setAttribute('aria-pressed', String(next));
      button.classList.toggle('active', next);
    });
    picker.append(button);
  }
  const disclosure = document.getElementById('reaction-reactor-list');
  disclosure.setAttribute('aria-label', t('reaction.reactors'));
  disclosure.textContent = state === 'reaction-reactors' ? reactors : '';
})();
