import { emptyState, flag, sql, table } from '../components.js';
import { h } from '../dom.js';
import { formatMs, plural } from '../format.js';

export function queries({ profile }) {
    if (profile.queries.length === 0) {
        return emptyState('No database queries ran during this request.');
    }

    const repeats = new Map(profile.duplicate_queries.map((duplicate) => [duplicate.sql, duplicate.count]));

    return h(
        'div',
        {},
        summaryLine(profile.summary),
        profile.duplicate_queries.length > 0 && [
            h('h3', { class: 'section-title', text: 'Repeated queries (possible N+1)' }),
            duplicates(profile.duplicate_queries),
            h('h3', { class: 'section-title', text: 'All queries' }),
        ],
        allQueries(profile.queries, repeats),
    );
}

function summaryLine(summary) {
    return h(
        'p',
        { class: 'summary-line' },
        h(
            'span',
            {},
            h('strong', { text: summary.query_count }),
            ` ${plural(summary.query_count, 'query', 'queries')} in `,
            h('strong', { text: formatMs(summary.query_ms) }),
        ),
        summary.duplicate_queries > 0 && flag('serious', '▲', `${summary.duplicate_queries} duplicate`),
        summary.slow_queries > 0 && flag('warning', '▲', `${summary.slow_queries} slow`),
    );
}

function duplicates(duplicateQueries) {
    return table(
        [
            { label: 'Query', cell: (duplicate) => sql(duplicate.sql) },
            { label: 'Times', class: 'number', cell: (duplicate) => `× ${duplicate.count}` },
            { label: 'Total', class: 'number', cell: (duplicate) => formatMs(duplicate.total_ms) },
        ],
        duplicateQueries,
    );
}

function allQueries(queries, repeats) {
    return table(
        [
            { label: '#', class: 'number muted', cell: (_, index) => index + 1 },
            { label: 'Query', cell: (query) => [sql(query.sql), queryFlags(query, repeats)] },
            { label: 'Table', class: 'muted nowrap', cell: (query) => query.table ?? '—' },
            { label: 'At', class: 'number muted', cell: (query) => formatMs(query.start_ms) },
            { label: 'Took', class: 'number', cell: (query) => formatMs(query.duration_ms) },
        ],
        queries,
    );
}

function queryFlags(query, repeats) {
    if (!query.slow && !query.failed && !repeats.has(query.sql)) {
        return null;
    }

    return h(
        'div',
        { class: 'flags' },
        query.failed && flag('critical', '✕', 'Failed'),
        query.slow && flag('warning', '▲', 'Slow'),
        repeats.has(query.sql) && flag('serious', '▲', `Repeated × ${repeats.get(query.sql)}`),
    );
}
