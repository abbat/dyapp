import { strings } from './locale.js';

/** @param {string} text @param {() => void} remove */
export const dismissibleTag = (text, remove) => {
  const row = document.createElement('li');
  row.className = 'dismissible-tag';
  const label = document.createElement('span');
  label.textContent = text;
  const button = document.createElement('button');
  button.className = 'btn quiet tag-remove';
  button.type = 'button';
  const accessible = `${strings['remove.action']}: ${text}`;
  button.setAttribute('aria-label', accessible);
  button.title = accessible;
  const icon = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  icon.setAttribute('class', 'icon');
  icon.setAttribute('aria-hidden', 'true');
  icon.setAttribute('focusable', 'false');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', '#i-remove');
  icon.append(use);
  button.append(icon);
  button.addEventListener('click', remove);
  row.append(label, button);
  return row;
};
