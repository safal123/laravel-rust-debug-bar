// Small pieces shared by the bar and the tabs.

import { h } from './dom.js';

const SQL_KEYWORDS =
    /\b(select|from|where|and|or|not|in|is|null|insert|into|values|update|set|delete|join|left|right|inner|outer|on|group|by|order|having|limit|offset|returning|as|distinct|count|conflict|do|begin|commit|rollback|union|all|exists|between|like|asc|desc)\b/gi;

/**
 * A table from column definitions (`{ label, class, cell(row, index) }`), or `emptyMessage`
 * when there are no rows. Tables are the readable twin of every visual in the debugbar.
 */
/** `rowClass(row)` gives a row's class, such as one that highlights it. */
export function table(columns, rows, emptyMessage, { rowClass } = {}) {
    if (rows.length === 0) {
        return emptyState(emptyMessage);
    }

    return h(
        'table',
        {},
        h(
            'thead',
            {},
            h('tr', {}, ...columns.map((column) => h('th', { class: column.class ?? '', text: column.label }))),
        ),
        h(
            'tbody',
            {},
            ...rows.map((row, index) =>
                h(
                    'tr',
                    { class: rowClass?.(row) ?? '' },
                    ...columns.map((column) => h('td', { class: column.class ?? '' }, column.cell(row, index))),
                ),
            ),
        ),
    );
}

export function emptyState(message) {
    return h('p', { class: 'empty-state', text: message });
}

/** A status cue: always an icon and a word, so meaning never rests on color alone. */
export function flag(tone, icon, label) {
    return h('span', { class: `flag ${tone}`, 'data-icon': icon, text: label });
}

export function statusFlag(status) {
    if (status == null) {
        return flag('muted', '•', 'No status');
    }
    if (status >= 500) {
        return flag('critical', '✕', status);
    }
    if (status >= 400) {
        return flag('warning', '▲', status);
    }
    if (status >= 300) {
        return flag('muted', '↪', status);
    }

    return flag('good', '✓', status);
}

export function levelFlag(level) {
    switch (level) {
        case 'ERROR':
            return flag('critical', '✕', 'Error');
        case 'WARN':
            return flag('warning', '▲', 'Warning');
        case 'INFO':
            return flag('', 'ℹ', 'Info');
        default:
            return flag('muted', '·', level.charAt(0) + level.slice(1).toLowerCase());
    }
}

/** SQL with its keywords in bold. */
export function sql(text) {
    const code = h('code', { class: 'sql' });
    let position = 0;

    for (const match of text.matchAll(SQL_KEYWORDS)) {
        code.append(text.slice(position, match.index), h('span', { class: 'keyword', text: match[0] }));
        position = match.index + match[0].length;
    }
    code.append(text.slice(position));

    return code;
}
