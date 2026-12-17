<?php

declare(strict_types=1);

/**
 * @param list<array{group: string|null, order: array<int>}> $rows
 */
function entry_write_takes_ordered(array $rows): void
{
    foreach ($rows as $row) {
        echo $row['order'][0] ?? 0;
    }
}

/**
 * @param list<array{group: string|null}> $rows
 */
function entry_write_below_entry(array $rows): void
{
    foreach ($rows as $index => $row) {
        $rows[$index]['order'] = [$index];
    }

    entry_write_takes_ordered($rows);
}

/**
 * @param list<array{group: string|null}> $rows
 */
function entry_write_with_append(array $rows): void
{
    foreach ($rows as $index => $row) {
        $rows[$index]['order'] = [$index];
        $rows[] = ['group' => null];
    }

    // @mago-expect analysis:invalid-argument
    entry_write_takes_ordered($rows);
}
