<?php

declare(strict_types=1);

function take_string(string $value): void
{
    echo $value;
}

/** @param array{a: int, b: string}|array{b: int} $row */
function falsy_item(array $row): void
{
    // @mago-expect analysis:possibly-undefined-string-array-index
    if (!$row['a']) {
        echo is_int($row['b']) ? 'an int' : 'a string';

        return;
    }

    take_string($row['b']);
}

/** @param array{a: int, b: string}|array{b: int} $row */
function different_item(array $row): void
{
    // @mago-expect analysis:possibly-undefined-string-array-index
    if ($row['a'] !== 5) {
        echo is_int($row['b']) ? 'an int' : 'a string';

        return;
    }

    take_string($row['b']);
}
