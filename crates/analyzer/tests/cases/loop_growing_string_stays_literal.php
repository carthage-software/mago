<?php

declare(strict_types=1);

/**
 * @param literal-string $sql
 */
function loop_growing_string_query(string $sql): void
{
    echo $sql;
}

/**
 * @param list<int> $ids
 */
function loop_growing_string_placeholders(array $ids): void
{
    $sql = 'SELECT * FROM t WHERE id IN (?';
    for ($i = 1; $i < count($ids); $i++) {
        $sql .= ', ?';
    }

    $sql .= ')';
    loop_growing_string_query($sql);
}

/**
 * @throws Random\RandomException
 */
function loop_growing_string_may_stay_empty(): void
{
    $padding = '';
    while (random_int(0, 1) === 1) {
        $padding .= ' ';
    }

    loop_growing_string_query($padding);
}

function loop_growing_string_with_a_variable_part(string $part): string
{
    $result = '';
    for ($i = 0; $i < 3; $i++) {
        $result .= $part;
    }

    return $result;
}
