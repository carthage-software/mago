<?php

declare(strict_types=1);

function empty_twice(string $value): int
{
    if (strlen($value) === 0) {
        return 0;
    }

    if (strlen($value) === 0) { // @mago-expect analysis:redundant-comparison,impossible-condition
        return strlen($value); // @mago-expect analysis:no-value
    }

    return 1;
}

function not_empty_twice(string $value): int
{
    if (strlen($value) > 0) {
        return 0;
    }

    if (strlen($value) > 0) { // @mago-expect analysis:redundant-comparison,impossible-condition
        return strlen($value); // @mago-expect analysis:no-value
    }

    return 1;
}
