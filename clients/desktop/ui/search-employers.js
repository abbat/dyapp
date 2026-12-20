import { byId } from './dom.js';
import { identityCurrent, identityState } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings } from './locale.js';

const mode = byId('search-employer', HTMLSelectElement);
const same = byId('search-company', HTMLInputElement);
const editor = byId('search-company-list', HTMLDivElement);
const entry = byId('search-company-entry', HTMLTextAreaElement);
const list = byId('search-company-items', HTMLUListElement);
const add = byId('search-company-add', HTMLButtonElement);
const legacy = byId('search-company-import', HTMLButtonElement);
/** @type {string[]} */
let companies = [];
let revision = 0;

export const excludedCompanies = () => [...companies];
export const resetEmployerFilter = () => {
  companies = [];
  render();
  showMode();
};

const render = () => {
  list.replaceChildren(
    ...companies.map((company, index) => {
      const row = document.createElement('li');
      const remove = document.createElement('button');
      remove.className = 'btn';
      remove.type = 'button';
      remove.textContent = strings['remove.action'];
      remove.setAttribute('aria-label', `${remove.textContent}: ${company}`);
      remove.addEventListener('click', () => {
        revision += 1;
        companies.splice(index, 1);
        render();
        (list.querySelectorAll('button')[index] || entry).focus();
      });
      row.append(company, ' ', remove);
      return row;
    }),
  );
};

const showMode = () => {
  revision += 1;
  editor.hidden = mode.value !== 'exclude';
  const sameField = same.closest('.field');
  same.disabled = mode.value !== 'same';
  if (sameField instanceof HTMLElement) sameField.hidden = same.disabled;
};

/** @param {boolean} legacyFormat */
const submit = async (legacyFormat) => {
  const request = ++revision;
  const owner = identityState.generation;
  const value = entry.value;
  try {
    const names = await invoke('pasted_employer_names', { text: value, legacy: legacyFormat });
    if (request !== revision || !identityCurrent(owner) || value !== entry.value) return;
    companies = companies.concat(names);
    entry.value = '';
    render();
    entry.focus();
  } catch {
    if (request === revision && identityCurrent(owner)) entry.focus();
  }
};

mode.addEventListener('change', showMode);
entry.addEventListener('input', () => {
  revision += 1;
});
add.addEventListener('click', () => void submit(false));
legacy.addEventListener('click', () => void submit(true));
showMode();
