<?php

declare(strict_types=1);

/** @param array{label: string, size: int|null} $row */
function coalesce_compare_takes_row(array $row): void
{
    echo $row['label'];
}

/** @param array{label: string, size: int|null}|null $row */
function coalesce_compared_with_literal(null|array $row): void
{
    if (($row['label'] ?? null) === 'x') {
        coalesce_compare_takes_row($row);
    }
}

/** @param array{label: string, size: int|null}|null $row */
function coalesce_compared_with_variable(null|array $row, string $label): void
{
    if (($row['label'] ?? null) === $label) {
        coalesce_compare_takes_row($row);
    }

    if ($label === ($row['label'] ?? null)) {
        coalesce_compare_takes_row($row);
    }
}

/** @param array{label: string, size: int|null}|null $row */
function coalesce_compared_with_possible_fallback(null|array $row, null|int $size): void
{
    if (($row['size'] ?? null) === $size) {
        // @mago-expect analysis:possibly-null-argument
        coalesce_compare_takes_row($row);
    }
}
