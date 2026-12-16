import { emptyState, flag, sql, table } from '../components.js';
import { h } from '../dom.js';
import { formatMs, plural } from '../format.js';

export function queries(debugbar) {
    const { profile } = debugbar;

    if (profile.queries.length === 0) {
        return emptyState('No database queries ran during this request.');
    }

    const repeats = new Map(profile.duplicate_queries.map((duplicate) => [duplicate.sql, duplicate.count]));
    // Numbered in the order they ran, so a filtered list keeps each query's place.
    const numbered = profile.queries.map((query, index) => ({ ...query, number: index + 1 }));

    if (repeats.size === 0) {
        return h('div', {}, summaryLine(profile.summary), allQueries(numbered, repeats));
    }

    const repeated = numbered.filter((query) => repeats.has(query.sql));
    const onlyRepeated = debugbar.state.queryFilter === 'repeated';

    return h(
        'div',
        {},
        summaryLine(profile.summary),
        h('h3', { class: 'section-title', text: 'Repeated queries (possible N+1)' }),
        duplicates(profile.duplicate_queries),
        h(
            'div',
            { class: 'list-header' },
            h('h3', { class: 'section-title', text: onlyRepeated ? 'Repeated queries, as they ran' : 'All queries' }),
            filter(debugbar, numbered.length, repeated.length),
        ),
        allQueries(onlyRepeated ? repeated : numbered, repeats),
    );
}

function filter(debugbar, all, repeated) {
    const option = (value, label, count) =>
        h(
            'button',
            {
                'aria-pressed': String((debugbar.state.queryFilter ?? 'all') === value),
                onclick: () => debugbar.update({ queryFilter: value }),
            },
            label,
            h('span', { class: 'count', text: count }),
        );

    return h(
        'div',
        { class: 'segmented', role: 'group', 'aria-label': 'Show queries' },
        option('all', 'All', all),
        option('repeated', 'Repeated only', repeated),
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
            {
                label: 'Query',
                cell: (duplicate) => [sql(duplicate.sql), ...duplicate.sources.map((source) => sourceLine(source))],
            },
            { label: 'Times', class: 'number', cell: (duplicate) => `× ${duplicate.count}` },
            { label: 'Total', class: 'number', cell: (duplicate) => formatMs(duplicate.total_ms) },
        ],
        duplicateQueries,
    );
}

function allQueries(queries, repeats) {
    return table(
        [
            { label: '#', class: 'number muted', cell: (query) => query.number },
            {
                label: 'Query',
                cell: (query) => [sql(query.sql), query.source && sourceLine(query.source), queryFlags(query, repeats)],
            },
            { label: 'Table', class: 'muted nowrap', cell: (query) => query.table ?? '—' },
            { label: 'At', class: 'number muted', cell: (query) => formatMs(query.start_ms) },
            { label: 'Took', class: 'number', cell: (query) => formatMs(query.duration_ms) },
        ],
        queries,
        'No queries match.',
        { rowClass: (query) => (repeats.has(query.sql) ? 'repeated' : '') },
    );
}

/** Where in the application a query ran. */
function sourceLine({ file, line }) {
    return h('div', { class: 'source', title: 'Where in your application this query ran' }, `${file}:${line}`);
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
