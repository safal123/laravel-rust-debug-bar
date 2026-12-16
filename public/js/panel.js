// The panel above the bar: the tab list, the active tab's view, and the resize handle.

import { h } from './dom.js';
import { historyMenu } from './history-menu.js';
import { BAR_HEIGHT, clampHeight } from './state.js';
import { cache, redis } from './tabs/cache.js';
import { logs } from './tabs/logs.js';
import { http, jobs, mail } from './tabs/outgoing.js';
import { queries } from './tabs/queries.js';
import { request } from './tabs/request.js';
import { timeline } from './tabs/timeline.js';
import { themeControl } from './theme.js';

const TABS = [
    { id: 'request', label: 'Request', view: request },
    { id: 'timeline', label: 'Timeline', view: timeline, count: (profile) => profile.timeline.length },
    { id: 'queries', label: 'Queries', view: queries, count: (profile) => profile.queries.length },
    { id: 'cache', label: 'Cache', view: cache, count: (profile) => profile.cache.length },
    { id: 'redis', label: 'Redis', view: redis, count: (profile) => profile.redis.length },
    { id: 'http', label: 'HTTP', view: http, count: (profile) => profile.http.length },
    { id: 'mail', label: 'Mail', view: mail, count: (profile) => profile.mail.length },
    { id: 'jobs', label: 'Jobs', view: jobs, count: (profile) => profile.jobs.length },
    { id: 'logs', label: 'Logs', view: logs, count: (profile) => profile.logs.length },
];

export function panel(debugbar) {
    const { state } = debugbar;
    const active = TABS.find((tab) => tab.id === state.tab) ?? TABS[0];

    const element = h(
        'div',
        {
            class: 'panel',
            style: { height: `${clampHeight(state.height)}px`, '--panel-height': `${clampHeight(state.height)}px` },
            onkeydown: (event) => event.key === 'Escape' && debugbar.update({ open: false }),
        },
        h('div', {
            class: 'resize',
            title: 'Drag to resize',
            onpointerdown: (event) => startResize(event, debugbar, element),
        }),
        h(
            'div',
            { class: 'panel-header' },
            tabList(debugbar, active),
            h('div', { class: 'tools' }, historyMenu(debugbar, 'below'), themeControl(debugbar)),
        ),
        h('div', { class: 'content', role: 'tabpanel' }, active.view(debugbar)),
    );

    return element;
}

function tabList(debugbar, active) {
    return h(
        'div',
        { class: 'tabs', role: 'tablist' },
        ...TABS.map((tab) => {
            const count = tab.count?.(debugbar.profile);

            return h(
                'button',
                {
                    class: 'tab',
                    role: 'tab',
                    'aria-selected': String(tab === active),
                    onclick: () => debugbar.update({ tab: tab.id }),
                },
                tab.label,
                count !== undefined && h('span', { class: `tab-count${count === 0 ? ' empty' : ''}`, text: count }),
            );
        }),
    );
}

function startResize(event, debugbar, element) {
    event.preventDefault();

    const move = (moveEvent) => {
        const height = `${clampHeight(window.innerHeight - moveEvent.clientY - BAR_HEIGHT)}px`;

        element.style.height = height;
        element.style.setProperty('--panel-height', height);
    };
    const stop = () => {
        window.removeEventListener('pointermove', move);
        window.removeEventListener('pointerup', stop);
        debugbar.state.height = parseFloat(element.style.height);
        debugbar.remember();
    };

    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', stop);
}
