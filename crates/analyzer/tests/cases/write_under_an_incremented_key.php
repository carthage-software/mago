<?php

declare(strict_types=1);

/**
 * @param array<int, string> $values
 */
function write_then_read_the_next_item(array $values, int $index): void
{
    $values[$index++] = 'x';

    if ($values[$index] === 'x') {
        echo 'the next one is x too';
    }

    $values[$index--] = 'y';

    if ($values[$index] === 'y') {
        echo 'the one before is y too';
    }
}

/**
 * @param array<int, string> $values
 * @param list<string> $names
 */
function write_then_check_the_next_item(array $values, array $names): void
{
    $index = 0;
    foreach ($names as $name) {
        $values[$index++] = $name;
        if (!isset($values[$index])) {
            break;
        }
    }
}

/**
 * @param array<int, array<string, int>> $rows
 */
function write_into_a_row_then_check_the_next(array $rows, int $index): void
{
    $rows[$index++]['count'] = 1;

    if (isset($rows[$index]['count'])) {
        echo 'the next row has a count';
    }
}

/**
 * @param array<int, string> $values
 */
function write_under_a_raised_key(array $values, int $index): void
{
    $values[++$index] = 'x';

    // @mago-expect analysis:redundant-comparison
    // @mago-expect analysis:redundant-condition
    if ($values[$index] === 'x') {
        echo 'the written one';
    }
}
