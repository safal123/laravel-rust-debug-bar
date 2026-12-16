import { levelFlag, table } from '../components.js';
import { h } from '../dom.js';
import { formatMs } from '../format.js';

export function logs({ profile }) {
    return table(
        [
            { label: 'At', class: 'number muted', cell: (log) => formatMs(log.at_ms) },
            { label: 'Level', class: 'nowrap', cell: (log) => levelFlag(log.level) },
            { label: 'Target', class: 'muted nowrap', cell: (log) => log.target },
            { label: 'Message', cell: (log) => [h('div', { text: log.message }), fields(log.fields)] },
        ],
        profile.logs,
        'Nothing was logged during this request.',
    );
}

function fields(values) {
    const entries = Object.entries(values);

    if (entries.length === 0) {
        return null;
    }

    return h(
        'div',
        { class: 'fields' },
        ...entries.map(([name, value]) => h('code', { class: 'field', text: `${name}=${value}` })),
    );
}
