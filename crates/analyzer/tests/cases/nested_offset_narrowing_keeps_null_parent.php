<?php

declare(strict_types=1);

/** @param array{row: array{key: string, count: int}|null} $table */
function not_empty_string(array $table): ?int
{
    // @mago-expect analysis:possibly-null-array-access
    if ($table['row']['key'] !== '') {
        return $table['row'] === null ? null : $table['row']['count'];
    }

    return 0;
}

/** @param array{row: array{key: int, count: int}|null} $table */
function not_zero(array $table): ?int
{
    // @mago-expect analysis:possibly-null-array-access
    if ($table['row']['key'] !== 0) {
        return $table['row'] === null ? null : $table['row']['count'];
    }

    return 0;
}

/** @param array{row: array{key: string, count: int}|null} $table */
function identical(array $table): int
{
    // @mago-expect analysis:possibly-null-array-access
    if ($table['row']['key'] === 'x') {
        return $table['row']['count'];
    }

    return 0;
}

/** @param array{row: array{key: ?string, count: int}|null} $table */
function not_null(array $table): int
{
    // @mago-expect analysis:possibly-null-array-access
    if ($table['row']['key'] !== null) {
        return $table['row']['count'];
    }

    return 0;
}
