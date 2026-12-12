<?php

declare(strict_types=1);

/**
 * @param list<array{id: int, name: string}> $rows
 *
 * @return list<string>
 */
function changed_names(array $rows): array
{
    $names = [];
    $previous = [];
    foreach ($rows as $row) {
        if (!empty($previous['id']) && $row['id'] !== $previous['id']) {
            $names[] = $previous['name'];
        }

        $previous = $row;
    }

    return $names;
}

/**
 * @param array{id: int, name: string}|array{other: int} $row
 */
function name_when_id_set(array $row): string
{
    if (!empty($row['id'])) {
        return $row['name'];
    }

    return '';
}
