// The Cache and Redis tabs: the same group the timeline colors orange.

import { flag, table } from '../components.js';
import { h } from '../dom.js';
import { formatMs } from '../format.js';

export function cache({ profile }) {
    return table(
        [
            { label: 'Operation', class: 'nowrap', cell: (operation) => operation.operation.replace(/^cache\./, '') },
            { label: 'Key', cell: (operation) => h('code', { text: operation.key ?? '—' }) },
            { label: 'Store', class: 'muted', cell: (operation) => operation.store ?? '—' },
            {
                label: 'Result',
                cell: (operation) => [
                    operation.hit === true && flag('good', '✓', 'Hit'),
                    operation.hit === false && flag('muted', '○', 'Miss'),
                    operation.failed && flag('critical', '✕', 'Failed'),
                ],
            },
            { label: 'At', class: 'number muted', cell: (operation) => formatMs(operation.start_ms) },
            { label: 'Took', class: 'number', cell: (operation) => formatMs(operation.duration_ms) },
        ],
        profile.cache,
        'No cache operations ran during this request.',
    );
}

export function redis({ profile }) {
    return table(
        [
            {
                label: 'Command',
                cell: (command) => [
                    h('code', { text: command.command }),
                    command.failed && flag('critical', '✕', 'Failed'),
                ],
            },
            { label: 'At', class: 'number muted', cell: (command) => formatMs(command.start_ms) },
            { label: 'Took', class: 'number', cell: (command) => formatMs(command.duration_ms) },
        ],
        profile.redis,
        'No Redis commands ran during this request.',
    );
}
