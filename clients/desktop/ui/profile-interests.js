import { byId } from './dom.js';
import { identityCurrent, identityState } from './identity-state.js';
import { strings } from './locale.js';

const input = byId('profile-interests', HTMLInputElement);
const list = byId('profile-interest-items', HTMLUListElement);
const add = byId('profile-interest-add', HTMLButtonElement);
/** @type {string[]} */
let items = [];
let revision = 0;
export const profileInterestItems = () => [...items];
export const profileInterestRevision = () => revision;

/** @param {string} tag @param {number} index */
const interestRow = (tag, index) => {
  const row = document.createElement('li');
  const label = document.createElement('span');
  label.textContent = tag;
  const remove = document.createElement('button');
  remove.className = 'btn';
  remove.type = 'button';
  remove.textContent = strings['remove.action'];
  remove.setAttribute('aria-label', `${remove.textContent}: ${tag}`);
  remove.addEventListener('click', () => {
    showProfileInterests(items.filter((_, position) => position !== index));
    const remaining = list.querySelectorAll('button');
    (remaining[Math.min(index, remaining.length - 1)] || input).focus();
    notifyChange();
  });
  row.append(label, ' ', remove);
  return row;
};

const notifyChange = () => input.dispatchEvent(new Event('change', { bubbles: true }));

/** @param {readonly string[] | null | undefined} tags */
export const showProfileInterests = (tags) => {
  revision += 1;
  items = [...(tags || [])];
  list.replaceChildren(...items.map(interestRow));
  input.value = '';
  input.setCustomValidity('');
};

/** @param {(edit: {text: string, pasted: boolean}) => Promise<{interests: string[]}>} validate */
export const bindProfileInterestEdits = (validate) => {
  /** @param {string} text @param {boolean} pasted */
  const append = async (text, pasted) => {
    if (!text.trim()) return;
    const owner = identityState.generation;
    const current = ++revision;
    const pendingInput = input.value;
    const isCurrent = () =>
      current === revision && identityCurrent(owner) && pendingInput === input.value;
    try {
      const result = await validate({ text, pasted });
      if (!isCurrent()) return;
      showProfileInterests(result.interests);
      notifyChange();
    } catch {
      if (!isCurrent()) return;
      input.setCustomValidity(strings['profile.interestsInvalid']);
      input.reportValidity();
    }
  };
  add.addEventListener('click', () => void append(input.value, false));
  input.addEventListener('input', () => {
    revision += 1;
    input.setCustomValidity('');
  });
  input.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.isComposing) return;
    event.preventDefault();
    void append(input.value, false);
  });
  input.addEventListener('paste', (event) => {
    const text = event.clipboardData?.getData('text/plain');
    if (!text || !/[\r\n]/.test(text)) return;
    event.preventDefault();
    void append(text, true);
  });
};
