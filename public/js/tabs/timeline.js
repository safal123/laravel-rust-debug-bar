// A waterfall of every span in the request, nested by depth and colored by group.

import { emptyState, flag } from '../components.js';
import { h, nodes } from '../dom.js';
import { formatMs } from '../format.js';

// Three hues plus gray: more can't be told apart when any two kinds sit side by side. Each row
// also names its kind in text, so color is never the only cue...
const GROUPS = [
    { id: 'database', label: 'Database', kinds: ['query'] },
    { id: 'cache', label: 'Cache & Redis', kinds: ['cache', 'redis'] },
    { id: 'io', label: 'HTTP, mail & jobs', kinds: ['http', 'mail', 'job'] },
    { id: 'other', label: 'Other', kinds: ['other'] },
];

const KIND_NAMES = {
    query: 'Query',
    cache: 'Cache',
    redis: 'Redis',
    http: 'HTTP',
    mail: 'Mail',
    job: 'Job',
    other: 'Span',
};

export function timeline({ profile }) {
    if (profile.timeline.length === 0) {
        return emptyState('Nothing was traced during this request.');
    }

    const total = Math.max(
        profile.duration_ms,
        ...profile.timeline.map((span) => span.start_ms + span.duration_ms),
        0.001,
    );
    const tooltip = h('div', { class: 'tooltip', hidden: true, role: 'tooltip' });

    return h(
        'div',
        {},
        legend(profile),
        h(
            'div',
            { class: 'timeline', role: 'table', 'aria-label': 'Timeline' },
            axis(total),
            ...profile.timeline.map((span) => row(span, total, tooltip)),
        ),
        tooltip,
    );
}

function legend(profile) {
    const present = GROUPS.filter((group) => profile.timeline.some((span) => group.kinds.includes(span.kind)));

    return h(
        'div',
        { class: 'legend', 'aria-label': 'Legend' },
        ...present.map((group) => h('span', { class: 'legend-item' }, swatch(group), group.label)),
    );
}

function axis(total) {
    return h(
        'div',
        { class: 'timeline-axis', role: 'row' },
        h('div', { role: 'columnheader', text: 'Span' }),
        h(
            'div',
            { class: 'ticks', role: 'columnheader', 'aria-label': `0 to ${formatMs(total)}` },
            ...[0, 0.25, 0.5, 0.75, 1].map((fraction) =>
                h('span', {
                    class: 'tick',
                    style: { left: `${fraction * 100}%` },
                    text: fraction === 0 ? '0' : formatMs(total * fraction),
                }),
            ),
        ),
        h('div', { class: 'number', role: 'columnheader', text: 'Took' }),
    );
}

function row(span, total, tooltip) {
    const group = groupOf(span.kind);
    const show = (event) => showTooltip(tooltip, span, event.currentTarget.firstChild);
    const hide = () => {
        tooltip.hidden = true;
    };

    return h(
        'div',
        { class: 'timeline-row', role: 'row' },
        h(
            'div',
            { class: 'span-label', role: 'cell', style: { paddingLeft: `${8 + Math.max(span.depth - 1, 0) * 14}px` } },
            swatch(group),
            h('span', { class: 'muted', text: KIND_NAMES[span.kind] }),
            h('span', { class: 'name', text: span.label, title: span.label }),
            span.failed && flag('critical', '✕', 'failed'),
        ),
        h(
            'div',
            {
                class: 'track',
                role: 'cell',
                tabindex: '0',
                'aria-label': `${span.label}: starts at ${formatMs(span.start_ms)}, took ${formatMs(span.duration_ms)}`,
                onmouseenter: show,
                onfocus: show,
                onmouseleave: hide,
                onblur: hide,
            },
            h('div', {
                class: 'span-bar',
                style: {
                    left: `${(span.start_ms / total) * 100}%`,
                    width: `${Math.max((span.duration_ms / total) * 100, 0)}%`,
                    '--swatch': `var(--${group.id})`,
                },
            }),
        ),
        h('div', { class: 'number', role: 'cell', text: formatMs(span.duration_ms) }),
    );
}

function showTooltip(tooltip, span, anchor) {
    tooltip.replaceChildren(
        ...nodes([
            h('div', { class: 'tooltip-title', text: span.label }),
            h('div', {
                class: 'muted',
                text: `${KIND_NAMES[span.kind]} · starts at ${formatMs(span.start_ms)} · took ${formatMs(span.duration_ms)}`,
            }),
            span.failed && h('div', { class: 'flags' }, flag('critical', '✕', 'Failed')),
        ]),
    );
    tooltip.hidden = false;

    const rect = anchor.getBoundingClientRect();
    const top = rect.top - tooltip.offsetHeight - 6;
    tooltip.style.top = `${top > 8 ? top : rect.bottom + 6}px`;
    tooltip.style.left = `${Math.min(Math.max(8, rect.left), window.innerWidth - tooltip.offsetWidth - 8)}px`;
}

function swatch(group) {
    return h('span', { class: 'swatch', style: { '--swatch': `var(--${group.id})` }, 'aria-hidden': 'true' });
}

function groupOf(kind) {
    return GROUPS.find((group) => group.kinds.includes(kind)) ?? GROUPS[GROUPS.length - 1];
}
