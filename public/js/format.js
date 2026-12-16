export function formatMs(ms) {
    if (ms < 1) {
        return `${Math.round(ms * 1000)} µs`;
    }
    if (ms < 1000) {
        return `${ms.toFixed(ms < 10 ? 2 : 1)} ms`;
    }

    return `${(ms / 1000).toFixed(2)} s`;
}

export function plural(count, one, many) {
    return count === 1 ? one : many;
}
