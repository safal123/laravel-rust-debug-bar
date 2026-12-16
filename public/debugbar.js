// The Laravel for Rust debugbar. Plain ES modules, no dependencies; everything renders inside a shadow root.
//
// js/app.js         mounting, state, and rendering
// js/bar.js         the collapsed bar and the minimized pill
// js/panel.js       the panel: tabs and resizing
// js/tabs/*.js      one view per tab
// js/components.js  tables, status flags, and SQL shared by the views

import { mount } from './js/app.js';

const script = document.querySelector('script[data-debugbar]');

if (script && !document.getElementById('laravel-debugbar')) {
    mount(script.dataset);
}
